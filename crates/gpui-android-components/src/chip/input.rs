// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Chip.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ChipsTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/InputChipTokens.kt`.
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

//! Material's input chips.

use std::fmt;

use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, ElementId, Interactivity, ReadGlobal, SharedString,
	StyleRefinement, Window, div,
};

use super::parts::{Content, HORIZONTAL_PADDING, Kind, Look, Parts, Slot};
use crate::icon_slot::Icon;
use crate::{IconSlot, Theme};

/// The space between an input chip's container and its content at the start, where that is an
/// avatar or the label, and at the end, where that is the label, in dp.
const COMPACT_PADDING: f32 = 4.;

const DISABLED_AVATAR_OPACITY: f32 = 0.38;

/// [Material Design input chip](https://m3.material.io/components/chips/overview).
///
/// Chips help people enter information, make selections, filter content, or trigger actions. Chips
/// can show multiple interactive elements together in the same area, such as a list of selectable
/// movie times, or a series of email contacts.
///
/// Input chips represent discrete pieces of information entered by a user. An input chip's
/// corners round fully while it is selected, and square while it is pressed.
///
/// An Input Chip can have a leading icon or an avatar at its start. In case both are provided, the
/// avatar will take precedence and will be displayed.
///
/// An input chip takes up a box at least 48 dp wide and tall. Its container, at least 32 dp
/// tall, is centered in the box and fills its width, and takes touches in the 48 dp of the box's
/// height around it. The style the app gives the chip is the box's, as [the crate's docs](crate)
/// say.
///
/// An accessibility service is told the chip is a checkbox, checked while the chip is selected,
/// and reads its label.
#[derive(IntoElement)]
#[must_use]
pub struct InputChip {
	parts: Parts,
	selected: bool,
	avatar: Option<AnyElement>,
}

impl fmt::Debug for InputChip {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("InputChip")
			.field("parts", &self.parts)
			.field("selected", &self.selected)
			.finish_non_exhaustive()
	}
}

impl InputChip {
	/// An input chip, which shows `label` and is `selected` or not.
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Self {
		Self {
			parts: Parts::new(id, label),
			selected,
			avatar: None,
		}
	}

	/// Shows `icon` at the start of the chip, preceding the label, at the chip's icon size and in
	/// its icon color.
	pub fn leading_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.parts.leading = Some(Slot::Icon(Icon::new(icon)));
		self
	}

	/// Shows `avatar` at the start of the chip, preceding the label, cut to a circle, such as an
	/// image 24 dp square. It takes the place of a leading icon.
	pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
		self.avatar = Some(avatar.into_any_element());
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

impl Styled for InputChip {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.parts.style
	}
}

impl InteractiveElement for InputChip {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.parts.interactivity
	}
}

impl StatefulInteractiveElement for InputChip {}

impl RenderOnce for InputChip {
	fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		if let Some(avatar) = self.avatar {
			let shaped = div()
				.flex_none()
				.rounded_full()
				.overflow_hidden()
				.when(self.parts.disabled, |avatar| {
					avatar.opacity(DISABLED_AVATAR_OPACITY)
				})
				.child(avatar);
			self.parts.leading = Some(Slot::Avatar(shaped.into_any_element()));
		}
		let start = match self.parts.leading {
			Some(Slot::Icon(_)) => HORIZONTAL_PADDING,
			Some(Slot::Avatar(_)) | None => COMPACT_PADDING,
		};
		let end = if self.parts.trailing.is_some() {
			HORIZONTAL_PADDING
		} else {
			COMPACT_PADDING
		};
		let content = if self.selected {
			Content {
				label: scheme.on_secondary_container,
				leading: scheme.primary,
				trailing: scheme.on_secondary_container,
			}
		} else {
			Content {
				label: scheme.on_surface_variant,
				leading: scheme.on_surface_variant,
				trailing: scheme.on_surface_variant,
			}
		};
		let look = Look {
			content,
			elevated: false,
			kind: Kind::Selectable {
				selected: self.selected,
			},
			spacing: self.parts.compact_spacing(start, end),
		};
		self.parts.render(&look, &scheme, window, cx)
	}
}
