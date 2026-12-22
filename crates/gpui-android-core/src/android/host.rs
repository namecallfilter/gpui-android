use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use crate::ClipboardItem;
use crate::android::content::NoContentFiles;
use crate::android::monospaced::Monospaced;
use crate::android::{ContentFiles, HostRequest, KeyClaims, KeyId};

/// Whatever shows the app: it owns the native views and receives every change to them.
///
/// A host is attached and detached with [`HostEvent`](crate::android::HostEvent)s, and is sent
/// batches only while attached.
pub trait Host {
	/// Takes everything that changed since the last batch, encoded as the `gpui-android-wire` crate
	/// documents.
	///
	/// A batch is one complete tree state. The host applies it whole, so that what is on screen is
	/// never part of those changes without the rest, and then reports it with
	/// [`HostEvent::Applied`](crate::android::HostEvent::Applied). It is sent no other batch until
	/// it has.
	///
	/// A batch can reach a host after it detached, and names the attachment it was written for,
	/// so that the host can drop it.
	fn submit(&mut self, batch: Vec<u8>);

	/// Is told that a turn of the app took `took`, from the event or task that started it to the end of
	/// the batch it sent, if any, which a host can show. By default it is dropped.
	fn turn_took(&mut self, _took: Duration) {}

	/// Takes the keys that the app could use from now on, in place of those it took before. Before the
	/// first, the app could use none. By default they are dropped, and the host offers the app no key.
	fn claim_keys(&mut self, _claims: KeyClaims) {}

	/// Is told whether the app used the key that the host offered as `key`. Each key that the app was
	/// offered is answered once, in the order they were offered, unless the host detaches first. One
	/// that could be the first of a key binding is answered once the rest of it has gone down, or a
	/// second has passed. By default the answer is dropped.
	fn key_answered(&mut self, _key: KeyId, _used: bool) {}

	/// Takes `request`, which asks or answers the app's own Android code, whether or not the host is
	/// attached. By default it is dropped, and never answered.
	fn request(&mut self, _request: HostRequest) {}

	/// Returns where [`TextSystem::add_fonts`](crate::TextSystem::add_fonts) adds fonts, which the
	/// app asks for once, as it starts. A host that draws no text has fonts added to nothing, as
	/// upstream GPUI does with no platform to draw text.
	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(NoFonts)
	}

	/// Returns what lays texts out for the app as the host does, which the app asks for once, as it
	/// starts. By default each character is as wide as every other, as on upstream GPUI's test
	/// platform, which is right for a host that draws no text.
	fn text_layouts(&self) -> Arc<dyn TextLayouts> {
		Arc::new(Monospaced)
	}

	/// Returns the clipboard that the app reads and writes, which the app asks for once, as it starts. A
	/// host that has none gives the app one of its own, as upstream GPUI's test platform does.
	fn clipboard(&self) -> Box<dyn Clipboard> {
		Box::new(AppClipboard::default())
	}

	/// Returns how the app opens the files behind `content` URIs, which the app asks for once, as it
	/// starts. A host that has none fails to open any.
	fn content_files(&self) -> Arc<dyn ContentFiles> {
		Arc::new(NoContentFiles)
	}
}

/// The fonts that a host draws text in, which an app adds to from any thread.
pub trait Fonts: Send + Sync {
	/// Adds `fonts`, each the bytes of a TrueType or OpenType font or a collection of them, to the
	/// families that their data names. A batch sent after this returns draws text in those
	/// families in them, and text the host has drawn in a family that gains a font is laid out
	/// again in it.
	///
	/// # Errors
	///
	/// Returns an error, and adds none of `fonts`, if any is not a font the host can read.
	fn add(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()>;
}

/// Lays texts out for the app as its host lays out those it shows, without the thread that the host
/// shows them on.
pub trait TextLayouts: Send + Sync {
	/// Returns how the host lays out the text that `request` asks for, as an encoded
	/// `gpui_android_wire::TextLayout`. The request is an encoded
	/// `gpui_android_wire::TextLayoutRequest`.
	fn lay_out(&self, request: &[u8]) -> Vec<u8>;
}

struct NoFonts;

impl Fonts for NoFonts {
	fn add(&self, _fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
		Ok(())
	}
}

/// The clipboard of a host, on the app's thread.
pub trait Clipboard {
	/// Returns what is on the clipboard, or `None` if there is nothing that an item can hold or the app
	/// may not read it now.
	fn read(&self) -> Option<ClipboardItem>;

	/// Puts `item` on the clipboard in place of what is there, where [`read`](Self::read) finds it as
	/// soon as this returns.
	fn write(&self, item: ClipboardItem);

	/// Puts `item` on the clipboard as [`write`](Self::write) does, marked as sensitive, as a password
	/// is.
	fn write_sensitive(&self, item: ClipboardItem);

	/// Returns the MIME types of what is on the clipboard without reading it, or none if there is
	/// nothing or the app may not read it now.
	fn mime_types(&self) -> Vec<String>;
}

/// A clipboard that only the app has.
#[derive(Default)]
struct AppClipboard(RefCell<Option<ClipboardItem>>);

impl Clipboard for AppClipboard {
	fn read(&self) -> Option<ClipboardItem> {
		self.0.borrow().clone()
	}

	fn write(&self, item: ClipboardItem) {
		self.0.replace(Some(item));
	}

	fn write_sensitive(&self, item: ClipboardItem) {
		self.write(item);
	}

	fn mime_types(&self) -> Vec<String> {
		self.0
			.borrow()
			.iter()
			.map(|_| "text/plain".to_owned())
			.collect()
	}
}
