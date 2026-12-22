use crate::batch::{NodeKind, ValueId};
use crate::records::{Records, RecordsBuf, records};
use crate::timing::Timing;
use crate::value::{wire_enum, wire_struct};
use crate::value_ids::ValueIds;
use crate::value_source::Axis;

wire_enum! {
	/// What a [`Drag`] moves its value with.
	pub enum DragKind {
		/// The finger's movement: the value moves as far as the finger moves from where it took
		/// the touch, and goes on after a fling to the next snap point.
		Movement = 0,
		/// The finger's position along the node: the value is where the finger is, from the
		/// node's left or top edge, or its right or bottom edge if the travel is negative. A tap
		/// sets the value too, and a release settles it on the nearest snap point.
		Position = 1,
		/// The finger's position along the node, as for `Position`, with the value on the snap
		/// point nearest to it, so that it moves in steps. A tap puts it on that snap point too,
		/// and a release leaves it there. The drag has at least one snap point.
		Steps = 2,
	}
}

wire_enum! {
	/// At which bound of a [`Drag`] the value lets the content inside the drag's node scroll.
	pub enum ContentScroll {
		/// At neither: the drag has no content that scrolls.
		Never = 0,
		/// At `min`.
		Start = 1,
		/// At `max`.
		End = 2,
	}
}

impl ContentScroll {
	/// Whether a drag with this bound may be declared on a node of `kind`. The content that
	/// scrolls is inside the drag's node, so a node that is itself a scroll container or a list
	/// has a drag with no bound only.
	#[must_use]
	pub fn allowed_on(self, kind: NodeKind) -> bool {
		self == Self::Never || !(kind.scrolls() || kind == NodeKind::List)
	}
}

wire_enum! {
	/// What the travel of a [`Drag`] is measured in.
	pub enum TravelUnit {
		/// Density-independent pixels.
		Dp = 0,
		/// The size along the drag's axis of the node that declares it, where 1 is all of it.
		OwnSize = 1,
	}
}

/// The numbers that a [`Drag`] settles its value at, in ascending order.
pub type SnapPoints<'text> = Records<'text, f32>;

/// [`SnapPoints`] as an engine keeps them, which is as it sends them.
pub type SnapPointsBuf = RecordsBuf<f32>;

records!(f32);

wire_struct! {
	/// A drag that a node declares. Once a touch that comes down on the node moves past touch slop
	/// along `axis`, the host takes the touch and moves `value` with the finger, as `kind` says,
	/// from `min` to `max`. When the finger lifts, the host settles the value with `settle` on a
	/// snap point, or, if there are none, leaves it where it is or has it `coast`, and tells the
	/// app where it came to rest. Of the snap points at or below the value and at or above it, the
	/// value settles on the nearer if the finger lifts at rest, on the one ahead the way it moves
	/// if the finger flings it at `velocity_threshold` or faster, and otherwise on the one ahead
	/// once the finger has moved it `positional_threshold` past the one behind, and else on the one
	/// behind, as Compose's anchored drags choose. One that starts `after_long_press` takes the touch
	/// once the finger has held still for a long press, and not as it moves.
	Drag<'text> {
		kind: DragKind,
		axis: Axis,
		/// A free value.
		value: ValueId,
		/// The least number the finger moves the value to. It is finite and no more than `max`.
		min: f32,
		max: f32,
		travel_unit: TravelUnit,
		/// How far the finger moves along `axis` to take the value from `min` to `max`, in
		/// `travel_unit`s, which is finite and not 0. Moving right or down raises the value if it
		/// is positive, and moving left or up does if it is negative.
		travel: f32,
		/// From `min` to `max`, each above the one before. With none, the value stays where the
		/// finger left it.
		snap_points: SnapPoints<'text>,
		/// How the value moves to a snap point. A spring starts at the speed the finger left it at.
		settle: Timing,
		/// The bound at which the lists and the scroll containers inside the node that scroll along
		/// `axis` scroll instead of the value moving. A finger that comes down on such content
		/// scrolls it and does not start the drag. As it does, movement toward that bound moves
		/// the value until it is there and scrolls the content with the rest, and movement the
		/// other way scrolls the content first and moves the value with what the content does not
		/// take. The node is not itself a scroll container or a list.
		scrolls_content_at: ContentScroll,
		/// The press-linked values that the drag presses while a finger runs it, as a node presses
		/// those it names in `PressValues`: from when the finger takes the touch, before the nodes
		/// under it are no longer pressed, until the drag lets the value go. A tap that sets the
		/// value does not press them, nor do the scrolls of content that move it.
		presses: ValueIds<'text>,
		/// How fast, in dp a second along `axis`, the finger leaves the value for its release to be
		/// a fling, which is finite and above 0. `None` is Android's minimum fling velocity. A drag
		/// that does not follow movement has `None`, as its finger lifts at rest.
		velocity_threshold: Option<f32>,
		/// How far, in dp along `axis`, the finger moves the value past the snap point behind it,
		/// the way it moves, for a release that is not a fling to settle it on the one ahead, which
		/// is finite and above 0. `None` is half the way between the two, which leaves the value on
		/// the nearer. A drag that does not follow movement has `None`.
		positional_threshold: Option<f32>,
		/// The friction that a released value coasts with, as a multiple of the friction of
		/// Android's `FlingAnimation`, which is finite and above 0: the value goes on from the
		/// speed the finger left it at, slowing exponentially, until it comes to rest or to `min`
		/// or `max`, where it stops. `None` leaves the value where the finger left it. Only a drag
		/// that follows movement and has no snap points has one.
		coast: Option<f32>,
		/// Whether the drag starts once the finger has held still on the node for a long press. Until
		/// then the touch is that of the nodes under the finger and around it, and a finger that moves
		/// past touch slop first starts no such drag. A drag across one has the same.
		after_long_press: bool,
	}
}
