//! What a bar takes as an action.

use std::fmt;

use gpui::prelude::*;
use gpui::{AnyElement, Hsla, div};

use crate::IconButton;

/// An action of a bar: an [`IconButton`], which the bar colors, or any element from
/// [`custom`](Self::custom).
///
/// A [`TopAppBar`](crate::TopAppBar)'s navigation icon and actions, and the items of a
/// [`FlexibleBottomAppBar`](crate::FlexibleBottomAppBar) or a
/// [`FloatingToolbar`](crate::FloatingToolbar), take `impl Into<BarAction>`, so they take an
/// `IconButton` as it is.
#[must_use]
pub struct BarAction(Action);

enum Action {
	IconButton(Box<IconButton>),
	Custom(AnyElement),
}

impl fmt::Debug for BarAction {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match &self.0 {
			Action::IconButton(button) => f.debug_tuple("BarAction").field(button).finish(),
			Action::Custom(_) => f.write_str("BarAction(custom)"),
		}
	}
}

impl BarAction {
	/// Any element, which the bar lays out where an icon button would be, in a box that centers it
	/// down the bar. The box's text color is the one the bar gives a standard icon button, which
	/// the element and its children inherit.
	pub fn custom(element: impl IntoElement) -> Self {
		Self(Action::Custom(element.into_any_element()))
	}

	/// The action as the bar draws it, in `color` if it is a standard or outlined icon button or a
	/// custom element.
	pub(crate) fn colored(self, color: Hsla) -> AnyElement {
		match self.0 {
			Action::IconButton(button) => (*button).content_color(color).into_any_element(),
			Action::Custom(element) => div()
				.flex()
				.flex_none()
				.items_center()
				.text_color(color)
				.child(element)
				.into_any_element(),
		}
	}
}

impl From<IconButton> for BarAction {
	fn from(button: IconButton) -> Self {
		Self(Action::IconButton(Box::new(button)))
	}
}
