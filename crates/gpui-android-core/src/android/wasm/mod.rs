//! The ABI between an app built for `wasm32-unknown-unknown`, the guest, and the native host that
//! runs it. What crosses it is what crosses between the engine and its [`Host`](super::Host) on
//! Android: batches of the `gpui-android-wire` crate one way, and
//! [`HostEvent`](super::HostEvent)s the other.
//!
//! The guest runs the engine and the app, from the entry point that
//! [`#[gpui::android::main]`](macro@super::main) marks, as the app thread does on Android. The rest
//! stays native, with the host: it lays the views out with Taffy, rasterizes SVGs and shows the
//! views.
//!
//! A guest has one thread, which the host drives. Each export that runs the app runs its turns until
//! it waits, and returns when it next wants to be woken: in nanoseconds of the clock that
//! `host_now` reads, or `u64::MAX` if it waits only for the host. The background executor runs its
//! tasks on that thread, between the app's turns, so a task that blocks holds the app up.
//!
//! # Exports
//!
//! ```text
//! gpui_android_abi_version() -> u32           ABI_VERSION, which the host checks first
//! gpui_android_start() -> u64                 runs the constructors that register actions, then the entry point
//! gpui_android_inbox(len: usize) -> *mut u8   a buffer of len zeroes, for the host to write the next event into
//! gpui_android_event(len: usize) -> u64       handles the event that the inbox starts with, len bytes long
//! gpui_android_wake() -> u64                  runs the timers that are due
//! ```
//!
//! The host calls `gpui_android_start` once, before any other export but the version, and calls no
//! export while the guest is in one of its imports.
//!
//! # Imports, of the module `gpui_android`
//!
//! ```text
//! host_submit(batch: *const u8, len: usize)                   Host::submit
//! host_call(request: u64, name: *const u8, name_len: usize, arguments: *const u8, arguments_len: usize)
//!                                                             HostRequest::Call
//! host_open_stream(request: u64, name: *const u8, name_len: usize, arguments: *const u8, arguments_len: usize)
//!                                                             HostRequest::OpenStream
//! host_cancel(request: u64)                                   HostRequest::Cancel
//! host_reply(call: u64, value: *const u8, len: usize)         HostRequest::Reply
//! host_fail(call: u64, error: *const u8, len: usize)          HostRequest::Fail
//! host_claim_keys(claims: *const u8, len: usize)              Host::claim_keys, as encode_key_claims encodes them
//! host_key_answered(key: u32, used: bool)                     Host::key_answered
//! host_turn_took(nanos: u64)                                  Host::turn_took
//! host_now() -> u64                                           nanoseconds since a point that stays the same while the guest runs
//! host_log(level: u32, target: *const u8, target_len: usize, message: *const u8, len: usize)
//!                                                             a record of the `log` crate, from 1 for an error to 5 for a trace
//! host_add_fonts(fonts: *const u8, len: usize) -> bool        Fonts::add, of the fonts as the codec encodes them: false if it failed
//! host_text_layout(request: *const u8, len: usize, into: *mut u8, cap: usize) -> usize
//!                                                             TextLayouts::lay_out: the length of the layout, which the host
//!                                                             writes at `into` if `cap` holds it
//! host_clipboard_read(into: *mut u8, cap: usize) -> usize     Clipboard::read: the length of the item as encode_clipboard_item
//!                                                             encodes it, which the host writes at `into` if `cap` holds it, or 0
//!                                                             if there is none
//! host_clipboard_write(item: *const u8, len: usize, sensitive: bool)
//!                                                             Clipboard::write, or write_sensitive if `sensitive`, of the item
//!                                                             as encode_clipboard_item encodes it
//! host_clipboard_mime_types(into: *mut u8, cap: usize) -> usize
//!                                                             Clipboard::mime_types, each on a line, as host_clipboard_read
//!                                                             gives the item
//! host_image_hold(uri: *const u8, uri_len: usize, image: *const u8, len: usize)
//!                                                             an image that the app has in memory from now on, at its URI, as
//!                                                             the codec encodes it, which decode_image holds
//! host_image_release(uri: *const u8, uri_len: usize)          the image at the URI, which the app no longer has
//! ```
//!
//! In WebAssembly a pointer, a `usize`, a `u32` and a `bool`, 0 or 1, are an `i32`, and a `u64` is
//! an `i64`. Text is UTF-8. A pointer and its length are of the guest's memory, which the host
//! reads before the import returns, and writes only for `host_text_layout`, `host_clipboard_read`
//! and `host_clipboard_mime_types`. A panic logs its message as an error, and then traps.
//!
//! A guest has none of the device's content files, but the default of
//! [`Host`](super::Host).

mod codec;
#[cfg(target_arch = "wasm32")]
mod guest;

pub use codec::{
	DecodeError, HeldImage, decode_clipboard_item, decode_event, decode_fonts, decode_image,
	decode_key_claims, encode_clipboard_item, encode_event, encode_key_claims,
};
#[cfg(target_arch = "wasm32")]
pub(crate) use guest::{Instant, first_image_named, hold_image, launched, release_image};

/// The version of this ABI: of the exports, the imports, and the encodings of the codec, such as
/// [`encode_event`] and [`encode_key_claims`]. It changes with any of them, including a change to
/// what a [`HostEvent`](super::HostEvent) holds. A host runs only a guest whose
/// `gpui_android_abi_version` returns its own.
pub const ABI_VERSION: u32 = 7;
