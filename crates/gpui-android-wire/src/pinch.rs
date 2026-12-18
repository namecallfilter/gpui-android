use crate::batch::ValueId;
use crate::value::wire_struct;

wire_struct! {
	/// A pinch that a node declares. Once two fingers that came down on the node move past touch
	/// slop toward, away from or around each other, or either moves past it for a pinch that pans,
	/// the host takes the touch and moves each of these values with the fingers, so that an element
	/// that is drawn at `scale` times its size, turned by `rotation` and moved by `pan_x` and
	/// `pan_y`, about the point that the node is scaled and turned about, stays under them. When the
	/// last finger lifts, each value stays where it is, and the host tells the app where, in the
	/// order of these fields.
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
