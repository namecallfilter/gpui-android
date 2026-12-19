use crate::InteractiveElement;

/// What this engine adds to [`InteractiveElement`]: a handle that an item of a reorderable list is
/// dragged by, as Material's drag handle icon marks one.
pub trait DragHandleElement: InteractiveElement {
	/// Make the element a handle that the item it is in is dragged by, in a list that the user can
	/// [reorder](crate::android::ListElement::on_reorder). A finger that goes down on the element
	/// lifts the item at once, with no long press, and the item follows the finger. The touch
	/// clicks neither the element nor any element around it, and does not scroll the list. A long
	/// press anywhere in the item still lifts it too.
	///
	/// In an item that the user cannot move, the element takes touches as it would without this.
	#[must_use]
	fn drag_handle(mut self) -> Self {
		self.interactivity().extras_mut().drag_handle = true;
		self
	}
}

impl<E: InteractiveElement> DragHandleElement for E {}
