use std::fmt::{self, Debug, Formatter};

use crate::display_list::{FillRule, Segment, Segments, write_segments};
use crate::reader::Reader;
use crate::value::{Value, wire_struct};

wire_struct! {
	/// The shape inside `segments`, by `rule`, in a box `width` by `height`, which are above 0. A
	/// host stretches it with that box to the box of the node that has it.
	Outline<'text> {
		width: f32,
		height: f32,
		rule: FillRule,
		segments: Segments<'text>,
	}
}

/// An [`Outline`] as an engine keeps it, which is as it sends it.
#[derive(Clone, PartialEq)]
pub struct OutlineBuf {
	width: f32,
	height: f32,
	rule: FillRule,
	/// The segments as they are on the wire.
	encoded: Vec<u8>,
}

impl OutlineBuf {
	#[must_use]
	pub fn new(width: f32, height: f32, rule: FillRule, segments: &[Segment]) -> Self {
		let mut encoded = Vec::new();
		write_segments(segments, &mut encoded);
		Self {
			width,
			height,
			rule,
			encoded,
		}
	}

	/// The outline as a prop takes it.
	#[expect(
		clippy::missing_panics_doc,
		reason = "`new` writes the segments, so reading them cannot fail"
	)]
	#[must_use]
	pub fn as_outline(&self) -> Outline<'_> {
		Outline {
			width: self.width,
			height: self.height,
			rule: self.rule,
			segments: Segments::read(&mut Reader::new(&self.encoded))
				.expect("`new` wrote the segments"),
		}
	}
}

impl Debug for OutlineBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.as_outline(), f)
	}
}
