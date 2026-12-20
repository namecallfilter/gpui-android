use crate::value::{wire_enum, wire_struct};

wire_enum! {
	/// How a timing moves a number.
	pub enum TimingKind {
		/// Over a duration, along an easing curve.
		Tween = 0,
		/// As a spring pulls it.
		Spring = 1,
	}
}

wire_struct! {
	/// How a number moves to a new one, instead of taking it at once. The fields of the kind of
	/// timing that this is not are 0.
	Timing {
		kind: TimingKind,
		/// How long a tween takes, in milliseconds.
		duration: f32,
		/// The first control point of a tween's easing, as CSS's `cubic-bezier()` takes it: a
		/// cubic Bézier curve from (0, 0) to (1, 1) of the part of the change made by each part of
		/// the duration. Each x is from 0 to 1.
		x1: f32,
		y1: f32,
		/// The second control point of a tween's easing.
		x2: f32,
		y2: f32,
		/// How stiff a spring is, above 0, for a number that weighs 1.
		stiffness: f32,
		/// A spring's damping as a part of the damping that stops it soonest without overshooting,
		/// above 0. A spring with less than 1 overshoots its target.
		damping_ratio: f32,
		/// How long the number holds where it is, at rest, before it moves, in milliseconds.
		delay: f32,
	}
}
