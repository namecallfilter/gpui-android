use crate::listeners::ElementListener;
use crate::{App, InteractiveElement, Window};

/// What this engine adds to [`InteractiveElement`]: whether input focus is inside an element,
/// whichever element inside it has focus.
pub trait FocusWithinElement: InteractiveElement {
	/// Bind the given callback to input focus that moves into this element or out of it: it is
	/// called with `true` when the host gives focus to the view of this element or of one inside
	/// it while none of them had it, and with `false` when focus then leaves them all, or the host
	/// that gave it detaches.
	///
	/// The element that has focus need not track a [`FocusHandle`](crate::FocusHandle), as a
	/// button that a key moved focus to tracks none, so this tells an element what
	/// [`FocusHandle::contains_focused`](crate::FocusHandle::contains_focused) tells only of
	/// elements that track handles. Focus is where the host last said it is, so a move that the
	/// app makes is told of once the host has made it. An element in an overlay is inside the
	/// element that the overlay is in. The listeners of the elements that focus left run before
	/// those of the elements it entered, and each element's from the first added to the last.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_focus_within(
		mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.focus_within
			.push(ElementListener::new(listener));
		self
	}
}

impl<E: InteractiveElement> FocusWithinElement for E {}
