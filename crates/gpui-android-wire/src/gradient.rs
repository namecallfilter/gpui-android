use crate::value::{Rgba, wire_enum, wire_struct};

wire_enum! {
	/// Which way the colors of a gradient go.
	pub enum GradientKind {
		/// Along a line.
		Linear = 0,
		/// Out from a point.
		Radial = 1,
	}
}

wire_struct! {
	/// A gradient that fills a node's box, which a host places by the size it lays the box out at.
	/// It goes from where it starts, at 0, to where it ends, at 1. From its start stop to its end
	/// stop, which is not before that, its color is mixed in sRGB, and before and past them it is
	/// the nearer stop's. The fields of the kind of gradient that this is not are 0.
	Gradient {
		kind: GradientKind,
		/// Which way a linear gradient goes, in degrees as in CSS: 0 is up, and it turns clockwise.
		/// The direction is turned as the box is stretched from a square, and the gradient spans
		/// the box along whichever of its sides the direction is then closer to, as in GPUI.
		angle: f32,
		/// Where a radial gradient starts, as a fraction of the box's width from its left edge.
		center_x: f32,
		/// Where a radial gradient starts, as a fraction of the box's height from its top edge.
		center_y: f32,
		/// How far from there a radial gradient ends, as a fraction of the box's shorter side.
		radius: f32,
		start: f32,
		start_color: Rgba,
		end: f32,
		end_color: Rgba,
	}
}
