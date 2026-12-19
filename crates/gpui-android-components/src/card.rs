// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Card.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Surface.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FilledCardTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/OutlinedCardTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevatedCardTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ElevationTokens.kt`.
//
// Copyright 2022 The Android Open Source Project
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

//! Material's cards.

use std::fmt;

use gpui::android::{AccessibleElement, RippleElement, StyledExt};
use gpui::prelude::*;
use gpui::{
	AlignSelf, AnyElement, App, ClickEvent, ElementId, Hsla, Interactivity, ReadGlobal, Rgba,
	StyleRefinement, Window, div, px,
};

use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ColorScheme, Theme, state};

const OUTLINE_WIDTH: f32 = 1.;
const ELEVATED_CONTAINER_ELEVATION: f32 = 1.;
const FILLED_DISABLED_CONTAINER_OPACITY: f32 = 0.38;
const OUTLINED_DISABLED_OUTLINE_OPACITY: f32 = 0.12;
const DISABLED_CONTENT_OPACITY: f32 = 0.38;

/// [Material Design card](https://m3.material.io/components/cards/overview).
///
/// Cards contain content and actions that relate information about a subject.
/// - See [`Card::filled`] for a card that provides subtle separation from the background.
/// - See [`Card::elevated`] for a card with a drop shadow.
/// - See [`Card::outlined`] for a card with a visual boundary around its container.
///
/// A card lays out its children in a column, as Compose's `Column` does: from its top, each at its
/// left and as wide as it is. Text in it is in the card's content color. It is clicked if it is
/// given a listener with [`Card::on_click`], and otherwise does not handle input events.
///
/// A card takes up a box at least 48 dp wide and tall, and its container fills the box, so the
/// size that the app's style gives the card is its container's. The style the app gives the card
/// is the box's, as [the crate's docs](crate) say: a margin, padding or background is outside the
/// container, as a modifier is outside upstream's card.
///
/// An accessibility service reads a card that is clicked or disabled as one, with the text in it,
/// and is told a disabled card is disabled. It goes through what is in a card that is neither.
#[derive(IntoElement)]
#[must_use]
pub struct Card {
	id: ElementId,
	variant: Variant,
	children: Vec<AnyElement>,
	on_click: Option<ClickHandler>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for Card {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Card")
			.field("id", &self.id)
			.field("variant", &self.variant)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
	Filled,
	Elevated,
	Outlined,
}

impl Card {
	/// A filled card.
	///
	/// Filled cards provide subtle separation from the background. This has less emphasis than
	/// elevated or outlined cards.
	pub fn filled(id: impl Into<ElementId>) -> Self {
		Self::new(id, Variant::Filled)
	}

	/// An elevated card.
	///
	/// Elevated cards have a drop shadow, providing more separation from the background than filled
	/// cards, but less than outlined cards.
	pub fn elevated(id: impl Into<ElementId>) -> Self {
		Self::new(id, Variant::Elevated)
	}

	/// An outlined card.
	///
	/// Outlined cards have a visual boundary around the container. This can provide greater
	/// emphasis than the other types.
	pub fn outlined(id: impl Into<ElementId>) -> Self {
		Self::new(id, Variant::Outlined)
	}

	fn new(id: impl Into<ElementId>, variant: Variant) -> Self {
		Self {
			id: id.into(),
			variant,
			children: Vec::new(),
			on_click: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when this card is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this card does nothing for now. A disabled card does not respond to user input, and
	/// it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}
}

impl ParentElement for Card {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for Card {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Card {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Card {}

impl RenderOnce for Card {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let colors = Colors::of(&theme.colors.scheme(window), self.variant, self.disabled);
		let mut container = div()
			.id(self.id)
			.flex()
			.flex_col()
			.items_start()
			.flex_grow_1()
			.min_w(px(0.))
			.rounded(theme.shapes.medium)
			// Cut to the container's shape, as upstream's surface clips its content.
			.overflow_hidden()
			.bg(colors.container)
			.when(self.variant == Variant::Elevated, |container| {
				container.elevation(px(ELEVATED_CONTAINER_ELEVATION))
			})
			.when_some(colors.outline, |container, outline| {
				container
					.border(px(OUTLINE_WIDTH))
					.border_overlay()
					.border_color(outline)
			})
			.text_color(colors.content)
			.accessibility(|a| a.disabled(self.disabled))
			.when(!self.disabled, |container| {
				container.when_some(self.on_click, |container, on_click| {
					container
						.ripple(state::ripple(colors.content))
						.on_click(on_click)
				})
			})
			.merged(self.interactivity)
			.children(self.children);
		container.style().align_self = Some(AlignSelf::Stretch);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window).child(container)
	}
}

struct Colors {
	container: Rgba,
	content: Hsla,
	outline: Option<Rgba>,
}

impl Colors {
	fn of(scheme: &ColorScheme, variant: Variant, disabled: bool) -> Self {
		let over = |color: Rgba, opacity: f32, under: Rgba| {
			under.blend(Rgba {
				a: opacity,
				..color
			})
		};
		let content = if disabled {
			Hsla::from(scheme.on_surface).alpha(DISABLED_CONTENT_OPACITY)
		} else {
			scheme.on_surface.into()
		};
		match variant {
			Variant::Filled => Self {
				container: if disabled {
					over(
						scheme.surface_variant,
						FILLED_DISABLED_CONTAINER_OPACITY,
						scheme.surface_container_highest,
					)
				} else {
					scheme.surface_container_highest
				},
				content,
				outline: None,
			},
			// Upstream's disabled container is `surface` at 0.38 over `surface`, which is `surface`.
			Variant::Elevated => Self {
				container: if disabled {
					scheme.surface
				} else {
					scheme.surface_container_low
				},
				content,
				outline: None,
			},
			Variant::Outlined => Self {
				container: scheme.surface,
				content,
				outline: Some(if disabled {
					over(
						scheme.outline,
						OUTLINED_DISABLED_OUTLINE_OPACITY,
						scheme.surface_container_low,
					)
				} else {
					scheme.outline_variant
				}),
			},
		}
	}
}
