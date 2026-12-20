// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationDrawer.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationDrawerTokens.kt`.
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

//! An item of a navigation drawer.

use std::fmt;

use gpui::android::{AccessibleElement, RippleElement, Role};
use gpui::prelude::*;
use gpui::{
	AlignSelf, AnyElement, App, ClickEvent, ElementId, Hsla, Interactivity, ReadGlobal,
	SharedString, StyleRefinement, Window, div, px,
};

use crate::icon_slot::Icon;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{IconSlot, Theme, TypeStyleExt, state};

const HEIGHT: f32 = 56.;
const START_PADDING: f32 = 16.;
const END_PADDING: f32 = 24.;
const ICON_SIZE: f32 = 24.;
const SPACE: f32 = 12.;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Material Design navigation drawer item.
///
/// A [`NavigationDrawerItem`] represents a destination within drawers, either
/// [`ModalNavigationDrawer`](super::ModalNavigationDrawer),
/// [`PermanentNavigationDrawer`](super::PermanentNavigationDrawer) or
/// [`DismissibleNavigationDrawer`](super::DismissibleNavigationDrawer).
///
/// The item is a row 56 dp tall, with fully rounded corners, of its icon, its label and its badge,
/// on the theme's secondary container color while it is selected. It tells accessibility services
/// that it is a tab, and whether it is selected. Material places items 12 dp in from the sheet's
/// sides, which the app gives each with a horizontal margin.
#[derive(IntoElement)]
#[must_use]
pub struct NavigationDrawerItem {
	id: ElementId,
	label: SharedString,
	selected: bool,
	icon: Option<Icon>,
	badge: Option<AnyElement>,
	on_click: Option<ClickHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for NavigationDrawerItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("NavigationDrawerItem")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("selected", &self.selected)
			.field("icon", &self.icon)
			.finish_non_exhaustive()
	}
}

impl NavigationDrawerItem {
	/// An item with the text `label`, which is `selected` or not.
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			selected,
			icon: None,
			badge: None,
			on_click: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when this item is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// The icon of this item, before its label.
	pub fn icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.icon = Some(Icon::new(icon));
		self
	}

	/// The badge to show on the right side of this item, in the color of its label.
	pub fn badge(mut self, badge: impl IntoElement) -> Self {
		self.badge = Some(badge.into_any_element());
		self
	}
}

impl Styled for NavigationDrawerItem {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for NavigationDrawerItem {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for NavigationDrawerItem {}

impl RenderOnce for NavigationDrawerItem {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let (container, content, pressed) = if self.selected {
			let content = Hsla::from(scheme.on_secondary_container);
			(scheme.secondary_container.into(), content, content)
		} else {
			let transparent = Hsla::transparent_black();
			(
				transparent,
				scheme.on_surface_variant.into(),
				scheme.on_surface.into(),
			)
		};
		let row = div()
			.id(self.id)
			.flex()
			.flex_grow_1()
			.items_center()
			.min_w(px(0.))
			.min_h(px(HEIGHT))
			.pl(px(START_PADDING))
			.pr(px(END_PADDING))
			.rounded_full()
			.bg(container)
			.text_color(content)
			.type_style(theme.typography.label_large)
			.accessibility(|a| a.role(Role::Tab).selected(self.selected))
			.when_some(self.on_click, |row, on_click| {
				row.ripple(state::ripple(pressed)).on_click(on_click)
			})
			.when_some(self.icon, |row, icon| {
				row.child(
					icon.flex_none()
						.size(px(ICON_SIZE))
						.mr(px(SPACE))
						.text_color(content),
				)
			})
			.child(div().flex_1().min_w(px(0.)).child(self.label))
			.when_some(self.badge, |row, badge| {
				row.child(div().flex_none().pl(px(SPACE)).child(badge))
			})
			.merged(self.interactivity);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			// Stretched, where a width of 100% would be the parent's width beside the item's margins.
			.when(self.style.size.width.is_none(), |mut item| {
				item.style().align_self = Some(AlignSelf::Stretch);
				item
			})
			.child(row)
	}
}
