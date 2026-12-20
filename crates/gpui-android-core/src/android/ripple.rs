use crate::node_props::{GroupFeedback, Ripple};
use crate::{Hsla, InteractiveElement, SharedString};

/// What this engine adds to [`InteractiveElement`]: Android's ripple.
pub trait RippleElement: InteractiveElement {
	/// Have Android draw its ripple in the given color over the element while it is pressed,
	/// within the element's corners. A later ripple replaces this one.
	///
	/// The element is pressed as [`active`](crate::StatefulInteractiveElement::active) says, and
	/// like an element with an active style, one with a ripple is pressed without click listeners.
	/// A touch does not press an element that scrolls.
	#[must_use]
	fn ripple(mut self, color: impl Into<Hsla>) -> Self {
		self.interactivity().extras_mut().press.ripple = Some(Ripple {
			color: color.into(),
			unbounded: false,
		});
		self
	}

	/// Have Android draw its ripple in the given color while the element is pressed, as
	/// [`ripple`](Self::ripple) does, but not cut to the element's box: a circle out from where
	/// the touch came down, as wide as the box's diagonal, as the borderless ripple of Android's
	/// icon buttons is. It is drawn over what is around the element, and cut off only where an
	/// ancestor cuts off what is in it.
	#[must_use]
	fn ripple_unbounded(mut self, color: impl Into<Hsla>) -> Self {
		self.interactivity().extras_mut().press.ripple = Some(Ripple {
			color: color.into(),
			unbounded: true,
		});
		self
	}

	/// Have Android draw its ripple in the given color over the element while the element's group
	/// is pressed, within the element's corners, from where the finger went down on the group.
	///
	/// The group is pressed, and the ripple left out, as
	/// [`group_active`](crate::StatefulInteractiveElement::group_active) says of its styles.
	#[must_use]
	fn group_ripple(mut self, group_name: impl Into<SharedString>, color: impl Into<Hsla>) -> Self {
		self.interactivity().extras_mut().press.group_ripple = Some(GroupFeedback {
			group: group_name.into(),
			shown: color.into(),
		});
		self
	}
}

impl<E: InteractiveElement> RippleElement for E {}
