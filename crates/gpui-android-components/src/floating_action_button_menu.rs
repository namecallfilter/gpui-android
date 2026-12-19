// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingActionButtonMenu.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FabMenuBaselineTokens.kt`.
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

//! Material's FAB menu, its items, and the toggleable FAB that opens and closes it.

use std::fmt;

use gpui::android::{
	AccessibleElement, Bound, Corner, DrivenElement, DrivenValue, RippleElement, Settled,
	StyledExt, Timing,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Entity, Hsla, Interactivity, ReadGlobal,
	SharedString, Stateful, StyleRefinement, Task, Window, div, px, relative,
};

use crate::icon_slot::Icon;
use crate::interactive::{ChangeHandler, MergedElement};
use crate::motion::lerped;
use crate::{IconSlot, Theme, TypeStyle, TypeStyleExt, state};

const MENU_PADDING_HORIZONTAL: f32 = 16.;
const BUTTON_PADDING_BOTTOM: f32 = 16.;
const MENU_PADDING_BOTTOM: f32 = 8.;
const ITEM_SPACING: f32 = 4.;
const ITEM_HEIGHT: f32 = 56.;
const ITEM_PADDING: f32 = 24.;
const ITEM_ICON_LABEL_SPACE: f32 = 8.;
const ITEM_ICON_SIZE: f32 = 24.;
const CHECKED_SIZE: f32 = 56.;
const CHECKED_CORNER_RADIUS: f32 = CHECKED_SIZE / 2.;
const CHECKED_ICON_SIZE: f32 = 20.;
const ELEVATION: f32 = 6.;
const ICON_SWAP: f32 = 0.5;

/// Where a FAB menu's items and its button are across it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HorizontalAlignment {
	/// At the left.
	Start,
	/// In the middle.
	Center,
	/// At the right.
	#[default]
	End,
}

impl HorizontalAlignment {
	/// How far across an item this side is, as a fraction of the item's width from its left.
	fn fraction(self) -> f32 {
		match self {
			Self::Start => 0.,
			Self::Center => 0.5,
			Self::End => 1.,
		}
	}

	fn align(self, column: Div) -> Div {
		match self {
			Self::Start => column.items_start(),
			Self::Center => column.items_center(),
			Self::End => column.items_end(),
		}
	}
}

/// FAB Menus should be used in conjunction with a [`ToggleFloatingActionButton`] to provide
/// additional choices to the user after clicking a FAB.
///
/// The menu is its items above its button, typically a [`ToggleFloatingActionButton`] that the app
/// checks while the menu is expanded. While it is expanded the items appear one after another
/// from the bottom, each growing from the side the items are at as it fades in, and they go the
/// same way, from the top, when it is not. A menu that is not expanded shows its button alone, and
/// is as wide as its widest item, which it lays out but does not show, as upstream's is. The
/// menu is laid out where the app puts it, typically at the bottom right of the screen, with no
/// scrim and no handling of back: an app that wants back to close it gives an element around it a
/// back listener while it is expanded.
///
/// The menu keeps how many of its items are shown with [`Window::use_keyed_state`] by its `id`.
#[derive(IntoElement)]
#[must_use]
pub struct FloatingActionButtonMenu {
	id: ElementId,
	expanded: bool,
	button: AnyElement,
	horizontal_alignment: HorizontalAlignment,
	items: Vec<FloatingActionButtonMenuItem>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for FloatingActionButtonMenu {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FloatingActionButtonMenu")
			.field("id", &self.id)
			.field("expanded", &self.expanded)
			.field("horizontal_alignment", &self.horizontal_alignment)
			.field("items", &self.items)
			.finish_non_exhaustive()
	}
}

impl FloatingActionButtonMenu {
	/// A FAB menu whose items are shown while `expanded` is, with `button`, which triggers the
	/// showing and hiding of the items via the `expanded` state, typically a
	/// [`ToggleFloatingActionButton`].
	pub fn new(id: impl Into<ElementId>, expanded: bool, button: impl IntoElement) -> Self {
		Self {
			id: id.into(),
			expanded,
			button: button.into_any_element(),
			horizontal_alignment: HorizontalAlignment::default(),
			items: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The horizontal alignment of the FAB menu items, and of the button.
	pub fn horizontal_alignment(mut self, horizontal_alignment: HorizontalAlignment) -> Self {
		self.horizontal_alignment = horizontal_alignment;
		self
	}

	/// Adds `item` under the items the menu has.
	pub fn item(mut self, item: FloatingActionButtonMenuItem) -> Self {
		self.items.push(item);
		self
	}

	/// Adds `items` under the items the menu has.
	pub fn items(mut self, items: impl IntoIterator<Item = FloatingActionButtonMenuItem>) -> Self {
		self.items.extend(items);
		self
	}
}

impl Styled for FloatingActionButtonMenu {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for FloatingActionButtonMenu {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for FloatingActionButtonMenu {}

impl RenderOnce for FloatingActionButtonMenu {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let look = ItemLook {
			container: scheme.primary_container.into(),
			content: scheme.on_primary_container.into(),
			text: theme.typography.title_medium,
		};
		let timing = theme.motion.slow_effects;
		let count =
			u16::try_from(self.items.len()).expect("a FAB menu has fewer than 65,536 items");
		let target = if self.expanded { count } else { 0 };
		let state = window.use_keyed_state(self.id, cx, |_, cx| Stagger::new(target, cx));
		state.update(cx, |stagger, cx| stagger.go_to(target, timing, cx));
		let Stagger { value, shown, .. } = state.read(cx);
		let alignment = self.horizontal_alignment;
		let items = self.items.into_iter().zip((0..count).rev());
		let column = alignment
			.align(div().flex().flex_col().gap_y(px(ITEM_SPACING)))
			.when(*shown, |column| column.mb(px(MENU_PADDING_BOTTOM)))
			.when(!*shown, |column| column.h(px(0.)).invisible())
			.children(items.map(|(item, from_bottom)| {
				item.render_in(f32::from(from_bottom), alignment, value, &look)
			}));
		let menu = alignment
			.align(div().flex().flex_col())
			.px(px(MENU_PADDING_HORIZONTAL))
			.pb(px(BUTTON_PADDING_BOTTOM))
			.child(column)
			.child(self.button);
		let mut root = div().flex().flex_col();
		root.style().refine(&self.style);
		root.child(menu).merged(self.interactivity)
	}
}

/// How many of a FAB menu's items are shown, which the host moves toward all of them while the
/// menu is expanded and toward none while it is not, and whether the items are shown at all: from
/// when it moves toward any of them until it gets to none.
struct Stagger {
	value: Entity<DrivenValue>,
	target: u16,
	shown: bool,
	/// Hides the items once a move to none gets there. A later move drops it, which stops it.
	hides: Option<Task<()>>,
}

impl Stagger {
	fn new(target: u16, cx: &mut Context<Self>) -> Self {
		Self {
			value: cx.new(|cx| DrivenValue::free(f32::from(target), cx)),
			target,
			shown: target > 0,
			hides: None,
		}
	}

	/// Has the host move the value to `target` with `timing`, unless it is moving there.
	fn go_to(&mut self, target: u16, timing: Timing, cx: &mut Context<Self>) {
		if target == self.target {
			return;
		}
		self.target = target;
		self.shown |= target > 0;
		let settled = self.value.update(cx, |value, cx| {
			value.animate_to(f32::from(target), timing, cx)
		});
		self.hides = (target == 0).then(|| {
			cx.spawn(async move |stagger, cx| {
				if let Settled::Completed(_) = settled.await {
					// The menu is gone once its view is, and with it what it would hide.
					let _gone = stagger.update(cx, |stagger, cx| {
						stagger.shown = false;
						cx.notify();
					});
				}
			})
		});
	}
}

struct ItemLook {
	container: Hsla,
	content: Hsla,
	text: TypeStyle,
}

/// FAB Menu Items should be used within a [`FloatingActionButtonMenu`] to provide additional
/// choices to the user after clicking a FAB.
///
/// An item is its icon and its text in a fully rounded container in the theme's primary container
/// color, at least 56 dp wide and tall. Accessibility services read its text, and offer to click
/// it once it is given [`on_click`](Self::on_click).
#[must_use]
pub struct FloatingActionButtonMenuItem {
	id: ElementId,
	text: SharedString,
	icon: Icon,
	on_click: Option<ClickHandler>,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for FloatingActionButtonMenuItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FloatingActionButtonMenuItem")
			.field("id", &self.id)
			.field("text", &self.text)
			.finish_non_exhaustive()
	}
}

impl FloatingActionButtonMenuItem {
	/// An item with `text`, the label displayed inside it, and `icon`, which the item sizes and
	/// colors. Its `id` tells it apart from the menu's other items, which keeps its views as items
	/// are added or removed around it.
	pub fn new(
		id: impl Into<ElementId>, text: impl Into<SharedString>, icon: impl Into<IconSlot>,
	) -> Self {
		Self {
			id: id.into(),
			text: text.into(),
			icon: Icon::new(icon),
			on_click: None,
		}
	}

	/// Called when this FAB Menu Item is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// The item, shown while the menu's `stagger` is a whole item past `from_bottom`, the number of
	/// items under it, and hidden while it is at it.
	///
	/// Its container is cut to a box that grows from the side the items are at: a clip that moves
	/// toward that side as the item hides, with the container in it moving back as far, and the
	/// content in the container moving so that it stays where it is.
	fn render_in(
		self, from_bottom: f32, alignment: HorizontalAlignment, stagger: &Entity<DrivenValue>,
		look: &ItemLook,
	) -> Stateful<Div> {
		let shown = from_bottom + 1.;
		let hidden_by = |fraction: f32| {
			Bound::translate_x([(from_bottom, relative(fraction)), (shown, relative(0.))])
		};
		let side = alignment.fraction();
		let content = div()
			.flex()
			.items_center()
			.justify_center()
			.gap_x(px(ITEM_ICON_LABEL_SPACE))
			.min_w(px(ITEM_HEIGHT))
			.min_h(px(ITEM_HEIGHT))
			.px(px(ITEM_PADDING))
			.text_color(look.content)
			.type_style(look.text)
			.bind(stagger, hidden_by(1. - side))
			.child(self.icon.flex_none().size(px(ITEM_ICON_SIZE)))
			.child(self.text);
		let container = div()
			.id("pill")
			.flex()
			.rounded_full()
			.overflow_hidden()
			.bg(look.container)
			.ripple(state::ripple(look.content))
			.when_some(self.on_click, |container, on_click| {
				container.on_click(on_click)
			})
			.bind(stagger, hidden_by(-1.))
			.child(content);
		div()
			.id(self.id)
			.flex()
			.rounded_full()
			.overflow_hidden()
			.bind(stagger, Bound::opacity([(from_bottom, 0.), (shown, 1.)]))
			.bind(stagger, hidden_by(side))
			.child(container)
	}
}

#[derive(Debug, Clone, Copy)]
enum ToggleSize {
	Baseline,
	Medium,
	Large,
}

impl ToggleSize {
	fn container(self) -> f32 {
		match self {
			Self::Baseline => 56.,
			Self::Medium => 80.,
			Self::Large => 96.,
		}
	}

	fn corner_radius(self) -> f32 {
		match self {
			Self::Baseline => 16.,
			Self::Medium => 20.,
			Self::Large => 28.,
		}
	}

	fn icon(self) -> f32 {
		match self {
			Self::Baseline => 24.,
			Self::Medium => 28.,
			Self::Large => 36.,
		}
	}
}

/// Toggleable FAB supports animating its container size, corner radius, and color when it is
/// toggled, and should be used in conjunction with a [`FloatingActionButtonMenu`] to provide
/// additional choices to the user after clicking the FAB.
///
/// [`new`](Self::new), [`medium`](Self::medium) and [`large`](Self::large) make one that is 56,
/// 80 or 96 dp square while it is not checked.
///
/// While it is checked, its container is 56 dp square, fully rounded and in the theme's primary
/// color, and its icon the checked icon, 20 dp square and in the color on primary. While it is not,
/// its container is in the primary container color, with corners of 16, 20 or 28 dp, and its icon
/// is the other icon, in the color on primary container. It moves from one to the other with the
/// theme's fast spatial motion, its icon's size and color all the way and the icon itself halfway,
/// at the top right of a box of its unchecked size, so that it shrinks toward that corner as it is
/// checked. It keeps how far it is checked with [`Window::use_keyed_state`] by its `id`. The style
/// that the app gives it is that box's.
///
/// An accessibility service reads its label, and is told whether it is checked.
#[derive(IntoElement)]
#[must_use]
pub struct ToggleFloatingActionButton {
	id: ElementId,
	size: ToggleSize,
	label: SharedString,
	checked: bool,
	icon: Icon,
	checked_icon: Icon,
	on_change: Option<ChangeHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ToggleFloatingActionButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ToggleFloatingActionButton")
			.field("id", &self.id)
			.field("size", &self.size)
			.field("label", &self.label)
			.field("checked", &self.checked)
			.finish_non_exhaustive()
	}
}

impl ToggleFloatingActionButton {
	/// A toggleable FAB 56 dp square, checked if `checked` is, which accessibility services read
	/// as `label`, and which shows `icon` while it is not checked and `checked_icon` while it is.
	pub fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool,
		icon: impl Into<IconSlot>, checked_icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, ToggleSize::Baseline, label, checked, icon, checked_icon)
	}

	/// A toggleable FAB as [`new`](Self::new) makes, 80 dp square while it is not checked.
	pub fn medium(
		id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool,
		icon: impl Into<IconSlot>, checked_icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, ToggleSize::Medium, label, checked, icon, checked_icon)
	}

	/// A toggleable FAB as [`new`](Self::new) makes, 96 dp square while it is not checked.
	pub fn large(
		id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool,
		icon: impl Into<IconSlot>, checked_icon: impl Into<IconSlot>,
	) -> Self {
		Self::sized(id, ToggleSize::Large, label, checked, icon, checked_icon)
	}

	fn sized(
		id: impl Into<ElementId>, size: ToggleSize, label: impl Into<SharedString>, checked: bool,
		icon: impl Into<IconSlot>, checked_icon: impl Into<IconSlot>,
	) -> Self {
		Self {
			id: id.into(),
			size,
			label: label.into(),
			checked,
			icon: Icon::new(icon),
			checked_icon: Icon::new(checked_icon),
			on_change: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called with the state the FAB is to have when it is clicked. Without it, the FAB takes no
	/// clicks.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}
}

impl Styled for ToggleFloatingActionButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ToggleFloatingActionButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ToggleFloatingActionButton {}

impl RenderOnce for ToggleFloatingActionButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let timing = theme.motion.fast_spatial;
		let checked = self.checked;
		let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| Toggle::new(checked, cx));
		state.update(cx, |toggle, cx| toggle.check(checked, timing, cx));
		let progress = &state.read(cx).progress;
		let size = self.size.container();
		let radius = self.size.corner_radius();
		let corner = |corner| Bound::corner_radius(corner, lerped(radius, CHECKED_CORNER_RADIUS));
		let icon_size = lerped(self.size.icon(), CHECKED_ICON_SIZE);
		let swapped = ICON_SWAP.next_up();
		let icon = |mut icon: Icon, opacity: [(f32, f32); 2]| {
			// Upstream's `animateIcon` tints the icon over any color of its own.
			icon.text_style().color = None;
			icon.absolute()
				.size_full()
				.bind(
					progress,
					Bound::text_color([(0., scheme.on_primary_container), (1., scheme.on_primary)]),
				)
				.bind(progress, Bound::opacity(opacity))
		};
		let icons = div()
			.relative()
			.flex_none()
			.bind(progress, Bound::width(icon_size))
			.bind(progress, Bound::height(icon_size))
			.child(icon(self.icon, [(ICON_SWAP, 1.), (swapped, 0.)]))
			.child(icon(self.checked_icon, [(ICON_SWAP, 0.), (swapped, 1.)]));
		let container_size = lerped(size, CHECKED_SIZE);
		let container = div()
			.id(self.id)
			.flex()
			.flex_none()
			.items_center()
			.justify_center()
			.elevation(px(ELEVATION))
			.ripple(state::ripple(scheme.on_primary_container.into()))
			.accessibility(|a| a.label(self.label).checked(checked))
			.when_some(self.on_change, |container, on_change| {
				container.on_click(move |_, window, cx| on_change(&!checked, window, cx))
			})
			.bind(
				progress,
				Bound::background([(0., scheme.primary_container), (1., scheme.primary)]),
			)
			.bind(progress, corner(Corner::TopLeft))
			.bind(progress, corner(Corner::TopRight))
			.bind(progress, corner(Corner::BottomRight))
			.bind(progress, corner(Corner::BottomLeft))
			.bind(progress, Bound::width(container_size))
			.bind(progress, Bound::height(container_size))
			.child(icons)
			.merged(self.interactivity);
		let mut root = div()
			.flex()
			.flex_none()
			.justify_end()
			.items_start()
			.size(px(size))
			.child(container);
		root.style().refine(&self.style);
		root
	}
}

/// How far a toggleable FAB is checked, which the host moves toward 1 while it is checked and
/// toward 0 while it is not.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Toggle {
	progress: Entity<DrivenValue>,
	checked: bool,
}

impl Toggle {
	fn new(checked: bool, cx: &mut Context<Self>) -> Self {
		Self {
			progress: cx.new(|cx| DrivenValue::free(progress(checked), cx)),
			checked,
		}
	}

	/// Has the host move the progress to where `checked` puts it with `timing`, unless it is
	/// moving there.
	fn check(&mut self, checked: bool, timing: Timing, cx: &mut Context<Self>) {
		if checked == self.checked {
			return;
		}
		self.checked = checked;
		self.progress
			.update(cx, |value, cx| {
				value.animate_to(progress(checked), timing, cx)
			})
			.detach();
	}
}

fn progress(checked: bool) -> f32 {
	if checked { 1. } else { 0. }
}
