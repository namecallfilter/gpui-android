// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ButtonGroup.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ConnectedButtonGroupSmallTokens.kt`.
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

//! Material's connected button groups.

use gpui::android::{Accessibility, AccessibleElement};
use gpui::prelude::*;
use gpui::{App, Interactivity, StyleRefinement, Window, div, px};

use crate::button::Drawn;
use crate::{ToggleButton, ToggleRole};

const BETWEEN_SPACE: f32 = 2.;
const INNER_CORNER: f32 = 8.;
const INNER_PRESSED_CORNER: f32 = 4.;

/// [Material Design connected button group](https://m3.material.io/components/button-groups/overview).
///
/// A connected button group puts toggle buttons in a row, 2 dp apart, to choose from: one of them,
/// or any of them, as the app checks them. The row's ends are full, and the corners where two
/// buttons meet are 8 dp, and 4 dp on a button while it is pressed. A checked button's corners are
/// all full but where it meets another while it is pressed. A lone button is full all round,
/// pressed or not. The corners move with the theme's `fast_spatial`, as a toggle button's do.
///
/// The buttons can be of any [`ButtonSize`](crate::ButtonSize), and the group's space and the
/// corners where its buttons meet are the same at each.
///
/// The group lays its buttons out itself, so it takes them with [`button`](Self::button) and
/// [`buttons`](Self::buttons) rather than as children. The style that the app gives the group is
/// its row's, and the style that it gives a button is the button's box's, as [the crate's
/// docs](crate) say: a share of the row that it gives each button's box makes the buttons as wide
/// as each other.
///
/// An accessibility service is told the buttons are checkboxes, as a toggle button is. A group of
/// which the app checks one is told so with [`role`](Self::role): [`ToggleRole::RadioButton`] for
/// options such as a theme, and [`ToggleRole::Tab`] for pages of content.
#[derive(Debug, Default, IntoElement)]
#[must_use]
pub struct ConnectedButtonGroup {
	buttons: Vec<ToggleButton>,
	role: ToggleRole,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl ConnectedButtonGroup {
	/// A group with no buttons yet.
	pub fn new() -> Self {
		Self::default()
	}

	/// Puts `button` at the end of the group.
	pub fn button(mut self, button: ToggleButton) -> Self {
		self.buttons.push(button);
		self
	}

	/// Puts `buttons` at the end of the group, in order.
	pub fn buttons(mut self, buttons: impl IntoIterator<Item = ToggleButton>) -> Self {
		self.buttons.extend(buttons);
		self
	}

	/// Tells an accessibility service that the group's buttons are each a `role`: checkboxes, as
	/// they are unless the app says otherwise, or radio buttons or tabs, of which the app checks
	/// one. A group of radio buttons or tabs is told it is a group to choose one from.
	pub fn role(mut self, role: ToggleRole) -> Self {
		self.role = role;
		self
	}
}

impl Styled for ConnectedButtonGroup {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ConnectedButtonGroup {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ConnectedButtonGroup {}

impl RenderOnce for ConnectedButtonGroup {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let role = self.role;
		let mut row = div()
			.flex()
			.items_start()
			.gap_x(px(BETWEEN_SPACE))
			.when(role != ToggleRole::Checkbox, |row| {
				row.accessibility(Accessibility::selectable_group)
			});
		row.style().refine(&self.style);
		row.interactivity().merge(self.interactivity);
		let last = self.buttons.len().saturating_sub(1);
		let buttons = self.buttons.into_iter().enumerate().map(|(index, button)| {
			let button = button.into_button(role);
			let checked = button.is_checked();
			let drawn = button.drawn(window, cx);
			let (at_start, at_end) = (index == 0, index == last);
			let full = drawn.full_corner;
			let corner = |outer: bool| {
				if outer || checked {
					full
				} else {
					px(INNER_CORNER)
				}
			};
			let container = drawn
				.container
				.rounded_tl(corner(at_start))
				.rounded_bl(corner(at_start))
				.rounded_tr(corner(at_end))
				.rounded_br(corner(at_end))
				.when(!drawn.disabled, |container| {
					container.active(|mut style| {
						let pressed = px(INNER_PRESSED_CORNER);
						if !at_start {
							style = style.rounded_tl(pressed).rounded_bl(pressed);
						}
						if !at_end {
							style = style.rounded_tr(pressed).rounded_br(pressed);
						}
						style
					})
				});
			Drawn { container, ..drawn }.boxed(window)
		});
		row.children(buttons)
	}
}
