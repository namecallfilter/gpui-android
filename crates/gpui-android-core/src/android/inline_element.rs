use std::ops::Range;

use super::text_input::utf16_len;
use crate::{AnyElement, Div, IntoElement, ParentElement, Pixels, Size, Styled, StyledText, div};

/// An element that a text shows in the place of a part of it, as Compose's `InlineTextContent`
/// does: a button, a chip or a badge in a paragraph.
#[derive(Debug)]
pub struct InlineElement {
	element: AnyElement,
	size: Size<Pixels>,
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
		}
	}
}

/// A text with elements in the place of parts of it, which
/// [`StyledTextExt::with_inline_elements`](super::StyledTextExt::with_inline_elements) makes.
#[derive(Debug)]
pub struct TextWithElements {
	text: StyledText,
	elements: Vec<(Range<usize>, InlineElement)>,
}

impl TextWithElements {
	/// `text` with each of `elements` in the place of the range it comes with.
	///
	/// # Panics
	///
	/// Panics if a range is empty, overlaps another or one of the text's inline images, ends
	/// past the text, or starts or ends between the bytes of a character.
	pub(crate) fn new(text: StyledText, elements: Vec<(Range<usize>, InlineElement)>) -> Self {
		let sizes = elements
			.iter()
			.map(|(range, element)| (range.clone(), element.size));
		Self {
			text: text.with_placeholders(sizes),
			elements,
		}
	}
}

impl IntoElement for TextWithElements {
	type Element = Div;

	fn into_element(self) -> Div {
		let Self { text, elements } = self;
		let boxes: Vec<AnyElement> = elements
			.into_iter()
			.map(|(range, InlineElement { element, size })| {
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
			})
			.collect();
		div().child(text).children(boxes)
	}
}
