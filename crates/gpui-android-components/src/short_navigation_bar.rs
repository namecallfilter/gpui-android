// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ShortNavigationBar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationBarTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationBarVerticalItemTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationBarHorizontalItemTokens.kt`.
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

//! Material's short navigation bar.

use std::fmt;

use gpui::android::{
	Accessibility, AccessibleElement, KeyboardAvoidingElement, SafeAreaElement, Sides, Timing,
};
use gpui::prelude::*;
use gpui::{
	App, ClickEvent, Div, ElementId, Hsla, Interactivity, ReadGlobal, SharedString, Stateful,
	StyleRefinement, Window, div, px,
};

use crate::icon_slot::Icon;
use crate::navigation_item::{self, Grows, NavigationItem, Parts};
use crate::{Badge, ColorScheme, IconSlot, SnackbarHost, Theme, TypeStyleExt, Typography, state};

const CONTAINER_HEIGHT: f32 = 64.;
const TOP_INDICATOR_WIDTH: f32 = 56.;
const TOP_INDICATOR_HEIGHT: f32 = 32.;
const TOP_ITEM_VERTICAL_PADDING: f32 = 6.;
const TOP_INDICATOR_TO_LABEL: f32 = 4.;
const START_INDICATOR_HEIGHT: f32 = 40.;
const START_INDICATOR_SIDE_SPACE: f32 = 16.;
const START_ICON_TO_LABEL: f32 = 4.;

/// [Material Design short navigation bar](https://m3.material.io/components/navigation-bar/overview).
///
/// Short navigation bars offer a persistent and convenient way to switch between primary
/// destinations in an app.
///
/// The recommended configuration of the short navigation bar depends on the width size of the
/// screen or window. For screens or windows of a compact width, the bar has its items laid out
/// evenly, each with its icon above its label.
///
/// The bar is as wide as its parent, on the theme's surface container color, and gives each item
/// an equal share of its width. It is at least 64 dp tall, as tall as its tallest item, and padded
/// at its left, right and bottom by the window's safe area, so its items stay clear of the system
/// bars when it is at the bottom of the window.
///
/// The bar lays its items out itself, so it takes them with [`item`](Self::item) and
/// [`items`](Self::items) rather than as children. The style that the app gives the bar is its
/// own.
///
/// A bar that is given a [`snackbar_host`](Self::snackbar_host) shows the host's snackbars above
/// itself.
#[derive(IntoElement, Default)]
#[must_use]
pub struct ShortNavigationBar {
	items: Vec<ShortNavigationBarItem>,
	snackbar_host: Option<SnackbarHost>,
	safe_area: Option<Sides>,
	avoids_keyboard: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ShortNavigationBar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ShortNavigationBar")
			.field("items", &self.items)
			.finish_non_exhaustive()
	}
}

impl ShortNavigationBar {
	/// A bar with no items.
	pub fn new() -> Self {
		Self::default()
	}

	/// Puts `item` at the end of the bar.
	pub fn item(mut self, item: ShortNavigationBarItem) -> Self {
		self.items.push(item);
		self
	}

	/// Puts `items` at the end of the bar, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = ShortNavigationBarItem>) -> Self {
		self.items.extend(items);
		self
	}

	/// Shows the snackbars of `host` 12 dp above the bar's top, in place of the bottom of the
	/// window, and above the on-screen keyboard while it reaches higher than the bar. The host is
	/// in an overlay that the bar holds, as it is on its own, so its snackbars show only while the
	/// bar does, and it is placed there whether or not it is [inline](SnackbarHost::inline). A
	/// [`Scaffold`](crate::Scaffold) places its own snackbar host above its navigation bar.
	pub fn snackbar_host(mut self, host: SnackbarHost) -> Self {
		self.snackbar_host = Some(host);
		self
	}

	/// Pads the bar's items by the safe area at `sides` in place of its left, right and bottom, as
	/// Compose's `windowInsets` does: `Sides::NONE` for a bar that is not at the bottom of the
	/// window.
	pub fn safe_area_sides(mut self, sides: Sides) -> Self {
		self.safe_area = Some(sides);
		self
	}

	pub(crate) fn avoiding_keyboard(mut self, avoids: bool) -> Self {
		self.avoids_keyboard = avoids;
		self
	}
}

impl Styled for ShortNavigationBar {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ShortNavigationBar {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ShortNavigationBar {}

impl RenderOnce for ShortNavigationBar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let motion = theme.motion.default_spatial;
		let ripple = state::ripple(scheme.on_surface.into());
		let items = self
			.items
			.into_iter()
			.map(|item| item.drawn(&scheme, &theme.typography, ripple, motion));
		let mut bar = div().w_full().bg(scheme.surface_container);
		bar.style().refine(&self.style);
		bar.interactivity().merge(self.interactivity);
		let bar = bar.child(
			div()
				.safe_area_padding_at(
					self.safe_area
						.unwrap_or(Sides::RIGHT | Sides::BOTTOM | Sides::LEFT),
				)
				.when(
					self.avoids_keyboard,
					KeyboardAvoidingElement::avoid_keyboard,
				)
				.child(
					div()
						.flex()
						.min_h(px(CONTAINER_HEIGHT))
						.accessibility(Accessibility::selectable_group)
						.children(items),
				),
		);
		match self.snackbar_host {
			Some(host) => host.above(bar, window, cx),
			None => bar,
		}
	}
}

/// An item of a [`ShortNavigationBar`]: an icon in an indicator, and a label under it or beside
/// it.
///
/// The indicator of a selected item is a pill in the theme's secondary container color behind the
/// icon. It grows from its middle and fades in when the item is selected, and shrinks and fades out
/// when it is not, with the theme's `default_spatial`. A press anywhere on the item ripples in the
/// indicator's pill, from where the item is touched. The item's colors change at once when it is
/// selected or not.
///
/// An accessibility service is told an item is a tab, whether it is selected and whether it is
/// disabled, and reads it with its label.
#[must_use]
pub struct ShortNavigationBarItem {
	item: NavigationItem,
	icon_position: IconPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconPosition {
	Top,
	Start,
}

impl fmt::Debug for ShortNavigationBarItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ShortNavigationBarItem")
			.field("item", &self.item)
			.field("icon_position", &self.icon_position)
			.finish()
	}
}

impl ShortNavigationBarItem {
	/// An item that shows `icon`, 24 dp square, above `label`, and is `selected` or not.
	pub fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		selected: bool,
	) -> Self {
		Self {
			item: NavigationItem::new(id, label, Icon::new(icon), selected),
			icon_position: IconPosition::Top,
		}
	}

	/// Puts the icon before the label, with the indicator, 40 dp tall, around both, as Material
	/// lays out the items of a bar in a window of medium width.
	pub fn icon_at_start(mut self) -> Self {
		self.icon_position = IconPosition::Start;
		self
	}

	/// Draws `badge` over the top right corner of the item's icon, as a
	/// [`BadgedBox`](crate::BadgedBox) does.
	pub fn badge(mut self, badge: Badge) -> Self {
		self.item.badge(badge);
		self
	}

	/// Called when this item is clicked, whether or not it is selected.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.item.on_click(handler);
		self
	}

	/// Whether this item does nothing for now. A disabled item does not respond to user input, its
	/// icon and label are dimmed, and it is disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.item.disabled(disabled);
		self
	}

	/// What the item draws in a bar with the colors of `scheme`, as wide as the bar gives it and as
	/// tall as the bar, pressed with `ripple` and with its indicator moving with `motion`.
	fn drawn(
		self, scheme: &ColorScheme, typography: &Typography, ripple: Hsla, motion: Timing,
	) -> Stateful<Div> {
		let top = self.icon_position == IconPosition::Top;
		let colors = self.item.colors(scheme, !top);
		let indicator = self.item.indicator(scheme, motion, Grows::Middle);
		let Parts {
			root,
			label,
			icon,
			interactive,
		} = self.item.into_parts(colors.icon);
		let label = div()
			.type_style(typography.label_medium)
			.text_color(colors.label)
			.text_center()
			.child(label);
		let (beside, under) = if top {
			(None, Some(label.mt(px(TOP_INDICATOR_TO_LABEL))))
		} else {
			(Some(label), None)
		};
		let pill = div()
			.relative()
			.flex()
			.items_center()
			.justify_center()
			.map(|pill| {
				if top {
					pill.w(px(TOP_INDICATOR_WIDTH)).h(px(TOP_INDICATOR_HEIGHT))
				} else {
					pill.min_h(px(START_INDICATOR_HEIGHT))
						.px(px(START_INDICATOR_SIDE_SPACE))
						.gap_x(px(START_ICON_TO_LABEL))
				}
			})
			.child(indicator)
			.child(icon)
			.children(beside)
			.when(interactive, |pill| {
				pill.child(navigation_item::ripple(ripple))
			});
		root.flex()
			.flex_col()
			.items_center()
			.justify_center()
			.flex_1()
			.min_w(px(0.))
			.when(top, |item| item.py(px(TOP_ITEM_VERTICAL_PADDING)))
			.child(pill)
			.children(under)
	}
}
