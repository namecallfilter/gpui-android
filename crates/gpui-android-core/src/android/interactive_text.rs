use std::ops::Range;

use super::{InlineElement, TextWithElements};
use crate::element::seal::Sealed;
use crate::elements::PressedRanges;
use crate::{App, InteractiveText, Window};

/// What this engine adds to [`InteractiveText`]: long presses on its ranges, and elements in the
/// place of parts of its text.
pub trait InteractiveTextExt: Sealed {
	/// Calls `listener` with the index in `ranges` of the range of bytes of the text that a long
	/// press presses, once for each range that holds where the finger came down: a finger that
	/// stays down on it for the time that the user has set in Android. A later call replaces the
	/// ranges and the listener of an earlier one.
	///
	/// The listener runs while the finger is still down, as Android gives its haptic feedback for
	/// a long press, and the press makes no click of the text's ranges when the finger lifts. A
	/// finger that moves first makes none. A long press on a range selects no word of a
	/// [selectable](super::StyledTextExt::selectable) text. A finger that comes down on a range
	/// that only a long press presses is not left to the elements around the text, so a tap there
	/// clicks nothing.
	///
	/// # Panics
	///
	/// Panics if a range starts after it ends, ends past the text, or starts or ends between the
	/// bytes of a character.
	#[must_use]
	fn on_long_press(
		self, ranges: Vec<Range<usize>>, listener: impl Fn(usize, &mut Window, &mut App) + 'static,
	) -> Self;

	/// Shows each of `elements` in the place of the range of bytes of the text that it comes
	/// with, as [`StyledTextExt::with_inline_elements`](super::StyledTextExt::with_inline_elements)
	/// does. A range of the text that a tap or a long press presses may hold elements: a touch on
	/// an element that is not a click target itself presses the ranges that hold it.
	///
	/// # Panics
	///
	/// Panics if a range is empty, overlaps another or one of the text's inline images, ends
	/// past the text, or starts or ends between the bytes of a character.
	#[must_use]
	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements;
}

impl InteractiveTextExt for InteractiveText {
	fn on_long_press(
		mut self, ranges: Vec<Range<usize>>,
		listener: impl Fn(usize, &mut Window, &mut App) + 'static,
	) -> Self {
		self.presses.long_presses = Some(PressedRanges::new(
			&self.text,
			ranges,
			listener,
			"long-pressable",
		));
		self
	}

	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements {
		TextWithElements::interactive(self, elements.into_iter().collect())
	}
}
