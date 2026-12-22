// Adapted from gpui 0.3.0, `src/platform.rs`.

#![expect(
	clippy::doc_paragraphs_missing_punctuation,
	reason = "vendored from GPUI; kept close to upstream"
)]

mod keystroke;
mod platform_info;

use std::hash::{Hash, Hasher};

use gpui_android_wire as wire;
use gpui_util::collections::FxHasher;
pub use keystroke::*;
pub use platform_info::*;
use serde::{Deserialize, Serialize};

use crate::SharedString;

/// What kind of prompt styling to show
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PromptLevel {
	/// A prompt that is shown when the user should be notified of something
	Info,

	/// A prompt that is shown when the user needs to be warned of a potential problem
	Warning,

	/// A prompt that is shown when a critical problem has occurred
	Critical,
}

/// Prompt Button
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptButton {
	/// Ok button
	Ok(SharedString),
	/// Cancel button
	Cancel(SharedString),
	/// Other button
	Other(SharedString),
}

impl PromptButton {
	/// Create a button with label
	pub fn new(label: impl Into<SharedString>) -> Self {
		Self::Other(label.into())
	}

	/// Create an Ok button
	pub fn ok(label: impl Into<SharedString>) -> Self {
		Self::Ok(label.into())
	}

	/// Create a Cancel button
	pub fn cancel(label: impl Into<SharedString>) -> Self {
		Self::Cancel(label.into())
	}

	/// Returns true if this button is a cancel button.
	#[must_use]
	pub fn is_cancel(&self) -> bool {
		matches!(self, Self::Cancel(_))
	}

	/// Returns the label of the button
	#[must_use]
	pub fn label(&self) -> &SharedString {
		match self {
			Self::Ok(label) | Self::Cancel(label) | Self::Other(label) => label,
		}
	}
}

impl From<&str> for PromptButton {
	fn from(value: &str) -> Self {
		match value.to_lowercase().as_str() {
			"ok" => Self::Ok("OK".into()),
			"cancel" => Self::Cancel("Cancel".into()),
			_ => Self::Other(SharedString::from(value.to_owned())),
		}
	}
}

/// The style of the cursor (pointer)
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CursorStyle {
	/// The default cursor
	#[default]
	Arrow,

	/// A text input cursor
	/// corresponds to the CSS cursor value `text`
	IBeam,

	/// A crosshair cursor
	/// corresponds to the CSS cursor value `crosshair`
	Crosshair,

	/// A closed hand cursor
	/// corresponds to the CSS cursor value `grabbing`
	ClosedHand,

	/// An open hand cursor
	/// corresponds to the CSS cursor value `grab`
	OpenHand,

	/// A pointing hand cursor
	/// corresponds to the CSS cursor value `pointer`
	PointingHand,

	/// A resize left cursor
	/// corresponds to the CSS cursor value `w-resize`
	ResizeLeft,

	/// A resize right cursor
	/// corresponds to the CSS cursor value `e-resize`
	ResizeRight,

	/// A resize cursor to the left and right
	/// corresponds to the CSS cursor value `ew-resize`
	ResizeLeftRight,

	/// A resize up cursor
	/// corresponds to the CSS cursor value `n-resize`
	ResizeUp,

	/// A resize down cursor
	/// corresponds to the CSS cursor value `s-resize`
	ResizeDown,

	/// A resize cursor directing up and down
	/// corresponds to the CSS cursor value `ns-resize`
	ResizeUpDown,

	/// A resize cursor directing up-left and down-right
	/// corresponds to the CSS cursor value `nesw-resize`
	ResizeUpLeftDownRight,

	/// A resize cursor directing up-right and down-left
	/// corresponds to the CSS cursor value `nwse-resize`
	ResizeUpRightDownLeft,

	/// A cursor indicating that the item/column can be resized horizontally.
	/// corresponds to the CSS cursor value `col-resize`
	ResizeColumn,

	/// A cursor indicating that the item/row can be resized vertically.
	/// corresponds to the CSS cursor value `row-resize`
	ResizeRow,

	/// A text input cursor for vertical layout
	/// corresponds to the CSS cursor value `vertical-text`
	IBeamCursorForVerticalLayout,

	/// A cursor indicating that the operation is not allowed
	/// corresponds to the CSS cursor value `not-allowed`
	OperationNotAllowed,

	/// A cursor indicating that the operation will result in a link
	/// corresponds to the CSS cursor value `alias`
	DragLink,

	/// A cursor indicating that the operation will result in a copy
	/// corresponds to the CSS cursor value `copy`
	DragCopy,

	/// A cursor indicating that the operation will result in a context menu
	/// corresponds to the CSS cursor value `context-menu`
	ContextualMenu,
}

impl CursorStyle {
	pub(crate) fn to_wire(self) -> wire::PointerIcon {
		match self {
			Self::Arrow => wire::PointerIcon::Arrow,
			Self::IBeam => wire::PointerIcon::Text,
			Self::Crosshair => wire::PointerIcon::Crosshair,
			Self::ClosedHand => wire::PointerIcon::Grabbing,
			Self::OpenHand => wire::PointerIcon::Grab,
			Self::PointingHand => wire::PointerIcon::Hand,
			Self::ResizeLeft | Self::ResizeRight | Self::ResizeLeftRight | Self::ResizeColumn => {
				wire::PointerIcon::HorizontalDoubleArrow
			}
			Self::ResizeUp | Self::ResizeDown | Self::ResizeUpDown | Self::ResizeRow => {
				wire::PointerIcon::VerticalDoubleArrow
			}
			Self::ResizeUpLeftDownRight => wire::PointerIcon::TopLeftDiagonalDoubleArrow,
			Self::ResizeUpRightDownLeft => wire::PointerIcon::TopRightDiagonalDoubleArrow,
			Self::IBeamCursorForVerticalLayout => wire::PointerIcon::VerticalText,
			Self::OperationNotAllowed => wire::PointerIcon::NoDrop,
			Self::DragLink => wire::PointerIcon::Alias,
			Self::DragCopy => wire::PointerIcon::Copy,
			Self::ContextualMenu => wire::PointerIcon::ContextMenu,
		}
	}
}

/// A clipboard item that should be copied to the clipboard
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipboardItem {
	/// The entries in this clipboard item.
	pub entries: Vec<ClipboardEntry>,
}

/// What a [`ClipboardItem`] holds.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ClipboardEntry {
	/// A string entry
	String(ClipboardString),
}

impl ClipboardItem {
	/// Create a new `ClipboardItem::String` with no associated metadata
	#[must_use]
	pub fn new_string(text: String) -> Self {
		Self {
			entries: vec![ClipboardEntry::String(ClipboardString::new(text))],
		}
	}

	/// Create a new `ClipboardItem::String` with the given text and associated metadata
	#[must_use]
	pub fn new_string_with_metadata(text: String, metadata: String) -> Self {
		Self {
			entries: vec![ClipboardEntry::String(ClipboardString {
				text,
				metadata: Some(metadata),
			})],
		}
	}

	/// Create a new `ClipboardItem::String` with the given text and associated metadata
	///
	/// # Panics
	///
	/// Panics if the metadata has no JSON.
	pub fn new_string_with_json_metadata<T: Serialize>(text: String, metadata: T) -> Self {
		Self {
			entries: vec![ClipboardEntry::String(
				ClipboardString::new(text).with_json_metadata(metadata),
			)],
		}
	}

	/// Concatenates together all the [`ClipboardString`] entries in the item.
	/// Returns None if there is no text in them.
	#[must_use]
	pub fn text(&self) -> Option<String> {
		let mut answer = String::new();

		for entry in &self.entries {
			let ClipboardEntry::String(ClipboardString { text, metadata: _ }) = entry;
			answer.push_str(text);
		}

		if answer.is_empty() {
			None
		} else {
			Some(answer)
		}
	}

	/// If this item is one `ClipboardEntry::String`, returns its metadata.
	#[must_use]
	pub fn metadata(&self) -> Option<&String> {
		match self.entries() {
			[ClipboardEntry::String(clipboard_string)] => clipboard_string.metadata.as_ref(),
			_ => None,
		}
	}

	/// Get the item's entries
	#[must_use]
	pub fn entries(&self) -> &[ClipboardEntry] {
		&self.entries
	}

	/// Get owned versions of the item's entries
	pub fn into_entries(self) -> impl Iterator<Item = ClipboardEntry> {
		self.entries.into_iter()
	}
}

impl From<ClipboardString> for ClipboardEntry {
	fn from(value: ClipboardString) -> Self {
		Self::String(value)
	}
}

impl From<String> for ClipboardEntry {
	fn from(value: String) -> Self {
		Self::from(ClipboardString::from(value))
	}
}

impl From<ClipboardEntry> for ClipboardItem {
	fn from(value: ClipboardEntry) -> Self {
		Self {
			entries: vec![value],
		}
	}
}

impl From<String> for ClipboardItem {
	fn from(value: String) -> Self {
		Self::from(ClipboardEntry::from(value))
	}
}

/// A clipboard item that should be copied to the clipboard
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipboardString {
	/// The text content.
	pub text: String,
	/// Optional metadata associated with this clipboard string.
	pub metadata: Option<String>,
}

impl ClipboardString {
	/// Create a new clipboard string with the given text
	#[must_use]
	pub fn new(text: String) -> Self {
		Self {
			text,
			metadata: None,
		}
	}

	/// Return a new clipboard item with the metadata replaced by the given metadata,
	/// after serializing it as JSON.
	///
	/// # Panics
	///
	/// Panics if the metadata has no JSON.
	#[must_use]
	pub fn with_json_metadata<T: Serialize>(mut self, metadata: T) -> Self {
		self.metadata =
			Some(serde_json::to_string(&metadata).expect("the caller's metadata has JSON"));
		self
	}

	/// Get the text of the clipboard string
	#[must_use]
	pub fn text(&self) -> &String {
		&self.text
	}

	/// Get the owned text of the clipboard string
	#[must_use]
	pub fn into_text(self) -> String {
		self.text
	}

	/// Get the metadata of the clipboard string, formatted as JSON
	#[must_use]
	pub fn metadata_json<T>(&self) -> Option<T>
	where
		T: for<'a> Deserialize<'a>,
	{
		self.metadata
			.as_ref()
			.and_then(|m| serde_json::from_str(m).ok())
	}
}

impl From<String> for ClipboardString {
	fn from(value: String) -> Self {
		Self {
			text: value,
			metadata: None,
		}
	}
}

/// The format of an encoded [`Image`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ImageFormat {
	/// .png
	Png,
	/// .jpeg or .jpg
	Jpeg,
	/// .webp
	Webp,
	/// .gif
	Gif,
	/// .svg
	Svg,
	/// .bmp
	Bmp,
	/// .tif or .tiff
	Tiff,
	/// .ico
	Ico,
	/// Netpbm image formats (.pbm, .ppm, .pgm).
	Pnm,
}

impl ImageFormat {
	/// Returns the mime type for the `ImageFormat`
	#[must_use]
	pub const fn mime_type(self) -> &'static str {
		match self {
			Self::Png => "image/png",
			Self::Jpeg => "image/jpeg",
			Self::Webp => "image/webp",
			Self::Gif => "image/gif",
			Self::Svg => "image/svg+xml",
			Self::Bmp => "image/bmp",
			Self::Tiff => "image/tiff",
			Self::Ico => "image/ico",
			Self::Pnm => "image/x-portable-anymap",
		}
	}

	/// Returns the file extension for this image format (without leading dot).
	#[must_use]
	pub const fn extension(self) -> &'static str {
		match self {
			Self::Png => "png",
			Self::Jpeg => "jpg",
			Self::Webp => "webp",
			Self::Gif => "gif",
			Self::Svg => "svg",
			Self::Bmp => "bmp",
			Self::Tiff => "tiff",
			Self::Ico => "ico",
			Self::Pnm => "pnm",
		}
	}

	/// Returns the `ImageFormat` for the given mime type, including known aliases.
	#[must_use]
	pub fn from_mime_type(mime_type: &str) -> Option<Self> {
		match mime_type {
			"image/png" => Some(Self::Png),
			"image/jpeg" | "image/jpg" => Some(Self::Jpeg),
			"image/webp" => Some(Self::Webp),
			"image/gif" => Some(Self::Gif),
			"image/svg+xml" => Some(Self::Svg),
			"image/bmp" => Some(Self::Bmp),
			"image/tiff" | "image/tif" => Some(Self::Tiff),
			"image/ico" => Some(Self::Ico),
			"image/x-portable-anymap" => Some(Self::Pnm),
			_ => None,
		}
	}
}

/// An image, with a format and certain bytes
///
/// The host decodes it, and goes by its bytes for the format they are in. Android has no decoder
/// for [`ImageFormat::Tiff`] and [`ImageFormat::Pnm`], which fail to load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
	/// The image format the bytes represent (e.g. PNG)
	pub format: ImageFormat,
	/// The raw image bytes
	pub bytes: Vec<u8>,
	/// The unique ID for the image
	pub id: u64,
}

impl Hash for Image {
	fn hash<H: Hasher>(&self, state: &mut H) {
		state.write_u64(self.id);
	}
}

impl Image {
	/// An empty image containing no data
	#[must_use]
	pub fn empty() -> Self {
		Self::from_bytes(ImageFormat::Png, Vec::new())
	}

	/// Create an image from a format and bytes
	#[must_use]
	pub fn from_bytes(format: ImageFormat, bytes: Vec<u8>) -> Self {
		let mut hasher = FxHasher::default();
		bytes.hash(&mut hasher);
		Self {
			id: hasher.finish(),
			format,
			bytes,
		}
	}

	/// Get this image's ID, which another image with the same bytes has too
	#[must_use]
	pub fn id(&self) -> u64 {
		self.id
	}
}
