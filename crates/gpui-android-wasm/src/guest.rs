//! A guest: an instance of an app's module in the interpreter, which runs when an export is called,
//! and what it asked of its host through its imports meanwhile.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{fs, io, mem};

use gpui::android::wasm::{
	ABI_VERSION, DecodeError, HeldImage, decode_clipboard_item, decode_fonts, decode_image,
	decode_key_claims, encode_clipboard_item, encode_event,
};
use gpui::android::{
	AppCallId, Clipboard, Fonts, Host, HostEvent, KeyClaims, KeyId, RequestId, TextLayouts,
};
use log::Level;
use thiserror::Error;
use wasmi::errors::LinkerError;
use wasmi::{
	Caller, Config, Engine, Error as Trap, Extern, Linker, Memory, Module, Store, TypedFunc,
};

/// What a guest asked of its host with an import, which the host is given once the export that the
/// guest ran in returns.
#[derive(Debug)]
pub(crate) enum Asked {
	Submit(Vec<u8>),
	Call {
		request: RequestId,
		name: String,
		arguments: String,
	},
	OpenStream {
		request: RequestId,
		name: String,
		arguments: String,
	},
	Cancel(RequestId),
	Reply {
		call: AppCallId,
		value: String,
	},
	Fail {
		call: AppCallId,
		error: String,
	},
	ClaimKeys(KeyClaims),
	KeyAnswered {
		key: KeyId,
		used: bool,
	},
	TurnTook(Duration),
}

/// What a guest's imports reach: the data of the store that a guest runs in, which the imports
/// that [`RuntimeConfig::imports`](crate::RuntimeConfig::imports) defines are handed in their
/// [`Caller`], and which has nothing for them.
pub struct Imports {
	/// Where the host's clock, which `host_now` reads, counts from.
	epoch: Instant,
	/// What the guest asked since the host last took it.
	asked: Vec<Asked>,
	fonts: Arc<dyn Fonts>,
	text_layouts: Arc<dyn TextLayouts>,
	clipboard: Rc<dyn Clipboard>,
	/// The images that the guest has in memory, by their URIs.
	images: HashMap<String, HeldImage>,
}

/// Defines imports of a guest's module that the ABI does not have.
pub(crate) type DefineImports = dyn Fn(&mut Linker<Imports>) -> Result<(), LinkerError>;

/// Why a module could not be made a guest.
#[derive(Debug, Error)]
pub(crate) enum LoadError {
	#[error("the module could not be read: {0}")]
	Read(#[from] io::Error),
	#[error("the module is not a guest: {0}")]
	Module(#[from] Trap),
	#[error(
		"the module is a guest of ABI version {0}, and this host runs those of version {ABI_VERSION}"
	)]
	Version(u32),
	#[error("the module exports no memory")]
	NoMemory,
	#[error("the app's own imports could not be defined: {0}")]
	Imports(LinkerError),
}

/// Makes guests of modules, each in an interpreter of its own, on the host's clock, fonts, text
/// layouts and clipboard.
pub(crate) struct Loader {
	config: Config,
	imports: Option<Box<DefineImports>>,
	epoch: Instant,
	fonts: Arc<dyn Fonts>,
	text_layouts: Arc<dyn TextLayouts>,
	clipboard: Rc<dyn Clipboard>,
}

impl Loader {
	/// A loader of guests whose interpreters `config` configures, with the imports that `imports`
	/// defines, if any, as well as the ABI's, of `host`.
	pub(crate) fn new(
		config: Config, imports: Option<Box<DefineImports>>, host: &dyn Host,
	) -> Self {
		Self {
			config,
			imports,
			epoch: Instant::now(),
			fonts: host.fonts(),
			text_layouts: host.text_layouts(),
			clipboard: Rc::from(host.clipboard()),
		}
	}

	/// Makes a guest of the module at `path`, once its ABI is the host's. Its entry point has not
	/// run.
	pub(crate) fn load(&self, path: &Path) -> Result<Guest, LoadError> {
		// An engine of its own, which drops the module's code with the guest: an engine keeps the
		// code of every module that it compiled for as long as it lives.
		let engine = Engine::new(&self.config);
		let module = Module::new(&engine, fs::read(path)?)?;
		let mut store = Store::new(&engine, Imports {
			epoch: self.epoch,
			asked: Vec::new(),
			fonts: Arc::clone(&self.fonts),
			text_layouts: Arc::clone(&self.text_layouts),
			clipboard: Rc::clone(&self.clipboard),
			images: HashMap::new(),
		});
		let mut linker = Linker::new(&engine);
		define_imports(&mut linker).expect("each import is defined once");
		if let Some(define) = &self.imports {
			define(&mut linker).map_err(LoadError::Imports)?;
		}
		let instance = linker.instantiate_and_start(&mut store, &module)?;
		let version = instance
			.get_typed_func::<(), u32>(&store, "gpui_android_abi_version")?
			.call(&mut store, ())?;
		if version != ABI_VERSION {
			return Err(LoadError::Version(version));
		}
		Ok(Guest {
			memory: instance
				.get_memory(&store, "memory")
				.ok_or(LoadError::NoMemory)?,
			start: instance.get_typed_func(&store, "gpui_android_start")?,
			inbox: instance.get_typed_func(&store, "gpui_android_inbox")?,
			event: instance.get_typed_func(&store, "gpui_android_event")?,
			wake: instance.get_typed_func(&store, "gpui_android_wake")?,
			store,
		})
	}
}

/// An instance of a guest's module, with an interpreter of its own, which drops all of it.
pub(crate) struct Guest {
	store: Store<Imports>,
	memory: Memory,
	start: TypedFunc<(), u64>,
	inbox: TypedFunc<u32, u32>,
	event: TypedFunc<u32, u64>,
	wake: TypedFunc<(), u64>,
}

impl Guest {
	/// Runs the guest's entry point, and returns when the guest next wants waking.
	///
	/// # Errors
	///
	/// Returns the trap that the guest ended in, as it does when it panics.
	pub(crate) fn start(&mut self) -> Result<Option<Instant>, Trap> {
		let next = self.start.call(&mut self.store, ())?;
		Ok(self.wake_at(next))
	}

	/// Hands the guest `event`, and returns when the guest next wants waking.
	///
	/// # Errors
	///
	/// Returns the trap that the guest ended in.
	pub(crate) fn handle(&mut self, event: &HostEvent) -> Result<Option<Instant>, Trap> {
		let event = encode_event(event);
		let len = u32::try_from(event.len()).expect("an event fits in a guest's memory of 4 GiB");
		let inbox = self.inbox.call(&mut self.store, len)?;
		let inbox = usize::try_from(inbox).expect("a `u32` fits in a `usize` here");
		self.memory.write(&mut self.store, inbox, &event)?;
		let next = self.event.call(&mut self.store, len)?;
		Ok(self.wake_at(next))
	}

	/// Runs the guest's timers that are due, and returns when the guest next wants waking.
	///
	/// # Errors
	///
	/// Returns the trap that the guest ended in.
	pub(crate) fn wake(&mut self) -> Result<Option<Instant>, Trap> {
		let next = self.wake.call(&mut self.store, ())?;
		Ok(self.wake_at(next))
	}

	/// Takes what the guest asked of its host since this was last called, in the order it asked.
	pub(crate) fn take_asked(&mut self) -> Vec<Asked> {
		mem::take(&mut self.store.data_mut().asked)
	}

	/// The instant that `next`, what an export returned, is on the host's clock, or `None` if the
	/// guest waits only for its host.
	fn wake_at(&self, next: u64) -> Option<Instant> {
		if next == u64::MAX {
			return None;
		}
		self.store
			.data()
			.epoch
			.checked_add(Duration::from_nanos(next))
	}
}

/// Defines the imports of the module `gpui_android`, as the ABI has them, each of which keeps what
/// the guest asks with it in the guest's [`Imports`], or reaches the host's fonts, text layouts and
/// clipboard.
fn define_imports(linker: &mut Linker<Imports>) -> Result<(), LinkerError> {
	const MODULE: &str = "gpui_android";
	linker
		.func_wrap(MODULE, "host_submit", host_submit)?
		.func_wrap(MODULE, "host_call", host_call)?
		.func_wrap(MODULE, "host_open_stream", host_open_stream)?
		.func_wrap(MODULE, "host_cancel", host_cancel)?
		.func_wrap(MODULE, "host_reply", host_reply)?
		.func_wrap(MODULE, "host_fail", host_fail)?
		.func_wrap(MODULE, "host_claim_keys", host_claim_keys)?
		.func_wrap(MODULE, "host_key_answered", host_key_answered)?
		.func_wrap(MODULE, "host_turn_took", host_turn_took)?
		.func_wrap(MODULE, "host_now", host_now)?
		.func_wrap(MODULE, "host_log", host_log)?
		.func_wrap(MODULE, "host_add_fonts", host_add_fonts)?
		.func_wrap(MODULE, "host_text_layout", host_text_layout)?
		.func_wrap(MODULE, "host_clipboard_read", host_clipboard_read)?
		.func_wrap(MODULE, "host_clipboard_write", host_clipboard_write)?
		.func_wrap(
			MODULE,
			"host_clipboard_mime_types",
			host_clipboard_mime_types,
		)?
		.func_wrap(MODULE, "host_image_hold", host_image_hold)?
		.func_wrap(MODULE, "host_image_release", host_image_release)?;
	Ok(())
}

fn host_submit(mut caller: Caller<'_, Imports>, batch: u32, len: u32) -> Result<(), Trap> {
	let batch = read(&caller, batch, len)?;
	caller.data_mut().asked.push(Asked::Submit(batch));
	Ok(())
}

fn host_call(
	mut caller: Caller<'_, Imports>, request: u64, name: u32, name_len: u32, arguments: u32,
	arguments_len: u32,
) -> Result<(), Trap> {
	let call = Asked::Call {
		request: RequestId(request),
		name: read_text(&caller, name, name_len)?,
		arguments: read_text(&caller, arguments, arguments_len)?,
	};
	caller.data_mut().asked.push(call);
	Ok(())
}

fn host_open_stream(
	mut caller: Caller<'_, Imports>, request: u64, name: u32, name_len: u32, arguments: u32,
	arguments_len: u32,
) -> Result<(), Trap> {
	let open = Asked::OpenStream {
		request: RequestId(request),
		name: read_text(&caller, name, name_len)?,
		arguments: read_text(&caller, arguments, arguments_len)?,
	};
	caller.data_mut().asked.push(open);
	Ok(())
}

fn host_cancel(mut caller: Caller<'_, Imports>, request: u64) {
	caller
		.data_mut()
		.asked
		.push(Asked::Cancel(RequestId(request)));
}

fn host_reply(
	mut caller: Caller<'_, Imports>, call: u64, value: u32, len: u32,
) -> Result<(), Trap> {
	let reply = Asked::Reply {
		call: AppCallId(call),
		value: read_text(&caller, value, len)?,
	};
	caller.data_mut().asked.push(reply);
	Ok(())
}

fn host_fail(mut caller: Caller<'_, Imports>, call: u64, error: u32, len: u32) -> Result<(), Trap> {
	let fail = Asked::Fail {
		call: AppCallId(call),
		error: read_text(&caller, error, len)?,
	};
	caller.data_mut().asked.push(fail);
	Ok(())
}

fn host_claim_keys(mut caller: Caller<'_, Imports>, claims: u32, len: u32) -> Result<(), Trap> {
	let claims =
		decode_key_claims(&read(&caller, claims, len)?).map_err(undecoded("key claims"))?;
	caller.data_mut().asked.push(Asked::ClaimKeys(claims));
	Ok(())
}

fn host_key_answered(mut caller: Caller<'_, Imports>, key: u32, used: u32) {
	caller.data_mut().asked.push(Asked::KeyAnswered {
		key: KeyId(key),
		used: used != 0,
	});
}

fn host_turn_took(mut caller: Caller<'_, Imports>, nanos: u64) {
	caller
		.data_mut()
		.asked
		.push(Asked::TurnTook(Duration::from_nanos(nanos)));
}

#[expect(
	clippy::needless_pass_by_value,
	reason = "Wasmi hands an import its caller by value"
)]
fn host_now(caller: Caller<'_, Imports>) -> u64 {
	u64::try_from(caller.data().epoch.elapsed().as_nanos())
		.expect("the host runs for less than 584 years")
}

#[expect(
	clippy::needless_pass_by_value,
	reason = "Wasmi hands an import its caller by value"
)]
fn host_log(
	caller: Caller<'_, Imports>, level: u32, target: u32, target_len: u32, message: u32, len: u32,
) -> Result<(), Trap> {
	let level = match level {
		1 => Level::Error,
		2 => Level::Warn,
		3 => Level::Info,
		4 => Level::Debug,
		5 => Level::Trace,
		_ => {
			return Err(Trap::new(format!(
				"the guest logged at level {level}, which is none"
			)));
		}
	};
	let target = read_text(&caller, target, target_len)?;
	log::log!(target: &target, level, "{}", read_text(&caller, message, len)?);
	Ok(())
}

#[expect(
	clippy::needless_pass_by_value,
	reason = "Wasmi hands an import its caller by value"
)]
fn host_add_fonts(caller: Caller<'_, Imports>, fonts: u32, len: u32) -> Result<u32, Trap> {
	let fonts = decode_fonts(&read(&caller, fonts, len)?).map_err(undecoded("fonts"))?;
	let added = caller.data().fonts.add(fonts);
	if let Err(error) = &added {
		log::error!("the app's fonts were not added: {error:#}");
	}
	Ok(u32::from(added.is_ok()))
}

fn host_text_layout(
	caller: Caller<'_, Imports>, request: u32, len: u32, into: u32, cap: u32,
) -> Result<u32, Trap> {
	let layout = caller
		.data()
		.text_layouts
		.lay_out(&read(&caller, request, len)?);
	give(caller, into, cap, &layout)
}

fn host_clipboard_read(caller: Caller<'_, Imports>, into: u32, cap: u32) -> Result<u32, Trap> {
	let item = caller
		.data()
		.clipboard
		.read()
		.map(|item| encode_clipboard_item(&item));
	give(caller, into, cap, &item.unwrap_or_default())
}

#[expect(
	clippy::needless_pass_by_value,
	reason = "Wasmi hands an import its caller by value"
)]
fn host_clipboard_write(
	caller: Caller<'_, Imports>, item: u32, len: u32, sensitive: u32,
) -> Result<(), Trap> {
	let item =
		decode_clipboard_item(&read(&caller, item, len)?).map_err(undecoded("a clipboard item"))?;
	let clipboard = &caller.data().clipboard;
	if sensitive == 0 {
		clipboard.write(item);
	} else {
		clipboard.write_sensitive(item);
	}
	Ok(())
}

fn host_clipboard_mime_types(
	caller: Caller<'_, Imports>, into: u32, cap: u32,
) -> Result<u32, Trap> {
	let types = caller.data().clipboard.mime_types().join("\n");
	give(caller, into, cap, types.as_bytes())
}

/// Writes `bytes` at `into` if `cap` holds them, and returns how many there are.
fn give(mut caller: Caller<'_, Imports>, into: u32, cap: u32, bytes: &[u8]) -> Result<u32, Trap> {
	let len = u32::try_from(bytes.len()).expect("a host gives a guest less than 4 GiB");
	if len <= cap {
		let into = usize::try_from(into).expect("a `u32` fits in a `usize` here");
		memory(&caller)?.write(&mut caller, into, bytes)?;
	}
	Ok(len)
}

fn host_image_hold(
	mut caller: Caller<'_, Imports>, uri: u32, uri_len: u32, image: u32, len: u32,
) -> Result<(), Trap> {
	let uri = read_text(&caller, uri, uri_len)?;
	let image = decode_image(&uri, &read(&caller, image, len)?).map_err(undecoded("an image"))?;
	caller.data_mut().images.insert(uri, image);
	Ok(())
}

fn host_image_release(mut caller: Caller<'_, Imports>, uri: u32, uri_len: u32) -> Result<(), Trap> {
	let uri = read_text(&caller, uri, uri_len)?;
	caller.data_mut().images.remove(&uri);
	Ok(())
}

/// The trap of a guest that passed as a `what` bytes that do not decode as one.
fn undecoded(what: &'static str) -> impl FnOnce(DecodeError) -> Trap {
	move |error| {
		Trap::new(format!(
			"the guest passed {what} that does not decode: {error}"
		))
	}
}

fn memory(caller: &Caller<'_, Imports>) -> Result<Memory, Trap> {
	caller
		.get_export("memory")
		.and_then(Extern::into_memory)
		.ok_or_else(|| Trap::new("the guest exports no memory"))
}

/// Copies the `len` bytes at `at` of the guest's memory.
///
/// # Errors
///
/// Returns a trap if the guest's memory does not hold all of them.
fn read(caller: &Caller<'_, Imports>, at: u32, len: u32) -> Result<Vec<u8>, Trap> {
	let at = usize::try_from(at).expect("a `u32` fits in a `usize` here");
	let len = usize::try_from(len).expect("a `u32` fits in a `usize` here");
	memory(caller)?
		.data(caller)
		.get(at..at.saturating_add(len))
		.map(<[u8]>::to_vec)
		.ok_or_else(|| {
			Trap::new(format!(
				"the guest passed {len} bytes at {at}, past its memory"
			))
		})
}

/// Reads the text, `len` bytes of UTF-8 at `at`, of the guest's memory.
///
/// # Errors
///
/// Returns a trap if the guest's memory does not hold all of it, or it is not UTF-8.
fn read_text(caller: &Caller<'_, Imports>, at: u32, len: u32) -> Result<String, Trap> {
	String::from_utf8(read(caller, at, len)?)
		.map_err(|_| Trap::new(format!("the guest passed text at {at} that is not UTF-8")))
}
