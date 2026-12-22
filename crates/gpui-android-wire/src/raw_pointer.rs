use crate::reader::Reader;
use crate::value::{Value, wire_enum, wire_struct};

wire_enum! {
	/// Whether the host reports every pointer over a node's view to the node as it is, with a
	/// `RawPointer` event for each of its actions.
	pub enum RawPointer {
		Off = 0,
		/// The host reports the pointers and leaves the touch to the views as they take it.
		Observe = 1,
		/// The host reports the pointers, and a finger that comes down on the node's view keeps the
		/// scroll containers, lists, drags and pinches around it from taking its touch.
		Claim = 2,
		/// The host reports the pointers, and once the first finger of a touch that comes down on the
		/// node's view has held still for a long press, the host takes the touch from every view, and
		/// reports `LongPress` and what the pointers do from then on.
		ClaimAfterLongPress = 3,
	}
}

wire_enum! {
	/// Whose long presses the host reports on a node.
	pub enum LongPress {
		/// Nobody's: it reports none.
		Off = 0,
		/// The node's own.
		Own = 1,
		/// Those of an element around the node, which gets them from it, as a card does from a button
		/// in it that takes none itself.
		Around = 2,
	}
}

wire_enum! {
	/// What a pointer did. The host sends it with the raw pointer's event as its code.
	#[non_exhaustive]
	pub enum PointerAction {
		/// The pointer went down: the first of a touch, or another while others are down.
		Down = 0,
		/// The pointers that are down moved.
		Move = 1,
		/// The pointer came up while others may still be down.
		Up = 2,
		/// The touch is no longer the node's: something else on the host took it. No `Up`
		/// follows.
		Cancel = 3,
		/// The pointer, a mouse or a stylus, moved while it was not down.
		Hover = 4,
		/// A mouse's wheel turned, or a touchpad scrolled, over the pointer.
		Scroll = 5,
		/// The first finger of a touch held still for a long press on an element that claims the
		/// touch after one, which has the touch from here on.
		LongPress = 6,
	}
}

impl PointerAction {
	/// The action whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}

wire_enum! {
	/// What a pointer is, with the code of Android's `MotionEvent.TOOL_TYPE_` for it.
	pub enum PointerTool {
		/// One that Android does not know, or a kind that it added after these.
		Unknown = 0,
		Finger = 1,
		Stylus = 2,
		Mouse = 3,
		/// The end of a stylus that erases.
		Eraser = 4,
	}
}

impl PointerTool {
	/// The tool whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}

wire_struct! {
	/// How far past each edge of a node's view, in dp, the view takes touches, whatever its size.
	HitSlop {
		top: f32,
		right: f32,
		bottom: f32,
		left: f32,
	}
}

impl HitSlop {
	/// No slop: the view takes touches in its own bounds.
	pub const NONE: Self = Self {
		top: 0.,
		right: 0.,
		bottom: 0.,
		left: 0.,
	};
}
