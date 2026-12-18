use std::ffi::CStr;
use std::marker::PhantomData;

/// A section of the system trace on the thread that begins it, which ends when it is dropped.
/// Perfetto shows it while the app is traced on Android; elsewhere it is nothing.
pub(crate) struct TraceSection {
	/// Android ends the section that the calling thread began last, so it ends on its own thread.
	_thread: PhantomData<*const ()>,
}

impl TraceSection {
	pub(crate) fn begin(name: &'static CStr) -> Self {
		#[cfg(target_os = "android")]
		// SAFETY: `name` is a NUL-terminated string, which Android copies.
		unsafe {
			android::ATrace_beginSection(name.as_ptr());
		}
		#[cfg(not(target_os = "android"))]
		let _ = name;
		Self {
			_thread: PhantomData,
		}
	}
}

impl Drop for TraceSection {
	fn drop(&mut self) {
		#[cfg(target_os = "android")]
		android::ATrace_endSection();
	}
}

#[cfg(target_os = "android")]
mod android {
	use std::ffi::c_char;

	// The NDK's `android/trace.h`, from API level 23.
	#[link(name = "android")]
	unsafe extern "C" {
		pub(super) fn ATrace_beginSection(section_name: *const c_char);
		pub(super) safe fn ATrace_endSection();
	}
}
