// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ChipsTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilterChipTokens.kt`.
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

//! Material's filter chips.

use gpui::prelude::*;
use gpui::{
	App, ClickEvent, ElementId, Interactivity, ReadGlobal, SharedString, StyleRefinement, Window,
};

use super::parts::{Content, HORIZONTAL_PADDING, Kind, Look, Parts, Slot};
use crate::icon_slot::Icon;
use crate::{IconSlot, Theme};

/// [Material Design filter chip](https://m3.material.io/components/chips/overview).
///
/// Chips help people enter information, make selections, filter content, or trigger actions. Chips
/// can show multiple interactive elements together in the same area, such as a list of selectable
/// movie times, or a series of email contacts.
///
/// Filter chips use tags or descriptive words to filter content. They can be a good alternative to
/// toggle buttons or checkboxes. A filter chip's corners round fully while it is selected, and
/// square while it is pressed.
/// - See [`FilterChip::new`] for a flat filter chip.
/// - See [`FilterChip::elevated`] for a filter chip with a shadow.
///
/// Tapping on a filter chip toggles its selection state, which the app does in `on_click`. A
/// selection state leading icon can be provided (e.g. a checkmark) to be appended at the starting
/// edge of the chip's label.
///
/// A filter chip takes up a box at least 48 dp wide and tall. Its container, at least 32 dp
/// tall, is centered in the box and fills its width, and takes touches in the 48 dp of the box's
/// height around it. The style the app gives the chip is the box's, as [the crate's docs](crate)
/// say.
///
/// An accessibility service is told the chip is a checkbox, checked while the chip is selected,
/// and reads its label.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct FilterChip {
	parts: Parts,
	elevated: bool,
	selected: bool,
}

impl FilterChip {
	/// A flat filter chip, which shows `label` and is `selected` or not.
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Self {
		Self {
			parts: Parts::new(id, label),
			elevated: false,
			selected,
		}
	}

	/// An elevated filter chip, which shows `label` and is `selected` or not.
	pub fn elevated(
		id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool,
	) -> Self {
		Self {
			parts: Parts::new(id, label),
			elevated: true,
			selected,
		}
	}

	/// Shows `icon` at the start of the chip, preceding the label, at the chip's icon size and in
	/// its icon color. When the chip is selected, this icon may visually indicate that the chip is
	/// selected (for example, via a checkmark icon).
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

impl Styled for FilterChip {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.parts.style
	}
}

impl InteractiveElement for FilterChip {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.parts.interactivity
	}
}

impl StatefulInteractiveElement for FilterChip {}

impl RenderOnce for FilterChip {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let content = if self.selected {
			scheme.on_secondary_container
		} else {
			scheme.on_surface_variant
		};
		let look = Look {
			content: Content {
				label: content,
				leading: content,
				trailing: content,
			},
			elevated: self.elevated,
			kind: Kind::Selectable {
				selected: self.selected,
			},
			spacing: self
				.parts
				.compact_spacing(HORIZONTAL_PADDING, HORIZONTAL_PADDING),
		};
		self.parts.render(&look, &scheme, window, cx)
	}
}
