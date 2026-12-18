//! What a panic tells the Kotlin `Bridge` before the process aborts: Rust's own message of it and the stack that
//! panicked, which `Bridge.panicked` makes a `RustPanic` of.

use std::ffi::{CStr, c_void};
use std::mem::MaybeUninit;
use std::panic::PanicHookInfo;
use std::thread;

use jni::errors::Error;
use jni::objects::{Global, JClass};
use jni::{JValue, JavaVM, jni_sig, jni_str};

/// The frame that the standard library's panic machinery ends at, as its short backtraces cut it.
const PANIC_MACHINERY_END: &str = "__rust_end_short_backtrace";

/// Hands `panic` to `Bridge.panicked` on the thread that panicked, and logs what keeps it from that.
pub(super) fn report(vm: &JavaVM, bridge: &Global<JClass<'static>>, panic: &PanicHookInfo<'_>) {
	let thread = thread::current();
	let message = format!("thread '{}' {panic}", thread.name().unwrap_or("<unnamed>"));
	let frames = frames();
	let reported = vm.attach_current_thread(|env| -> Result<(), Error> {
		let message = env.new_string(&message)?;
		let frames = env.new_string(&frames)?;
		env.call_static_method(
			bridge,
			jni_str!("panicked"),
			jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
			&[JValue::Object(&message), JValue::Object(&frames)],
		)
		.map(drop)
	});
	if let Err(error) = reported {
		log::error!("the panic could not be reported: {error}");
	}
}

/// The frames of the stack that called this, innermost first and, where a debug build's symbols name the panic
/// machinery, from where Rust's short backtraces start, each on a line of its own: the file name of the library that
/// the frame's code is in, the offset of the frame's call in that library in hex, and the function, the file and the
/// line that the symbols of a debug build's library give, if they do, between tabs.
fn frames() -> String {
	let mut frames = Vec::new();
	backtrace::trace(|frame| {
		// The byte before the return address, which is in the call. A call to a function that never returns can be
		// the last instruction of its function, and its return address the start of the next.
		let call = frame.ip().wrapping_byte_sub(1);
		let (library, offset) = library(call).unwrap_or_else(|| ("?".to_owned(), call.addr()));
		// The innermost of the functions that the frame's code is in, where the compiler inlined some.
		let mut innermost = None;
		// Reading symbols takes a release library some 200 KB of code, and Android's Gradle plugin strips them from
		// the libraries that it packages when it has the NDK.
		if cfg!(debug_assertions) {
			backtrace::resolve_frame(frame, |symbol| {
				innermost.get_or_insert_with(|| {
					let function = symbol.name().map(|name| format!("{name:#}"));
					let file = symbol.filename().map(|file| file.display().to_string());
					let number = symbol.lineno().map(|number| number.to_string());
					[function, file, number].map(Option::unwrap_or_default)
				});
			});
		}
		let [function, file, number] = innermost.unwrap_or_default();
		frames.push(format!(
			"{library}\t{offset:#x}\t{function}\t{file}\t{number}"
		));
		true
	});
	let machinery = frames
		.iter()
		.rposition(|frame| frame.contains(PANIC_MACHINERY_END));
	let start = machinery.map_or(0, |end| end + 1);
	frames[start..].join("\n")
}

/// The file name of the loaded library that `address` is in, and how far into the library it is.
fn library(address: *mut c_void) -> Option<(String, usize)> {
	let mut info = MaybeUninit::<libc::Dl_info>::uninit();
	// SAFETY: `dladdr` reads `address` only as an address and writes `info`, which is valid for writes.
	if unsafe { libc::dladdr(address, info.as_mut_ptr()) } == 0 {
		return None;
	}
	// SAFETY: `dladdr` returned nonzero, which means that it filled `info`.
	let info = unsafe { info.assume_init() };
	if info.dli_fname.is_null() {
		return None;
	}
	// SAFETY: a `dli_fname` that is not null is the dynamic linker's path of the library, a C string that lives
	// while the library is loaded, which it is while its code is on this stack.
	let path = unsafe { CStr::from_ptr(info.dli_fname) }.to_string_lossy();
	let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
	Some((name, address.addr().wrapping_sub(info.dli_fbase.addr())))
}
