use crate::records::{Records, RecordsBuf, records};
use crate::value::{Rgba, wire_struct};

wire_struct! {
	/// A shadow that the letters of a run cast.
	TextShadow {
		color: Rgba,
		/// How far right of the letters the shadow is, in dp.
		offset_x: f32,
		/// How far below the letters the shadow is, in dp.
		offset_y: f32,
		/// The standard deviation of the Gaussian blur, in dp.
		blur: f32,
	}
}

/// The shadows of a run, the first over the others.
pub type TextShadows<'text> = Records<'text, TextShadow>;

/// [`TextShadows`] as an engine keeps them, which is as it sends them.
pub type TextShadowsBuf = RecordsBuf<TextShadow>;

records!(TextShadow);
