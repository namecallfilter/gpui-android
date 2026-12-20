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
	AlignSelf, AnyElement, App, ClickEvent, ElementId, Hsla, Interactivity, Pixels, ReadGlobal,
	Refineable, Rgba, StyleRefinement, Window, div, px,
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
/// A card with a listener takes up a box at least 48 dp wide and tall, and its container fills the
/// box, so the size that the app's style gives the card is its container's. The style the app
/// gives such a card is the box's, as [the crate's docs](crate) say: a margin, padding or
/// background is outside the container, as a modifier is outside upstream's clickable card. A card
/// with no listener has no box, as upstream's has no least size, and the style the app gives it is
/// its container's own.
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
	colors: Option<CardColors>,
	shape: Option<Pixels>,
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
			colors: None,
			shape: None,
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

	/// Draws this card's container and content in `colors` in place of its kind's, which keeps its
	/// kind's outline and shadow.
	pub fn colors(mut self, colors: CardColors) -> Self {
		self.colors = Some(colors);
		self
	}

	/// Rounds this card's container's corners by `radius` in place of the theme's medium shape.
	pub fn shape(mut self, radius: Pixels) -> Self {
		self.shape = Some(radius);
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
		let scheme = theme.colors.scheme(window);
		let outline = self.variant.outline(&scheme, self.disabled);
		let (container_color, content) = self
			.colors
			.unwrap_or_else(|| self.variant.colors(&scheme))
			.picked(self.disabled);
		let in_box = self.on_click.is_some();
		let mut container = div()
			.id(self.id)
			.flex()
			.flex_col()
			.items_start()
			.rounded(self.shape.unwrap_or(theme.shapes.medium))
			// Cut to the container's shape, as upstream's surface clips its content.
			.overflow_hidden()
			.bg(container_color)
			.when(self.variant == Variant::Elevated, |container| {
				container.elevation(px(ELEVATED_CONTAINER_ELEVATION))
			})
			.when_some(outline, |container, outline| {
				container
					.border(px(OUTLINE_WIDTH))
					.border_overlay()
					.border_color(outline)
			})
			.text_color(content)
			.accessibility(|a| a.disabled(self.disabled))
			.when(!self.disabled, |container| {
				container.when_some(self.on_click, |container, on_click| {
					container.ripple(state::ripple(content)).on_click(on_click)
				})
			})
			.merged(self.interactivity)
			.children(self.children);
		if !in_box {
			container.style().refine(&self.style);
			return container.into_any_element();
		}
		container = container.flex_grow_1().min_w(px(0.));
		container.style().align_self = Some(AlignSelf::Stretch);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			.child(container)
			.into_any_element()
	}
}

impl Variant {
	fn colors(self, scheme: &ColorScheme) -> CardColors {
		match self {
			Self::Filled => CardColors::filled(scheme),
			Self::Elevated => CardColors::elevated(scheme),
			Self::Outlined => CardColors::outlined(scheme),
		}
	}

	fn outline(self, scheme: &ColorScheme, disabled: bool) -> Option<Rgba> {
		match (self, disabled) {
			(Self::Filled | Self::Elevated, _) => None,
			(Self::Outlined, false) => Some(scheme.outline_variant),
			(Self::Outlined, true) => Some(over(
				scheme.outline,
				OUTLINED_DISABLED_OUTLINE_OPACITY,
				scheme.surface_container_low,
			)),
		}
	}
}

/// The colors of a [`Card`] while it is enabled and while it is disabled, as Compose's
/// `CardColors` are, which [`Card::colors`] draws it in.
///
/// Each kind of card's colors in a scheme are a constructor, from which the app changes what it
/// wants: `CardColors { container: ..., ..CardColors::filled(&scheme) }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardColors {
	/// The container's color while the card is enabled.
	pub container: Hsla,
	/// The color of the text in the card while it is enabled.
	pub content: Hsla,
	/// The container's color while the card is disabled.
	pub disabled_container: Hsla,
	/// The color of the text in the card while it is disabled.
	pub disabled_content: Hsla,
}

impl CardColors {
	/// A [filled](Card::filled) card's colors in `scheme`, as Compose's `CardDefaults.cardColors`
	/// are.
	#[must_use]
	pub fn filled(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.surface_container_highest.into(),
			disabled_container: over(
				scheme.surface_variant,
				FILLED_DISABLED_CONTAINER_OPACITY,
				scheme.surface_container_highest,
			)
			.into(),
			..Self::outlined(scheme)
		}
	}

	/// An [elevated](Card::elevated) card's colors in `scheme`, as Compose's
	/// `CardDefaults.elevatedCardColors` are.
	#[must_use]
	pub fn elevated(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.surface_container_low.into(),
			// Upstream's is `surface` at 0.38 over `surface`, which is `surface`.
			disabled_container: scheme.surface.into(),
			..Self::outlined(scheme)
		}
	}

	/// An [outlined](Card::outlined) card's colors in `scheme`, as Compose's
	/// `CardDefaults.outlinedCardColors` are.
	#[must_use]
	pub fn outlined(scheme: &ColorScheme) -> Self {
		Self {
			container: scheme.surface.into(),
			content: scheme.on_surface.into(),
			disabled_container: scheme.surface.into(),
			disabled_content: Hsla::from(scheme.on_surface).alpha(DISABLED_CONTENT_OPACITY),
		}
	}

	/// The container's color and the content's color of a card that is `disabled` or not.
	fn picked(self, disabled: bool) -> (Hsla, Hsla) {
		if disabled {
			(self.disabled_container, self.disabled_content)
		} else {
			(self.container, self.content)
		}
	}
}

/// `color` at `opacity` over `under`.
fn over(color: Rgba, opacity: f32, under: Rgba) -> Rgba {
	under.blend(Rgba {
		a: opacity,
		..color
	})
}
