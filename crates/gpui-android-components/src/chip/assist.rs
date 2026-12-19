// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/AssistChipTokens.kt`.
//
// Copyright 2021 The Android Open Source Project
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

//! Material's assist chips.

use gpui::prelude::*;
use gpui::{
	App, ClickEvent, ElementId, Interactivity, ReadGlobal, SharedString, StyleRefinement, Window,
};

use super::parts::{Content, Kind, Look, Parts, Slot, Spacing};
use crate::icon_slot::Icon;
use crate::{IconSlot, Theme};

/// [Material Design assist chip](https://m3.material.io/components/chips/overview).
///
/// Chips help people enter information, make selections, filter content, or trigger actions. Chips
/// can show multiple interactive elements together in the same area, such as a list of selectable
/// movie times, or a series of email contacts.
///
/// Assist chips represent smart or automated actions that can span multiple apps, such as opening a
/// calendar event from the home screen. Assist chips function as though the user asked an assistant
/// to complete the action. They should appear dynamically and contextually in a UI.
/// - See [`AssistChip::new`] for a flat assist chip.
/// - See [`AssistChip::elevated`] for an assist chip with a shadow.
///
/// An assist chip takes up a box at least 48 dp wide and tall. Its container, at least 32 dp
/// tall, is centered in the box and fills its width, and takes touches in the 48 dp of the box's
/// height around it. The style the app gives the chip is the box's, as [the crate's docs](crate)
/// say.
///
/// An accessibility service is told the chip is a button, and reads its label.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct AssistChip {
	parts: Parts,
	elevated: bool,
}

impl AssistChip {
	/// A flat assist chip, which shows `label`.
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self {
			parts: Parts::new(id, label),
			elevated: false,
		}
	}

	/// An elevated assist chip, which shows `label`.
	pub fn elevated(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self {
			parts: Parts::new(id, label),
			elevated: true,
		}
	}

	/// Shows `icon` at the start of the chip, preceding the label, at the chip's icon size and in
	/// its icon color.
	pub fn leading_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.parts.leading = Some(Slot::Icon(Icon::new(icon)));
		self
	}

	/// Shows `icon` at the end of the chip, at the chip's icon size and in its icon color.
	pub fn trailing_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.parts.trailing = Some(Icon::new(icon));
		self
	}

	/// Called when this chip is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.parts.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this chip does nothing for now. A disabled chip does not respond to user input, and
	/// it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.parts.disabled = disabled;
		self
	}
}

impl Styled for AssistChip {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.parts.style
	}
}

impl InteractiveElement for AssistChip {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.parts.interactivity
	}
}

impl StatefulInteractiveElement for AssistChip {}

impl RenderOnce for AssistChip {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let look = Look {
			content: Content {
				label: scheme.on_surface,
				leading: scheme.primary,
				trailing: scheme.primary,
			},
			elevated: self.elevated,
			kind: Kind::Button,
			spacing: Spacing::STANDARD,
		};
		self.parts.render(&look, &scheme, window, cx)
	}
}
