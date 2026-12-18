use crate::records::{Records, RecordsBuf, records};
use crate::value::{Rgba, wire_enum, wire_struct};

wire_enum! {
	/// What fills the letters of a run that has a paint.
	pub enum TextPaintKind {
		/// A gradient along a line.
		Linear = 0,
		/// A gradient out from a point, in a circle.
		Radial = 1,
		/// An image.
		Image = 2,
	}
}

wire_struct! {
	/// A color at a place along a gradient.
	ColorStop {
		/// Where the color is, from 0 at the gradient's start to 1 at its end.
		at: f32,
		color: Rgba,
	}
}

/// The stops of a gradient, in the order they are along it.
pub type ColorStops<'text> = Records<'text, ColorStop>;

/// [`ColorStops`] as an engine keeps them, which is as it sends them.
pub type ColorStopsBuf = RecordsBuf<ColorStop>;

records!(ColorStop);

wire_struct! {
	/// What the letters of a run are filled with in the place of its color, of which only the
	/// opacity is kept, over the box that the run takes on its lines. The fields of the kinds of
	/// paint that this is not are 0 or empty.
	TextPaint<'text> {
		kind: TextPaintKind,
		/// Which way a linear gradient goes, as a node's [`Gradient`](crate::Gradient) does.
		angle: f32,
		/// Where a radial gradient starts, as a fraction of the box's width from its left edge.
		center_x: f32,
		/// Where a radial gradient starts, as a fraction of the box's height from its top edge.
		center_y: f32,
		/// How far from there a radial gradient ends, as a fraction of the box's shorter side.
		radius: f32,
		/// Whether a gradient repeats its stops, from its first to its last, before and past them,
		/// rather than having the nearer stop's color there.
		repeat: bool,
		/// At least two for a gradient.
		stops: ColorStops<'text>,
		/// The URI that a host loads an image from, as an image node's `ImageSource`, which covers
		/// the box with the image, keeping its ratio. An empty one is no image.
		source: &'text str,
	}
}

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
