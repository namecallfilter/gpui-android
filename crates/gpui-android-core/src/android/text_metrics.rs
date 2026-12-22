use std::rc::Rc;

use super::text_input::byte_at;
use crate::element::index;
use crate::listeners::ElementListener;
use crate::{Pixels, SharedString, Size};

/// How the host laid a text out, as
/// [`StyledTextExt::on_text_layout`](super::StyledTextExt::on_text_layout) reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// What a host reports [`TextMetrics`] as: with the end in UTF-16 code units, as it counts a text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReportedMetrics {
	pub(crate) size: Size<Pixels>,
	pub(crate) line_count: u32,
	pub(crate) visible_end: u32,
	pub(crate) truncated: bool,
}

/// The listener of the reports of the layout of `text`, which tells `listener` of them.
pub(crate) fn reports_to(
	text: SharedString, listener: Rc<ElementListener<TextMetrics>>,
) -> ElementListener<ReportedMetrics> {
	ElementListener::new(move |reported: &ReportedMetrics, window, cx| {
		let metrics = TextMetrics {
			size: reported.size,
			line_count: index(reported.line_count),
			visible_end: byte_at(&text, reported.visible_end),
			truncated: reported.truncated,
		};
		listener.call(&metrics, window, cx);
	})
}
