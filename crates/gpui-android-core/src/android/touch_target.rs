use crate::{InteractiveElement, Pixels};

/// What this engine adds to [`InteractiveElement`]: a box larger than the element in which it
/// takes touches, as Compose's `minimumInteractiveComponentSize` gives one to a small control.
pub trait TouchTargetElement: InteractiveElement {
	/// Have the element take touches in a box at least `size` wide and tall, centered on it, where
	/// it is smaller than that.
	///
	/// A touch in the box goes to the element only where it is in the bounds of none of the
	/// element's siblings, whether or not the sibling takes touches, where Compose passes over a
	/// sibling that takes none. Where the boxes of siblings overlap, a touch goes to the element
	/// nearest it. The touch goes into the element at the nearest point of its bounds, so what in
	/// the element is there takes it. The box is cut where the element's parent ends, as any touch
	/// is, so an element whose box is larger than it sits in a parent that leaves the box room, as
	/// Compose's control takes up its box in the layout. Accessibility services are told the box,
	/// cut so, as the element's bounds. An element of no width or no height takes no touches.
	///
	/// The box only takes touches: the element's ripple, corners and pressed style are its own.
	#[must_use]
	fn touch_target(mut self, size: Pixels) -> Self {
		self.interactivity().touch_target = Some(size);
		self
	}
}

impl<E: InteractiveElement> TouchTargetElement for E {}
