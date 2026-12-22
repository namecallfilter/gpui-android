use super::text_input::byte_at;
use crate::element::index;
use crate::{Pixels, Size};

/// How the host laid a text out, as
/// [`StyledTextExt::on_text_layout`](super::StyledTextExt::on_text_layout) reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct TextMetrics {
	/// The width of the widest line that is shown and the height of all of them. The element of the
	/// text can be larger, as one that fills its parent's width is.
	pub size: Size<Pixels>,
	/// How many lines are shown.
	pub line_count: usize,
	/// Where the shown part of the text ends, in bytes, which is before the ellipsis of a text that
	/// is cut at its end. A text that is cut at its start or in its middle is shown up to its own
	/// end.
	pub visible_end: usize,
	/// Whether a line clamp or an ellipsis hides a part of the text. A part that is only out of
	/// sight, as in a box that is too low for the text, is not hidden.
	pub truncated: bool,
}

/// What a host reports of how it laid a text out: the [`TextMetrics`], with the end in UTF-16 code
/// units, as it counts a text, and what it takes to lay the text out in the same way again.
#[derive(Clone, Debug)]
pub(crate) struct ReportedMetrics {
	pub(crate) size: Size<Pixels>,
	pub(crate) line_count: u32,
	pub(crate) visible_end: u32,
	pub(crate) truncated: bool,
	/// The width of the text's node, in device pixels.
	pub(crate) width: u32,
	/// The width in device pixels of each inline image that has none of its own.
	pub(crate) image_widths: Vec<u32>,
}

impl ReportedMetrics {
	/// The metrics of the layout of `text` that this reports.
	pub(crate) fn of(&self, text: &str) -> TextMetrics {
		TextMetrics {
			size: self.size,
			line_count: index(self.line_count),
			visible_end: byte_at(text, self.visible_end),
			truncated: self.truncated,
		}
	}
}
