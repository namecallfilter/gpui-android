use crate::{InteractiveElement, Pixels};

/// What this engine adds to [`InteractiveElement`]: a box larger than the element in which it
/// takes touches, as Compose's `minimumInteractiveComponentSize` gives one to a small control.
pub trait TouchTargetElement: InteractiveElement {
	/// Have the element take touches in a box at least `size` wide and tall, centered on it, where
	/// it is smaller than that.
	///
	/// A touch in the box goes to the element only where it is in the bounds of none of the
	/// element's siblings, whether or not the sibling takes touches, where Compose passes over a
	/// sibling that takes none, nor in those of anything else around the element that is drawn or
	/// takes touches. Where boxes overlap, a touch goes to the element nearest it, and to the one
	/// drawn over the other where both are as near. The touch goes into the element at the nearest
	/// point of its bounds, so what in the element is there takes it. The box reaches past the
	/// element's parent, and the elements around that, without changing the layout, so a small
	/// control in a tight row, such as a toolbar's, takes touches in its whole box. It is cut
	/// where an element around it cuts what is in it, as one with `overflow_hidden` or that
	/// scrolls does, and where an overlay or a list's item ends. Accessibility services are told
	/// the box, cut so, as the element's bounds. An element of no width or no height takes no
	/// touches.
	///
	/// The box only takes touches: the element's ripple, corners and pressed style are its own.
	#[must_use]
	fn touch_target(mut self, size: Pixels) -> Self {
		self.interactivity().extras_mut().touch_target = Some(size);
		self
	}
}

impl<E: InteractiveElement> TouchTargetElement for E {}
