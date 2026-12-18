use gpui_android_wire::{NodeKind, PropId};
use refineable::Refineable;

use crate::android::{Animated, NodeBinding, Timing};
use crate::{StyleRefinement, TextStyle};

/// The text style that an element takes from the elements around it, and what moves the color
/// it gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct InheritedText {
	pub(super) style: TextStyle,
	/// The transition of the color, given on the element that gives the color, a transition or a
	/// binding of it, which moves it in the texts and text inputs that take it from there.
	color_transition: Option<Timing>,
	/// The binding of the color, given on that element, which those texts and inputs follow.
	color_binding: Option<NodeBinding>,
}

impl InheritedText {
	/// What an element whose style is `style`, whose props move as `transitions` say and follow
	/// `bindings`, gives the elements in it in place of this, if it gives them anything else: its
	/// text style refined in, and where it gives the color, a transition or a binding of it, its
	/// own transition and binding of the color.
	pub(super) fn refined(
		&self, style: &StyleRefinement, transitions: &[(Animated, Timing)],
		bindings: &[NodeBinding],
	) -> Option<Self> {
		let color_transition = transitions
			.iter()
			.rev()
			.find(|&&(animated, _)| animated == Animated::TextColor)
			.map(|&(_, timing)| timing);
		let color_binding = bindings
			.iter()
			.find(|binding| binding.prop() == PropId::TextColor);
		let gives_color =
			style.text.color.is_some() || color_transition.is_some() || color_binding.is_some();
		if !style.text.is_some() && !gives_color {
			return None;
		}
		let mut text = self.clone();
		text.style.refine(&style.text);
		if gives_color {
			text.color_transition = color_transition;
			text.color_binding = color_binding.cloned();
		}
		Some(text)
	}

	/// Leaves in `transitions` and `bindings`, those that an element gives its node of `kind` in
	/// this text, the motion of the color that the node takes: a text's or text input's from this
	/// text, an svg's own, and none for a node that has no text color.
	pub(super) fn move_node(
		&self, kind: NodeKind, transitions: &mut Vec<(Animated, Timing)>,
		bindings: &mut Vec<NodeBinding>,
	) {
		if kind == NodeKind::Svg {
			return;
		}
		transitions.retain(|&(animated, _)| animated != Animated::TextColor);
		bindings.retain(|binding| binding.prop() != PropId::TextColor);
		if matches!(kind, NodeKind::Text | NodeKind::TextInput) {
			transitions.extend(
				self.color_transition
					.map(|timing| (Animated::TextColor, timing)),
			);
			bindings.extend(self.color_binding.clone());
		}
	}
}
