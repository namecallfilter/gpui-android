use std::ops::Range;

use gpui_android_wire::InlineAlignment;

use super::InlineImage;
use super::text_input::utf16_len;
use crate::{
	AnyElement, Div, InteractiveText, IntoElement, ParentElement, Pixels, Size, Styled, StyledText,
	div,
};

/// An element that a text shows in the place of a part of it, as Compose's `InlineTextContent`
/// does: a button, a chip or a badge in a paragraph.
#[derive(Debug)]
pub struct InlineElement {
	element: AnyElement,
	size: Size<Pixels>,
	alignment: InlineAlignment,
}

impl InlineElement {
	/// `element` in a box that takes `size` on its line.
	///
	/// # Panics
	///
	/// Panics if a side of `size` is negative or not finite.
	#[must_use]
	pub fn new(element: impl IntoElement, size: Size<Pixels>) -> Self {
		let drawable = |side: Pixels| f32::from(side).is_finite() && side >= Pixels::ZERO;
		assert!(
			drawable(size.width) && drawable(size.height),
			"invalid inline element size {size:?}"
		);
		Self {
			element: element.into_any_element(),
			size,
			alignment: InlineAlignment::Center,
		}
	}

	/// Puts the element at `alignment` on its line, as [`InlineImage::align`] puts an image.
	#[must_use]
	pub fn align(mut self, alignment: InlineAlignment) -> Self {
		self.alignment = alignment;
		self
	}
}

/// A text with elements in the place of parts of it, which
/// [`StyledTextExt::with_inline_elements`](super::StyledTextExt::with_inline_elements) and
/// [`InteractiveTextExt::with_inline_elements`](super::InteractiveTextExt::with_inline_elements)
/// make.
#[derive(Debug)]
pub struct TextWithElements {
	text: AnyElement,
	boxes: Vec<AnyElement>,
}

impl TextWithElements {
	/// `text` with each of `elements` in the place of the range it comes with.
	///
	/// # Panics
	///
	/// Panics if a range is empty, overlaps another or one of the text's inline images, ends
	/// past the text, or starts or ends between the bytes of a character.
	pub(crate) fn new(text: StyledText, elements: Vec<(Range<usize>, InlineElement)>) -> Self {
		let (text, boxes) = placed(text, elements);
		Self {
			text: text.into_any_element(),
			boxes,
		}
	}

	/// What [`new`](Self::new) makes of the text of `interactive`, which still presses its ranges.
	///
	/// # Panics
	///
	/// Panics as [`new`](Self::new) does.
	pub(crate) fn interactive(
		mut interactive: InteractiveText, elements: Vec<(Range<usize>, InlineElement)>,
	) -> Self {
		let (text, boxes) = placed(interactive.text, elements);
		interactive.text = text;
		Self {
			text: interactive.into_any_element(),
			boxes,
		}
	}
}

/// `text` with an image that draws nothing in the place of each of `elements`, and the boxes of
/// the elements, which the host moves to where the text draws those images.
fn placed(
	text: StyledText, elements: Vec<(Range<usize>, InlineElement)>,
) -> (StyledText, Vec<AnyElement>) {
	let placeholders = elements.iter().map(|(range, element)| {
		let placeholder = InlineImage::placeholder(element.size, element.alignment);
		(range.clone(), placeholder)
	});
	let text = text.with_placeholders(placeholders);
	let boxes = elements
		.into_iter()
		.map(|(range, InlineElement { element, size, .. })| {
			let before = text
				.text()
				.get(..range.start)
				.expect("a `StyledText` checks its inline images against its text");
			div()
				.absolute()
				.w(size.width)
				.h(size.height)
				.child(element)
				.placed_inline(utf16_len(before))
				.into_any_element()
		})
		.collect();
	(text, boxes)
}

impl IntoElement for TextWithElements {
	type Element = Div;

	fn into_element(self) -> Div {
		div().child(self.text).children(self.boxes)
	}
}
