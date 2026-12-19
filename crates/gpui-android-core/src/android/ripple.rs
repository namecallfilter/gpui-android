use crate::node_props::GroupFeedback;
use crate::{Hsla, InteractiveElement, SharedString};

/// What this engine adds to [`InteractiveElement`]: Android's ripple.
pub trait RippleElement: InteractiveElement {
	/// Have Android draw its ripple in the given color over the element while it is pressed,
	/// within the element's corners.
	///
	/// The element is pressed as [`active`](crate::StatefulInteractiveElement::active) says, and
	/// like an element with an active style, one with a ripple is pressed without click listeners.
	/// A touch does not press an element that scrolls.
	#[must_use]
	fn ripple(mut self, color: impl Into<Hsla>) -> Self {
		self.interactivity().extras_mut().press.ripple = Some(color.into());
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
