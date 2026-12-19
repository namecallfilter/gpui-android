use crate::node_props::GroupFeedback;
use crate::{InteractiveElement, SharedString, StyleRefinement};

/// What this engine adds to [`InteractiveElement`]: the focus of an element's group, shown by an
/// element in it.
pub trait GroupFocusElement: InteractiveElement {
	/// Set the given styles to be applied while the focus of this element's group is visible.
	///
	/// The group is the nearest element around this one that
	/// [`group`](InteractiveElement::group) names `group_name`. Its focus is visible as
	/// [`focus_visible`](InteractiveElement::focus_visible) says, and Android shows it on this
	/// element if the group is the nearest element around it that Android focuses, inside the
	/// overlay it is in if it is in one. Where it is not, the element is sent without these
	/// styles, and a warning names the group if another element that Android focuses is around
	/// it. An element that Android focuses itself shows its own focus and not its group's.
	///
	/// The element's view, and each view between it and the group's, takes the state of the
	/// view around it, as Android's `duplicateParentState` makes it: whether it is pressed,
	/// focused, hovered, selected, activated and enabled. Android does not draw its own focus
	/// highlight over the group while an element in it shows its focus. While the element is
	/// pressed, its active style is shown over these styles.
	///
	/// Of the given styles, those that [`active`](crate::StatefulInteractiveElement::active)
	/// shows are shown.
	#[must_use]
	fn group_focus(
		mut self, group_name: impl Into<SharedString>,
		f: impl FnOnce(StyleRefinement) -> StyleRefinement,
	) -> Self {
		self.interactivity().extras_mut().focus.group = Some(GroupFeedback {
			group: group_name.into(),
			shown: Box::new(f(StyleRefinement::default())),
		});
		self
	}
}

impl<E: InteractiveElement> GroupFocusElement for E {}
