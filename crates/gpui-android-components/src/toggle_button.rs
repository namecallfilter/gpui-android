// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ToggleButton.kt`.
//
// Copyright 2024 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's toggle buttons.

use gpui::prelude::*;
use gpui::{App, ElementId, Interactivity, SharedString, StyleRefinement, Window};

use crate::button::{Button, ToggleVariant};
use crate::{ButtonSize, IconSlot};

/// [Material Design toggle button](https://m3.material.io/components/buttons/overview).
///
/// A toggle button is a button that is checked or not, as the app renders it, and that switches
/// between its kind's colors for each. Its corners are full while it is not checked, and square
/// while it is, and further while it is pressed, with the theme's `fast_spatial`: at its small
/// size, to the theme's medium shape checked and its small shape pressed. It is one of the five
/// [`ButtonSize`]s, as a button is, which sets these shapes too.
///
/// Choose the best toggle button for an option based on the amount of emphasis it needs:
/// - See [`ToggleButton::filled`] for a high-emphasis toggle button.
/// - See [`ToggleButton::elevated`] for a high-emphasis one with a shadow.
/// - See [`ToggleButton::tonal`] for a middle ground between filled and outlined.
/// - See [`ToggleButton::outlined`] for a medium-emphasis one with a border.
///
/// A toggle button takes up a box as a [`Button`] does, and the style that the app gives it is the
/// box's, as [the crate's docs](crate) say. An accessibility service is told the toggle button is
/// a checkbox, whether it is checked, and its label. In a [`ConnectedButtonGroup`] it is told what
/// the group's [`ToggleRole`] says instead.
///
/// [`ConnectedButtonGroup`]: crate::ConnectedButtonGroup
#[derive(Debug, IntoElement)]
#[must_use]
pub struct ToggleButton {
	button: Button,
}

impl ToggleButton {
	/// A filled toggle button, which shows `label` and is `checked` or not.
	///
	/// A filled toggle button switches between a tonal color while it is not checked and the
	/// primary color while it is.
	pub fn filled(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
		Self::new(id, ToggleVariant::Filled, label, checked)
	}

	/// An elevated toggle button, which shows `label` and is `checked` or not.
	///
	/// Elevated toggle buttons are high-emphasis toggle buttons. To prevent shadow creep, only use
	/// them when absolutely necessary, such as when the toggle button requires visual separation
	/// from a patterned container.
	pub fn elevated(
		id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool,
	) -> Self {
		Self::new(id, ToggleVariant::Elevated, label, checked)
	}

	/// A filled tonal toggle button, which shows `label` and is `checked` or not.
	///
	/// Filled tonal toggle buttons are medium-emphasis buttons that are an alternative middle
	/// ground between filled toggle buttons and outlined ones. They can be used in contexts where a
	/// lower-priority button requires slightly more emphasis than an outline would give. Tonal
	/// toggle buttons use the secondary color mapping.
	pub fn tonal(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
		Self::new(id, ToggleVariant::Tonal, label, checked)
	}

	/// An outlined toggle button, which shows `label` and is `checked` or not. Its outline shows
	/// while it is not checked, fading in and out with the theme's `default_effects` and widening
	/// and narrowing with its `fast_spatial`.
	///
	/// Outlined toggle buttons are medium-emphasis buttons. They contain actions that are important,
	/// but are not the primary action in an app. Outlined buttons pair well with filled toggle
	/// buttons to indicate an alternative, secondary action.
	pub fn outlined(
		id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool,
	) -> Self {
		Self::new(id, ToggleVariant::Outlined, label, checked)
	}

	fn new(
		id: impl Into<ElementId>, variant: ToggleVariant, label: impl Into<SharedString>,
		checked: bool,
	) -> Self {
		Self {
			button: Button::toggle(id, variant, label, checked),
		}
	}

	/// Shows `icon` before the label, at the button's icon size and in the color of its content.
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.button = self.button.icon(icon);
		self
	}

	/// Makes this toggle button `size`, which sets its height, padding, icon size, type style and
	/// corners while it is checked and while it is pressed.
	pub fn button_size(mut self, size: ButtonSize) -> Self {
		self.button = self.button.button_size(size);
		self
	}

	/// Whether this toggle button does nothing for now. A disabled toggle button does not respond
	/// to user input, and it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.button = self.button.disabled(disabled);
		self
	}

	/// Called when the toggle button is clicked, with whether it is to be checked: the opposite of
	/// whether it is. The toggle button stays as the app renders it.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		let checked = self.button.is_checked();
		self.button = self
			.button
			.on_click(move |_, window, cx| handler(&!checked, window, cx));
		self
	}

	/// The button that this toggle button draws as, told it is a `role`, for a connected button
	/// group to lay out.
	pub(crate) fn into_button(self, role: ToggleRole) -> Button {
		self.button.toggle_role(role)
	}
}

impl Styled for ToggleButton {
	fn style(&mut self) -> &mut StyleRefinement {
		self.button.style()
	}
}

impl InteractiveElement for ToggleButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		self.button.interactivity()
	}
}

impl StatefulInteractiveElement for ToggleButton {}

impl RenderOnce for ToggleButton {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		self.button
	}
}

/// What an accessibility service is told the toggle buttons in a
/// [`ConnectedButtonGroup`](crate::ConnectedButtonGroup) are, and so how many of them the app
/// checks at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToggleRole {
	/// Checkboxes, any of which can be checked, each told whether it is checked. Fits a group of
	/// options to choose any of, such as filters.
	#[default]
	Checkbox,
	/// Radio buttons, of which the app checks one, each told whether it is the one selected. Fits
	/// a group of options to choose one of, such as a light, dark or system theme.
	RadioButton,
	/// Tabs, of which the app checks one, each told whether it is the one selected. Fits a group
	/// that switches between pages of content, such as categories of the same list.
	Tab,
}
