//! The guest's half of the ABI: the exports that its host drives it with, and the [`Host`] that it
//! reaches its host through.

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{mem, panic};

use anyhow::anyhow;
use log::{LevelFilter, Log, Metadata, Record};

use crate::android::wasm::codec::{encode_fonts, encode_image};
use crate::android::wasm::{
	ABI_VERSION, decode_clipboard_item, decode_event, encode_clipboard_item, encode_key_claims,
};
use crate::android::{
	self, Clipboard, Engine, EventQueue, EventSender, Fonts, Host, HostRequest, KeyClaims, KeyId,
	TextLayouts,
};
use crate::application::DEFER_DELETE_DELAY;
use crate::image_location::ImageData;
use crate::{ClipboardItem, executor};

#[link(wasm_import_module = "gpui_android")]
// SAFETY: these are the imports that the module documents. A host reads the guest's memory only
// where a pointer and its length say, before the import returns, and writes it only where
// `host_text_layout`, `host_clipboard_read` and `host_clipboard_mime_types` are given to, which are
// therefore unsafe.
unsafe extern "C" {
	safe fn host_submit(batch: *const u8, len: usize);
	safe fn host_call(
		request: u64, name: *const u8, name_len: usize, arguments: *const u8, arguments_len: usize,
	);
	safe fn host_open_stream(
		request: u64, name: *const u8, name_len: usize, arguments: *const u8, arguments_len: usize,
	);
	safe fn host_cancel(request: u64);
	safe fn host_reply(call: u64, value: *const u8, len: usize);
	safe fn host_fail(call: u64, error: *const u8, len: usize);
	safe fn host_claim_keys(claims: *const u8, len: usize);
	safe fn host_key_answered(key: u32, used: bool);
	safe fn host_turn_took(nanos: u64);
	safe fn host_now() -> u64;
	safe fn host_log(
		level: u32, target: *const u8, target_len: usize, message: *const u8, len: usize,
	);
	safe fn host_add_fonts(fonts: *const u8, len: usize) -> bool;
	/// # Safety
	///
	/// `into` is where `cap` bytes of the guest's memory may be written.
	fn host_text_layout(request: *const u8, len: usize, into: *mut u8, cap: usize) -> usize;
	fn host_clipboard_read(into: *mut u8, cap: usize) -> usize;
	safe fn host_clipboard_write(item: *const u8, len: usize, sensitive: bool);
	/// # Safety
	///
	/// `into` is where `cap` bytes of the guest's memory may be written.
	fn host_clipboard_mime_types(into: *mut u8, cap: usize) -> usize;
	safe fn host_image_hold(uri: *const u8, uri_len: usize, image: *const u8, len: usize);
	safe fn host_image_release(uri: *const u8, uri_len: usize);
}

// SAFETY: the linker defines it, to run the constructors of the code it links into the guest.
unsafe extern "C" {
	fn __wasm_call_ctors();
}

// SAFETY: `#[gpui::android::main]` is what defines this symbol, as a safe function of this signature.
unsafe extern "Rust" {
	safe fn gpui_android_main();
}

thread_local! {
	// A guest has one thread, which runs every export.
	static GUEST: RefCell<Guest> = const { RefCell::new(Guest::Unstarted) };
	static INBOX: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Where a guest is in its life.
enum Guest {
	Unstarted,
	/// The entry point runs, with the host's end of the queue it was connected to.
	Starting(EventSender),
	Running(Box<Running>),
}

/// The app that a guest runs.
struct Running {
	engine: Engine,
	queue: EventQueue,
	/// The host's end of `queue`, which takes the events the host hands the guest.
	events: EventSender,
	/// Deadline to flush deferred row deletions if no other batch carries them first.
	delete_flush_at: Option<Instant>,
}

impl Running {
	/// Runs the app's turns until it waits for its host, and returns when the first timer that
	/// waits is due.
	fn run_until_idle(&mut self) -> Option<Instant> {
		loop {
			let next_timer = executor::run_background();
			match self.queue.try_recv() {
				Some(message) => {
					let alive = self.engine.handle_queued(message, &mut self.queue);
					assert!(alive, "the guest keeps the host's end of the queue");
				}
				None if self.engine.has_pending_effects() => self.engine.turn(|_| {}),
				None => {
					if self.engine.has_deferred_deletes() {
						let now = Instant::now();
						if let Some(deadline) = self.delete_flush_at
							&& now >= deadline
						{
							self.delete_flush_at = None;
							self.engine.flush_deferred_deletes();
							continue;
						}
						let deadline = *self.delete_flush_at.get_or_insert_with(|| {
							now.checked_add(DEFER_DELETE_DELAY)
								.unwrap_or(Instant(Duration::MAX))
						});
						return Some(next_timer.map_or(deadline, |timer| timer.min(deadline)));
					}
					self.delete_flush_at = None;
					return next_timer;
				}
			}
		}
	}
}

/// Keeps the app that `engine` runs and `queue` brings the events and tasks of, which the host
/// runs from now on through the exports. [`Application::run`](crate::Application::run) calls it
/// once the app has launched.
///
/// # Panics
///
/// Panics if the guest's entry point is not what runs the app, or it runs another first.
pub(crate) fn launched(engine: Engine, queue: EventQueue) {
	GUEST.with_borrow_mut(|guest| {
		let Guest::Starting(events) = mem::replace(guest, Guest::Unstarted) else {
			panic!("a guest runs one app, from its entry point");
		};
		*guest = Guest::Running(Box::new(Running {
			engine,
			queue,
			events,
			delete_flush_at: None,
		}));
	});
}

/// A point on the host's clock, which `host_now` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Instant(Duration);

impl Instant {
	pub(crate) fn now() -> Self {
		Self(Duration::from_nanos(host_now()))
	}

	pub(crate) fn elapsed(self) -> Duration {
		Self::now().0.saturating_sub(self.0)
	}

	pub(crate) fn checked_add(self, duration: Duration) -> Option<Self> {
		self.0.checked_add(duration).map(Self)
	}

	/// The nanoseconds of the host's clock that this is at, or `u64::MAX` past those it counts,
	/// which is never.
	fn nanos(self) -> u64 {
		u64::try_from(self.0.as_nanos()).unwrap_or(u64::MAX)
	}
}

/// The host of a guest, which the guest's imports reach.
struct GuestHost;

impl Host for GuestHost {
	fn submit(&mut self, batch: Vec<u8>) {
		host_submit(batch.as_ptr(), batch.len());
	}

	fn request(&mut self, request: HostRequest) {
		match request {
			HostRequest::Call {
				request,
				name,
				arguments,
			} => host_call(
				request.0,
				name.as_ptr(),
				name.len(),
				arguments.as_ptr(),
				arguments.len(),
			),
			HostRequest::OpenStream {
				request,
				name,
				arguments,
			} => host_open_stream(
				request.0,
				name.as_ptr(),
				name.len(),
				arguments.as_ptr(),
				arguments.len(),
			),
			HostRequest::Cancel { request } => host_cancel(request.0),
			HostRequest::Reply { call, value } => host_reply(call.0, value.as_ptr(), value.len()),
			HostRequest::Fail { call, error } => host_fail(call.0, error.as_ptr(), error.len()),
		}
	}

	fn claim_keys(&mut self, claims: KeyClaims) {
		let claims = encode_key_claims(&claims);
		host_claim_keys(claims.as_ptr(), claims.len());
	}

	fn key_answered(&mut self, key: KeyId, used: bool) {
		host_key_answered(key.0, used);
	}

	fn turn_took(&mut self, took: Duration) {
		host_turn_took(u64::try_from(took.as_nanos()).expect("a turn takes less than 584 years"));
	}

	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(Self)
	}

	fn text_layouts(&self) -> Arc<dyn TextLayouts> {
		Arc::new(Self)
	}

	fn clipboard(&self) -> Box<dyn Clipboard> {
		Box::new(Self)
	}
}

impl TextLayouts for GuestHost {
	fn lay_out(&self, request: &[u8]) -> Vec<u8> {
		/// The bytes that hold the layout of a text of some 100 lines, which is then laid out once.
		const MOST_LAYOUTS: usize = 4096;

		read_from_host(MOST_LAYOUTS, |into, cap| {
			// SAFETY: `read_from_host` passes a buffer of as many bytes as it says.
			unsafe { host_text_layout(request.as_ptr(), request.len(), into, cap) }
		})
	}
}

impl Fonts for GuestHost {
	fn add(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
		let fonts = encode_fonts(&fonts);
		if host_add_fonts(fonts.as_ptr(), fonts.len()) {
			Ok(())
		} else {
			Err(anyhow!(
				"the host could not read the fonts, and added none, as its log says"
			))
		}
	}
}

impl Clipboard for GuestHost {
	fn read(&self) -> Option<ClipboardItem> {
		// SAFETY: `read_from_host` passes a buffer of as many bytes as it says.
		let item = read_from_host(0, |into, cap| unsafe { host_clipboard_read(into, cap) });
		if item.is_empty() {
			return None;
		}
		let item = decode_clipboard_item(&item)
			.unwrap_or_else(|error| panic!("the host wrote no clipboard item: {error}"));
		Some(item)
	}

	fn write(&self, item: ClipboardItem) {
		let item = encode_clipboard_item(&item);
		host_clipboard_write(item.as_ptr(), item.len(), false);
	}

	fn write_sensitive(&self, item: ClipboardItem) {
		let item = encode_clipboard_item(&item);
		host_clipboard_write(item.as_ptr(), item.len(), true);
	}

	fn mime_types(&self) -> Vec<String> {
		// SAFETY: `read_from_host` passes a buffer of as many bytes as it says.
		let types = read_from_host(0, |into, cap| unsafe {
			host_clipboard_mime_types(into, cap)
		});
		let types = String::from_utf8(types).expect("the host writes the MIME types as UTF-8");
		types.lines().map(str::to_owned).collect()
	}
}

/// Reads what `read` writes into a buffer of the guest's, of `cap` bytes at first, which returns how
/// long it is and writes it only if the buffer holds it, or returns 0 for nothing.
fn read_from_host(cap: usize, read: impl Fn(*mut u8, usize) -> usize) -> Vec<u8> {
	let mut bytes = vec![0; cap];
	loop {
		let len = read(bytes.as_mut_ptr(), bytes.len());
		// The clipboard can change between two reads, so it is read until the buffer holds it.
		if len <= bytes.len() {
			bytes.truncate(len);
			return bytes;
		}
		bytes.resize(len, 0);
	}
}

/// When, on the host's clock, the guest first named an image that it has in memory. The clock runs
/// on across the guests that replace each other, so no guest before this one gave it.
pub(crate) fn first_image_named() -> u64 {
	static NAMED: OnceLock<Instant> = OnceLock::new();
	NAMED.get_or_init(Instant::now).nanos()
}

/// Gives the host the image `data`, which the app has in memory from now on at `uri`.
pub(crate) fn hold_image(uri: &str, data: &ImageData) {
	let image = encode_image(data);
	host_image_hold(uri.as_ptr(), uri.len(), image.as_ptr(), image.len());
}

/// Tells the host that the app no longer has the image at `uri`.
pub(crate) fn release_image(uri: &str) {
	host_image_release(uri.as_ptr(), uri.len());
}

/// Hands the records of the `log` crate to the host.
struct HostLog;

impl Log for HostLog {
	fn enabled(&self, metadata: &Metadata<'_>) -> bool {
		metadata.level() <= log::max_level()
	}

	fn log(&self, record: &Record<'_>) {
		if self.enabled(record.metadata()) {
			let target = record.target();
			let message = record.args().to_string();
			host_log(
				record.level() as u32,
				target.as_ptr(),
				target.len(),
				message.as_ptr(),
				message.len(),
			);
		}
	}

	fn flush(&self) {}
}

#[unsafe(no_mangle)]
extern "C" fn gpui_android_abi_version() -> u32 {
	ABI_VERSION
}

#[unsafe(no_mangle)]
extern "C" fn gpui_android_start() -> u64 {
	let unstarted = GUEST.with_borrow(|guest| matches!(guest, Guest::Unstarted));
	assert!(unstarted, "the host starts a guest once");
	// SAFETY: nothing ran before this, and nothing runs it again, as the guest is started once.
	unsafe { __wasm_call_ctors() };
	// An app that sets a logger of its own in a constructor keeps it.
	if log::set_logger(&HostLog).is_ok() {
		log::set_max_level(LevelFilter::Info);
	}
	panic::set_hook(Box::new(|panic| log::error!("{panic}")));

	let (events, queue) = android::event_queue();
	android::connect(GuestHost, queue);
	GUEST.set(Guest::Starting(events));
	gpui_android_main();
	with_running(Running::run_until_idle)
}

#[unsafe(no_mangle)]
extern "C" fn gpui_android_inbox(len: usize) -> *mut u8 {
	INBOX.with_borrow_mut(|inbox| {
		inbox.clear();
		inbox.resize(len, 0);
		inbox.as_mut_ptr()
	})
}

#[unsafe(no_mangle)]
extern "C" fn gpui_android_event(len: usize) -> u64 {
	let event = INBOX.with_borrow(|inbox| {
		let bytes = inbox
			.get(..len)
			.expect("the host writes no more of an event than the inbox it asked for holds");
		decode_event(bytes)
	});
	let event =
		event.unwrap_or_else(|error| panic!("the host wrote no event into the inbox: {error}"));
	with_running(|running| {
		running
			.events
			.send(event)
			.expect("the guest keeps the queue");
		running.run_until_idle()
	})
}

#[unsafe(no_mangle)]
extern "C" fn gpui_android_wake() -> u64 {
	with_running(Running::run_until_idle)
}

/// Runs `run` on the app that the guest runs, and returns when the timer that it gives is due, as
/// an export does.
fn with_running(run: impl FnOnce(&mut Running) -> Option<Instant>) -> u64 {
	let next_timer = GUEST.with_borrow_mut(|guest| match guest {
		Guest::Running(running) => run(running),
		Guest::Unstarted => panic!("the host starts the guest before it calls another export"),
		Guest::Starting(_) => {
			panic!("the function marked `#[gpui::android::main]` returned without running an app")
		}
	});
	next_timer.map_or(u64::MAX, Instant::nanos)
}
