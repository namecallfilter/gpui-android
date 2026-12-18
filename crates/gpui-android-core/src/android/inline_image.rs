use std::ops::Range;

use super::{InlineElement, TextWithElements};
use crate::element::seal::Sealed;
use crate::{ImageSource, Pixels, SharedUri, Size, StyledText};

/// An image that a text shows in the place of a part of it, as a chat app shows an emote.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineImage {
	pub(crate) source: ImageSource,
	pub(crate) size: Size<Pixels>,
}

impl InlineImage {
	/// An image that is loaded from `source`, as [`img`](crate::img) loads one, and takes `size`
	/// on its line.
	///
	/// # Panics
	///
	/// Panics if a side of `size` is negative or not finite.
	#[must_use]
	pub fn new(source: impl Into<ImageSource>, size: Size<Pixels>) -> Self {
		let drawable = |side: Pixels| f32::from(side).is_finite() && side >= Pixels::ZERO;
		assert!(
			drawable(size.width) && drawable(size.height),
			"invalid inline image size {size:?}"
		);
		Self {
			source: source.into(),
			size,
		}
	}

	/// An image that draws nothing and takes `size` on its line.
	pub(crate) fn placeholder(size: Size<Pixels>) -> Self {
		Self {
			source: SharedUri::default().into(),
			size,
		}
	}
}

/// What this engine adds to [`StyledText`].
///
/// # Examples
///
/// ```
/// use gpui::android::{InlineImage, StyledTextExt};
/// use gpui::{SharedUri, StyledText, px, size};
///
/// let wave = InlineImage::new(
/// 	SharedUri::from("file:///android_asset/wave.png"),
/// 	size(px(20.), px(20.)),
/// );
/// let line = StyledText::new("Hello :wave:").with_inline_images([(6..12, wave)]);
/// ```
pub trait StyledTextExt: Sealed {
	/// Shows each of `images` in the place of the range of bytes of the text that it comes with.
	/// The ranges are in the order they are in the text, and no two of them overlap.
	///
	/// An image takes the place of all of its range as one piece, which a line neither breaks nor
	/// cuts with its ellipsis. A run or a highlight that covers a part of the range styles only the
	/// text around it: the image is drawn with no color, background, underline or strikethrough.
	/// The text of the range is what an accessibility service reads in the image's place.
	///
	/// The image is as wide and as high on its line as its size, in pixels that do not follow the
	/// system font scale. It is drawn as large as fits in that size, keeping its ratio, with its
	/// middle at the middle of the line. A line is as high as the highest image on it where that
	/// is higher than its line height, and its text stays in its middle. The text is laid out
	/// before any image is loaded, so loading one changes nothing but what is drawn: nothing is
	/// drawn in an image's place until its image is loaded, and nothing if it cannot be.
	///
	/// # Panics
	///
	/// Panics if a range is empty, starts before the one before it ends, ends past the text, or
	/// starts or ends between the bytes of a character.
	#[must_use]
	fn with_inline_images(
		self, images: impl IntoIterator<Item = (Range<usize>, InlineImage)>,
	) -> Self;

	/// Shows each of `elements` in the place of the range of bytes of the text that it comes
	/// with, as Compose's `InlineTextContent` does. No two of the ranges, nor one of them and an
	/// inline image of the text, overlap.
	///
	/// An element takes the place of its range as an inline image of its size does, and is laid
	/// out in a box of that size. The returned element is a div that holds the text and the
	/// boxes, and the host moves each box to where the text draws its range once the div is laid
	/// out: the layout itself, and so a frame that follows a box's, puts the box under the text.
	/// A box is not drawn while a line clamp or an ellipsis cuts the text before its range. The
	/// text of the range is what an accessibility service reads in the element's place, and the
	/// element is read on its own.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{InlineElement, StyledTextExt};
	/// use gpui::{ParentElement, StyledText, div, px, size};
	///
	/// let badge = InlineElement::new(div().child("new"), size(px(40.), px(20.)));
	/// let line = StyledText::new("A [new] feature").with_inline_elements([(2..7, badge)]);
	/// ```
	///
	/// # Panics
	///
	/// Panics if a range is empty, overlaps another or one of the text's inline images, ends
	/// past the text, or starts or ends between the bytes of a character.
	#[must_use]
	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements;

	/// Lets a long press on the text select the word under the finger, as Android's selectable
	/// text does. A handle at each end of the selection moves that end, and Android's floating
	/// menu over it copies the selection to the clipboard, shares it or selects all of the text.
	/// A tap on the text, a copy, a share or a change of the text ends the selection. A selection
	/// is of one text, and an inline image is copied as the text of its range.
	///
	/// A selectable text takes every touch that comes down on it, so a tap on it clicks no element
	/// around it, but a finger that moves still scrolls the page it is in.
	#[must_use]
	fn selectable(self) -> Self;
}

impl StyledTextExt for StyledText {
	fn with_inline_images(
		self, images: impl IntoIterator<Item = (Range<usize>, InlineImage)>,
	) -> Self {
		self.with_images(images.into_iter().collect())
	}

	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements {
		TextWithElements::new(self, elements.into_iter().collect())
	}

	fn selectable(mut self) -> Self {
		self.selectable = true;
		self
	}
}
