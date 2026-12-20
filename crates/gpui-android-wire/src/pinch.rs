use crate::batch::ValueId;
use crate::value::wire_struct;

wire_struct! {
	/// A pinch that a node declares. Once two fingers that came down on the node move past touch
	/// slop toward, away from or around each other, or either moves past it for a pinch that pans,
	/// the host takes the touch and moves each of these values with the fingers, so that an element
	/// that is drawn at `scale` times its size, turned by `rotation` and moved by `pan_x` and
	/// `pan_y`, about the point that the node is scaled and turned about, stays under them. When the
	/// last finger lifts, each value stays where it is, or the pan coasts, and the host tells the app
	/// where each came to rest, in the order of these fields.
	///
	/// Each value is a free one, and no two are the same.
	Pinch {
		scale: Option<ValueId>,
		/// The least number the fingers move `scale` to. It is finite, above 0 and no more than
		/// `max_scale`. It and `max_scale` are 1 if there is no `scale`.
		min_scale: f32,
		max_scale: f32,
		/// In degrees clockwise. It goes on past a full turn.
		rotation: Option<ValueId>,
		/// In dp toward the edge that lines end at.
		pan_x: Option<ValueId>,
		/// In dp down.
		pan_y: Option<ValueId>,
		/// The least number the fingers move `pan_x` to, which is no more than `max_pan_x`, or
		/// negative infinity for no bound. It and `max_pan_x` are infinite if there is no pan.
		min_pan_x: f32,
		max_pan_x: f32,
		/// The least number the fingers move `pan_y` to, as `min_pan_x` is for `pan_x`.
		min_pan_y: f32,
		max_pan_y: f32,
		/// The friction that the pan coasts with once the last finger lifts, as a multiple of the
		/// friction of Android's `FlingAnimation`, which is finite and above 0: it goes on from the
		/// speed that finger left it at, slowing exponentially, until it comes to rest or to a
		/// bound. `None` leaves it where the fingers left it. Only a pinch that pans has one.
		coast: Option<f32>,
	}
}

impl Pinch {
	/// The values that the pinch moves.
	pub fn values(self) -> impl Iterator<Item = ValueId> + Clone {
		[self.scale, self.rotation, self.pan_x, self.pan_y]
			.into_iter()
			.flatten()
	}
}
