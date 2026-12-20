// Adapted from Compose Material 3 Adaptive Navigation Suite 1.5.0, `compose/material3/material3-adaptive-navigation-suite/src/commonMain/kotlin/androidx/compose/material3/adaptive/navigationsuite/NavigationSuiteScaffold.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! The navigation bar, rail or drawer of a scaffold, whichever suits the window.

use std::fmt;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, ElementId, SharedString, Window, px};

use crate::window_size_class::{SizeClass, WindowSizeClass};
use crate::{
	Badge, DrawerSheet, IconSlot, NavigationDrawerItem, ShortNavigationBar, ShortNavigationBarItem,
	WideNavigationRail, WideNavigationRailItem,
};

/// How far in from the sides of a drawer's sheet Material places its items.
const DRAWER_ITEM_INSET: f32 = 12.;

/// Which navigation a [`NavigationSuite`] shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavigationSuiteType {
	/// A [`ShortNavigationBar`] at the bottom, with each item's icon above its label.
	ShortNavigationBarCompact,
	/// A [`ShortNavigationBar`] at the bottom, with each item's icon before its label.
	ShortNavigationBarMedium,
	/// A collapsed [`WideNavigationRail`] at the left.
	WideNavigationRailCollapsed,
	/// The sheet of a [`PermanentNavigationDrawer`](crate::PermanentNavigationDrawer) at the left,
	/// with a [`NavigationDrawerItem`] for each item.
	NavigationDrawer,
	/// No navigation, as for a screen that shows its content alone.
	None,
}

impl NavigationSuiteType {
	/// The navigation that Material recommends for a window of `class`: a bar with its icons on
	/// top in a window of compact width, a bar with its icons at the start in a wider one of compact
	/// height, as a phone held sideways is, and a rail otherwise.
	#[must_use]
	pub fn recommended(class: WindowSizeClass) -> Self {
		if class.width == SizeClass::Compact {
			Self::ShortNavigationBarCompact
		} else if class.height == SizeClass::Compact {
			Self::ShortNavigationBarMedium
		} else {
			Self::WideNavigationRailCollapsed
		}
	}
}

/// The navigation of a [`Scaffold`](crate::Scaffold): the same destinations as a navigation bar at
/// the bottom of a narrow window, and as a rail at the left of a wider one, as Compose's
/// `NavigationSuiteScaffold` shows them, or as a drawer at the left, or not at all.
///
/// The suite shows the navigation that [`NavigationSuiteType::recommended`] gives for the window's
/// [`WindowSizeClass`], unless the app sets it with [`suite_type`](Self::suite_type), and switches
/// as the window is resized, folded or turned. The bar and the rail draw the items as their own,
/// and the rail keeps how far it has moved with [`Window::use_keyed_state`] by the suite's `id`.
#[must_use]
pub struct NavigationSuite {
	id: ElementId,
	suite_type: Option<NavigationSuiteType>,
	items: Vec<NavigationSuiteItem>,
}

impl fmt::Debug for NavigationSuite {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("NavigationSuite")
			.field("id", &self.id)
			.field("suite_type", &self.suite_type)
			.field("items", &self.items)
			.finish()
	}
}

pub(crate) enum Shown {
	Bar(Box<ShortNavigationBar>),
	/// A rail or a drawer at the left.
	Side(AnyElement),
	None,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl NavigationSuite {
	/// A suite with no items.
	pub fn new(id: impl Into<ElementId>) -> Self {
		Self {
			id: id.into(),
			suite_type: None,
			items: Vec::new(),
		}
	}

	/// Shows `suite_type` whatever the size of the window.
	pub fn suite_type(mut self, suite_type: NavigationSuiteType) -> Self {
		self.suite_type = Some(suite_type);
		self
	}

	/// Puts `item` at the end of the suite.
	pub fn item(mut self, item: NavigationSuiteItem) -> Self {
		self.items.push(item);
		self
	}

	/// Puts `items` at the end of the suite, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = NavigationSuiteItem>) -> Self {
		self.items.extend(items);
		self
	}

	pub(crate) fn shown(self, window: &Window, cx: &App) -> Shown {
		let suite_type = self
			.suite_type
			.unwrap_or_else(|| NavigationSuiteType::recommended(WindowSizeClass::of(window)));
		match suite_type {
			NavigationSuiteType::ShortNavigationBarCompact
			| NavigationSuiteType::ShortNavigationBarMedium => {
				let icon_at_start = suite_type == NavigationSuiteType::ShortNavigationBarMedium;
				Shown::Bar(Box::new(
					ShortNavigationBar::new().items(
						self.items
							.into_iter()
							.map(|item| item.in_bar(icon_at_start)),
					),
				))
			}
			NavigationSuiteType::WideNavigationRailCollapsed => Shown::Side(
				WideNavigationRail::new(self.id)
					.items(self.items.into_iter().map(NavigationSuiteItem::in_rail))
					.into_any_element(),
			),
			NavigationSuiteType::NavigationDrawer => Shown::Side(
				DrawerSheet::new()
					.children(self.items.into_iter().map(NavigationSuiteItem::in_drawer))
					.permanent(window, cx)
					.into_any_element(),
			),
			NavigationSuiteType::None => Shown::None,
		}
	}
}

/// A destination of a [`NavigationSuite`]: an item of its bar, or of its rail.
#[must_use]
pub struct NavigationSuiteItem {
	id: ElementId,
	label: SharedString,
	icon: IconSlot,
	badge: Option<Badge>,
	selected: bool,
	disabled: bool,
	on_click: Option<ClickHandler>,
}

impl fmt::Debug for NavigationSuiteItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("NavigationSuiteItem")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("selected", &self.selected)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl NavigationSuiteItem {
	/// An item that shows `icon`, 24 dp square, with `label`, and is `selected` or not.
	pub fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		selected: bool,
	) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			icon: icon.into(),
			badge: None,
			selected,
			disabled: false,
			on_click: None,
		}
	}

	/// Draws `badge` over the top right corner of the item's icon, as a
	/// [`BadgedBox`](crate::BadgedBox) does.
	pub fn badge(mut self, badge: Badge) -> Self {
		self.badge = Some(badge);
		self
	}

	/// Called when this item is clicked, whether or not it is selected.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether this item does nothing for now, as a disabled item of a bar or a rail does. An item
	/// of a drawer, which has no look of its own for that, only ignores clicks.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	fn in_bar(self, icon_at_start: bool) -> ShortNavigationBarItem {
		let mut item = ShortNavigationBarItem::new(self.id, self.label, self.icon, self.selected)
			.disabled(self.disabled);
		if icon_at_start {
			item = item.icon_at_start();
		}
		if let Some(badge) = self.badge {
			item = item.badge(badge);
		}
		match self.on_click {
			Some(handler) => item.on_click(handler),
			None => item,
		}
	}

	/// The item in a drawer, which does nothing while it is disabled.
	fn in_drawer(self) -> NavigationDrawerItem {
		let mut item = NavigationDrawerItem::new(self.id, self.label, self.selected)
			.icon(self.icon)
			.mx(px(DRAWER_ITEM_INSET));
		if let Some(badge) = self.badge {
			item = item.badge(badge);
		}
		match self.on_click {
			Some(handler) if !self.disabled => item.on_click(handler),
			_ => item,
		}
	}

	fn in_rail(self) -> WideNavigationRailItem {
		let mut item = WideNavigationRailItem::new(self.id, self.label, self.icon, self.selected)
			.disabled(self.disabled);
		if let Some(badge) = self.badge {
			item = item.badge(badge);
		}
		match self.on_click {
			Some(handler) => item.on_click(handler),
			None => item,
		}
	}
}
