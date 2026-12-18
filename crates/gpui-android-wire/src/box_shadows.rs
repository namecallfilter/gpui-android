use crate::records::{Records, RecordsBuf, records};
use crate::value::{Rgba, wire_struct};

wire_struct! {
	/// A shadow that a node's box casts, as GPUI's `BoxShadow` is: the box moved by the offset and
	/// grown by the spread on each side, with the node's corners, blurred, in the color.
	BoxShadow {
		color: Rgba,
		/// How far right of the box the shadow is, in dp.
		offset_x: f32,
		/// How far below the box the shadow is, in dp.
		offset_y: f32,
		/// The standard deviation of the Gaussian blur, in dp. A shadow reaches about three times
		/// as far as this past its box.
		blur: f32,
		/// How far the shadow's box is past the node's box on each side, in dp, which is a negative
		/// length for a shadow's box that is inside the node's.
		spread: f32,
	}
}

/// The shadows of a node's box, the one drawn first first.
pub type BoxShadows<'text> = Records<'text, BoxShadow>;

/// The shadows of a node's box as an engine keeps them, which is as it sends them.
pub type BoxShadowsBuf = RecordsBuf<BoxShadow>;

records!(BoxShadow);
