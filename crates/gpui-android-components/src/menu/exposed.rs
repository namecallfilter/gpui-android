// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ExposedDropdownMenu.kt` and `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/ExposedDropdownMenu.android.kt`.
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

//! Material's exposed dropdown menu: a text field with a menu of choices under it.

use std::rc::Rc;
use std::{fmt, mem};

use gpui::android::{
	AccessibleElement, AnchorAlign, BackHandlingElement, MeasuredElement, Role, StyledExt,
	WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Entity, Hsla, Interactivity, MouseButton,
	ReadGlobal, Refineable, Stateful, StyleRefinement, Window, div, px,
};

use super::{DISABLED_CONTENT_OPACITY, DropdownMenuItem, ICON_SIZE, surface};
use crate::icon_slot::Icon;
use crate::interactive::MergedElement;
use crate::laid_out_width::{LaidOutWidth, keep_width};
use crate::{IconSlot, TextField, Theme};

type ExpandedChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// [Material Design exposed dropdown menu](https://m3.material.io/components/menus/overview).
///
/// Menus display a list of choices on a temporary surface. They appear when users interact with a
/// button, action, or other control.
///
/// Exposed dropdown menus display the currently selected item in a text field to which the menu
/// is anchored. In some cases, it can accept and display user input (whether or not it's listed as
/// a menu choice), in which case it may be used to implement autocomplete.
///
/// The menu is shown under the field while the app has it [expanded](Self::new) and it has
/// [items](Self::items) or children, placed as [`DropdownMenu`](super::DropdownMenu) places
/// itself, and as wide as the field. Its children follow its items, in its column, as a dropdown
/// menu's do. The app closes it by calling for it to be collapsed, as it does when one of its
/// items is clicked.
///
/// A field that is not [editable](Self::editable) is read-only, and a tap anywhere on it asks the
/// app to expand or collapse the menu. Its menu is modal, as a dropdown menu is: a touch outside
/// it or back asks the app to collapse it, and the touch reaches nothing beneath.
///
/// An editable field keeps focus and the keyboard while its menu is shown, and the user types in
/// it as the app expands the menu, such as with the items that match what is typed. A tap on its
/// [trailing icon](Self::trailing_icon) asks the app to expand or collapse the menu, a touch that
/// goes down outside the menu or back asks the app to collapse it, and the touch goes on to what
/// it is on. A touch on the trailing icon while the menu is shown asks only if it is a tap.
///
/// The trailing icon is turned upside down while the menu is expanded. Accessibility services are
/// told that what expands and collapses the menu, the field that is not editable or the trailing
/// icon of one that is, is a button labelled "Toggle dropdown menu", whose state is "Expanded" or
/// "Collapsed", in the user's language.
///
/// The style the app gives the exposed dropdown menu is that of the box that the field fills.
#[derive(IntoElement)]
#[must_use]
pub struct ExposedDropdownMenu {
	id: ElementId,
	field: TextField,
	expanded: bool,
	on_expanded_change: ExpandedChange,
	editable: bool,
	disabled: bool,
	trailing_icon: Option<Icon>,
	items: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ExposedDropdownMenu {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ExposedDropdownMenu")
			.field("id", &self.id)
			.field("field", &self.field)
			.field("expanded", &self.expanded)
			.field("editable", &self.editable)
			.field("disabled", &self.disabled)
			.field("trailing_icon", &self.trailing_icon)
			.finish_non_exhaustive()
	}
}

impl ExposedDropdownMenu {
	/// An exposed dropdown menu of `field`, whose menu is shown while it is `expanded`, which
	/// calls `on_expanded_change` with whether the user asks for the menu to be expanded. Its `id`
	/// keeps the field's width, and where the menu is scrolled to while it is shown.
	pub fn new(
		id: impl Into<ElementId>, field: TextField, expanded: bool,
		on_expanded_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			id: id.into(),
			field,
			expanded,
			on_expanded_change: Rc::new(on_expanded_change),
			editable: false,
			disabled: false,
			trailing_icon: None,
			items: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Whether the user types in the field. A field that is not editable is read-only.
	pub fn editable(mut self, editable: bool) -> Self {
		self.editable = editable;
		self
	}

	/// Whether the field is disabled, and the menu is neither expanded nor collapsed by the user.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// The icon at the end of the field, which takes the place of the field's own trailing icon,
	/// typically an arrow that points down.
	pub fn trailing_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.trailing_icon = Some(Icon::new(icon));
		self
	}

	/// The items of the menu, which stretch across it.
	pub fn items(mut self, items: impl IntoIterator<Item = DropdownMenuItem>) -> Self {
		self.items.extend(
			items
				.into_iter()
				.map(|item| item.stretched().into_any_element()),
		);
		self
	}
}

impl ParentElement for ExposedDropdownMenu {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.items.extend(elements);
	}
}

impl Styled for ExposedDropdownMenu {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ExposedDropdownMenu {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ExposedDropdownMenu {}

/// Whether the finger on the trailing icon of an editable field went down while the menu was
/// shown, which is also a touch outside the menu.
struct DownWhileShown(bool);

impl RenderOnce for ExposedDropdownMenu {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let (width, down_while_shown) = window.with_id(self.id.clone(), |window| {
			(
				window.use_keyed_state("width", cx, |_, _| LaidOutWidth(None)),
				window.use_keyed_state("toggle", cx, |_, _| DownWhileShown(false)),
			)
		});
		let scheme = Theme::global(cx).colors.scheme(window);
		let icon_color = if self.disabled {
			Hsla::from(scheme.on_surface).alpha(DISABLED_CONTENT_OPACITY)
		} else {
			scheme.on_surface_variant.into()
		};
		let expanded = self.expanded;
		let shown = expanded && !self.items.is_empty();
		let editable = self.editable;
		let change = self.on_expanded_change;
		let toggles = (!self.disabled).then_some(&change);
		let icon = self.trailing_icon.map(|icon| {
			icon.size(px(ICON_SIZE))
				.text_color(icon_color)
				.when(expanded, |icon| icon.rotate(180.))
		});
		let mut field = self.field;
		if !editable {
			field = field.read_only(true);
		}
		if self.disabled {
			field = field.disabled(true);
		}
		if let Some(icon) = icon {
			field = field.trailing_icon(if editable {
				toggle(expanded, toggles, window)
					.when(toggles.is_some(), |toggle| {
						keep_down(toggle, shown, &down_while_shown)
					})
					.size_full()
					.flex()
					.items_center()
					.justify_center()
					.child(icon)
					.into_any_element()
			} else {
				icon.into_any_element()
			});
		}
		let menu = shown.then(|| {
			let mut sized = StyleRefinement::default();
			sized.size.width = width.read(cx).0.map(|laid_out| px(laid_out).into());
			let menu = surface(
				"menu".into(),
				AnchorAlign::Start,
				&sized,
				Interactivity::default(),
				self.items,
				window,
				cx,
			);
			let close = Rc::clone(&change);
			if editable {
				menu.on_click_outside(move |_, window, cx| {
					let on_toggle = down_while_shown.update(cx, |down, _| mem::take(&mut down.0));
					if !on_toggle {
						close(&false, window, cx);
					}
				})
			} else {
				let back = Rc::clone(&close);
				menu.modal()
					.on_click_outside(move |_, window, cx| close(&false, window, cx))
					.on_back(move |_, window, cx| back(&false, window, cx))
			}
		});
		let mut anchor = div().id(self.id).relative().flex().flex_col();
		anchor.style().refine(&self.style);
		anchor
			.merged(self.interactivity)
			.on_layout(keep_width(width))
			.child(field)
			.when(!editable, |anchor| {
				anchor.child(toggle(expanded, toggles, window).absolute().inset_0())
			})
			.when(editable && expanded, |anchor| {
				let back = Rc::clone(&change);
				anchor.on_back(move |_, window, cx| back(&false, window, cx))
			})
			.children(menu)
	}
}

/// Has `toggle`, the trailing icon's box of an editable field, keep whether a finger went down on
/// it while the menu was `shown` in `down_while_shown`.
fn keep_down(
	toggle: Stateful<Div>, shown: bool, down_while_shown: &Entity<DownWhileShown>,
) -> Stateful<Div> {
	let pressed = down_while_shown.clone();
	let clicked = down_while_shown.clone();
	toggle
		.on_mouse_down(MouseButton::Left, move |_, _, cx| {
			pressed.update(cx, |down, _| down.0 = shown);
		})
		.on_click(move |_: &ClickEvent, _, cx| {
			clicked.update(cx, |down, _| down.0 = false);
		})
}

/// An element that calls `change` for the menu to be collapsed if it is `expanded` and expanded
/// if not when it is clicked, told to accessibility services as a button that toggles the menu,
/// with whether it is expanded, and disabled if there is no `change`.
fn toggle(expanded: bool, change: Option<&ExpandedChange>, window: &Window) -> Stateful<Div> {
	let strings = window.host_strings();
	let label = strings.toggle_dropdown_menu.clone();
	let state = if expanded {
		strings.menu_expanded.clone()
	} else {
		strings.menu_collapsed.clone()
	};
	let disabled = change.is_none();
	let change = change.map(Rc::clone);
	div()
		.id("toggle")
		.accessibility(move |a| {
			a.role(Role::Button)
				.label(label)
				.state_description(state)
				.disabled(disabled)
		})
		.when_some(change, |toggle, change| {
			toggle.on_click(move |_, window, cx| change(&!expanded, window, cx))
		})
}
