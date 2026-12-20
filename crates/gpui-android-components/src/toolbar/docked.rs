// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/BottomAppBarTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/DockedToolbarTokens.kt`.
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

//! Material's docked toolbar, which upstream names a flexible bottom app bar.

use std::fmt;

use gpui::android::{Bound, DrivenElement, DrivenValue, SafeAreaElement, Sides, WindowExt};
use gpui::prelude::*;
use gpui::{App, Entity, Interactivity, ReadGlobal, StyleRefinement, Window, div, px};

use super::Colors;
use crate::{BarAction, Theme};

const CONTAINER_HEIGHT: f32 = 64.;
const SIDE_SPACE: f32 = 16.;
const FIXED_SPACE: f32 = 32.;

/// [Material Design docked toolbar](https://m3.material.io/components/toolbars/overview), which
/// Compose names a flexible bottom app bar.
///
/// A docked toolbar is a container for actions that sits at the bottom of the screen, spanning its
/// width. It can collapse as the content above it scrolls, with
/// [`exit_always`](Self::exit_always).
///
/// The bar is as wide as its parent, in the theme's surface container color, or its primary
/// container color when it is [vibrant](Self::vibrant). Its items are in a row 64 dp tall, 16 dp in
/// from its ends, which is padded at its left, right and bottom by the window's safe area, so its
/// items stay clear of the system bars when it is at the bottom of the window. The items are spread
/// across the row, the first at its start and the last at its end, unless the bar has [fixed
/// spacing](Self::fixed_spacing).
///
/// The bar's items are icon buttons, or [custom](BarAction::custom) elements, which it takes with
/// [`item`](Self::item) and [`items`](Self::items). The icons of the standard and outlined ones,
/// and the custom ones, are in the bar's content color: the theme's on surface color, or its on
/// primary container color when the bar is vibrant.
/// The style that the app gives the bar is its own.
#[derive(IntoElement, Default)]
#[must_use]
pub struct FlexibleBottomAppBar {
	items: Vec<BarAction>,
	vibrant: bool,
	fixed_spacing: bool,
	exit: Option<Entity<DrivenValue>>,
	safe_area: Option<Sides>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for FlexibleBottomAppBar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FlexibleBottomAppBar")
			.field("items", &self.items)
			.field("vibrant", &self.vibrant)
			.field("fixed_spacing", &self.fixed_spacing)
			.finish_non_exhaustive()
	}
}

impl FlexibleBottomAppBar {
	/// A bar with no items.
	pub fn new() -> Self {
		Self::default()
	}

	/// Puts `item` at the end of the bar.
	pub fn item(mut self, item: impl Into<BarAction>) -> Self {
		self.items.push(item.into());
		self
	}

	/// Puts `items` at the end of the bar, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = impl Into<BarAction>>) -> Self {
		self.items.extend(items.into_iter().map(Into::into));
		self
	}

	/// Gives the bar the theme's primary container color, and its items' icons the theme's on
	/// primary container color.
	pub fn vibrant(mut self) -> Self {
		self.vibrant = true;
		self
	}

	/// Spaces the items 32 dp apart in the middle of the bar, as upstream's
	/// `FlexibleFixedHorizontalArrangement` does, rather than across it.
	pub fn fixed_spacing(mut self) -> Self {
		self.fixed_spacing = true;
		self
	}

	/// Collapses the bar as `value` grows: the bar is as many dp shorter as the value, down to no
	/// height, and what is in it stays at its top, cut off at its bottom.
	///
	/// The value is one that the content above the bar moves as it scrolls, as a
	/// [`scroll_movement`](DrivenValue::scroll_movement) or a
	/// [`list_movement`](DrivenValue::list_movement) moves, from 0 up to the bar's height: 64 dp and
	/// the safe area below it. The bar then collapses as the content scrolls up, and comes back as
	/// it scrolls down, as upstream's `exitAlwaysScrollBehavior` has it. While a touch exploration
	/// service, such as a screen reader, is on, the bar stays all the way in, whatever the value.
	pub fn exit_always(mut self, value: &Entity<DrivenValue>) -> Self {
		self.exit = Some(value.clone());
		self
	}

	/// Pads the bar's content by the safe area at `sides` in place of its left, right and bottom,
	/// as Compose's `windowInsets` does: `Sides::NONE` for a bar that is not at the bottom of the
	/// window. A bar that [exits](Self::exit_always) is then as tall as the safe area at its
	/// bottom only if `sides` has it.
	pub fn safe_area_sides(mut self, sides: Sides) -> Self {
		self.safe_area = Some(sides);
		self
	}
}

impl Styled for FlexibleBottomAppBar {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for FlexibleBottomAppBar {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for FlexibleBottomAppBar {}

impl RenderOnce for FlexibleBottomAppBar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let colors = Colors::of(&scheme, self.vibrant);
		let safe_area = self
			.safe_area
			.unwrap_or(Sides::RIGHT | Sides::BOTTOM | Sides::LEFT);
		let bottom = if safe_area.contains(Sides::BOTTOM) {
			f32::from(window.safe_area_insets().bottom)
		} else {
			0.
		};
		let height = CONTAINER_HEIGHT + bottom;
		let row = div()
			.flex()
			.items_center()
			.h(px(CONTAINER_HEIGHT))
			.px(px(SIDE_SPACE))
			.map(|row| {
				if self.fixed_spacing {
					row.justify_center().gap_x(px(FIXED_SPACE))
				} else {
					row.justify_between()
				}
			})
			.children(colors.items(self.items));
		let mut bar = div()
			.flex()
			.flex_col()
			.w_full()
			.overflow_hidden()
			.bg(colors.container);
		bar.style().refine(&self.style);
		bar.interactivity().merge(self.interactivity);
		let exit = self.exit.filter(|_| !window.is_touch_exploration_enabled());
		bar.when_some(exit, |bar, value| {
			bar.bind(&value, Bound::height([(0., px(height)), (height, px(0.))]))
		})
		.child(
			div()
				.flex()
				.flex_col()
				.flex_none()
				.safe_area_padding_at(safe_area)
				.child(row),
		)
	}
}
