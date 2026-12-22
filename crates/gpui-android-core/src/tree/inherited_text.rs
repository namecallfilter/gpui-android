use gpui_android_wire::{NodeKind, PropId};
use refineable::Refineable;

use crate::android::{Animated, NodeBinding, Timing};
use crate::{Hsla, StyleRefinement, TextStyle};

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
	/// Whether an element gave the color or a binding of it, without which an svg shows nothing.
	colored: bool,
}

impl InheritedText {
	/// What an element whose style is `style`, whose props move as `transitions` say and follow
	/// `bindings`, gives the elements in it in place of this, if it gives them anything else: its
	/// text style refined in, and where it gives the color, a transition or a binding of it, its
	/// own transition and binding of the color.
	pub(super) fn refined(
		&self, style: Option<&StyleRefinement>, transitions: &[(Animated, Timing)],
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
		let has_text_color = style.is_some_and(|s| s.text.color.is_some());
		let has_text_style = style.is_some_and(|s| s.text.is_some());
		let gives_color = has_text_color || color_transition.is_some() || color_binding.is_some();
		if !has_text_style && !gives_color {
			return None;
		}
		let mut text = self.clone();
		if let Some(style) = style {
			text.style.refine(&style.text);
		}
		if (has_text_color || color_binding.is_some())
			&& style.is_none_or(|s| s.text.brush.is_none())
		{
			text.style.brush = None;
		}
		if gives_color {
			text.color_transition = color_transition;
			text.color_binding = color_binding.cloned();
			text.colored |= has_text_color || color_binding.is_some();
		}
		Some(text)
	}

	/// The color an svg in this text is shown in, if an element gave one.
	pub(super) fn svg_color(&self) -> Option<Hsla> {
		self.colored.then_some(self.style.color)
	}

	/// Leaves in `transitions` and `bindings`, those that an element gives its node of `kind` in
	/// this text, the motion of the color that the node takes: a text's, text input's or svg's from
	/// this text, and none for a node that has no text color.
	pub(super) fn move_node(
		&self, kind: NodeKind, transitions: &mut Vec<(Animated, Timing)>,
		bindings: &mut Vec<NodeBinding>,
	) {
		transitions.retain(|&(animated, _)| animated != Animated::TextColor);
		bindings.retain(|binding| binding.prop() != PropId::TextColor);
		if matches!(kind, NodeKind::Text | NodeKind::TextInput | NodeKind::Svg) {
			transitions.extend(
				self.color_transition
					.map(|timing| (Animated::TextColor, timing)),
			);
			bindings.extend(self.color_binding.clone());
		}
	}
}
