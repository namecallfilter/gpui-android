// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Menu.kt`, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/AndroidMenu.android.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MenuDefaults.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MenuTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/StandardMenuTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ListTokens.kt`.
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

//! Material's dropdown menu and its items, and its exposed dropdown menu.

mod exposed;

use std::fmt;
use std::rc::Rc;

pub use exposed::ExposedDropdownMenu;
use gpui::android::{
	AccessibleElement, AnchorAlign, AnchorSide, Animated, BackHandlingElement, Overlay,
	RippleElement, Role, StyledExt, TransitionElement, WindowExt, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, ElementId, Hsla, Interactivity, ReadGlobal, Rgba, SharedString,
	StyleRefinement, Window, div, px,
};

use crate::dialog::DismissHandler;
use crate::icon_slot::Icon;
use crate::interactive::MergedElement;
use crate::{DismissRequest, IconSlot, Theme, TypeStyleExt, state};

const VERTICAL_PADDING: f32 = 8.;
const VERTICAL_MARGIN: f32 = 48.;
const ELEVATION: f32 = 3.;
const CLOSED_SCALE: f32 = 0.8;
const ITEM_MIN_WIDTH: f32 = 112.;
const ITEM_MAX_WIDTH: f32 = 280.;
const ITEM_MIN_HEIGHT: f32 = 48.;
const ITEM_PADDING: f32 = 12.;
const ICON_SIZE: f32 = 24.;
const DISABLED_CONTENT_OPACITY: f32 = 0.38;

/// [Material Design dropdown menu](https://m3.material.io/components/menus/overview).
///
/// Menus display a list of choices on a temporary surface. They appear when users interact with a
/// button, action, or other control.
///
/// A dropdown menu uses the position of the element it is declared in, its anchor, to position
/// itself on screen. Commonly a menu is declared in a div with a sibling, such as a button, that
/// opens it, so the div around the button is the anchor. A menu by itself does not take up any
/// space in the layout, as it is shown in a layer above the window's content.
///
/// The menu's children are typically [`DropdownMenuItem`]s, as well as custom content. Using
/// `DropdownMenuItem`s results in a menu that matches the Material specification for menus. The
/// children are in a column that scrolls, as wide as the widest of them, and as tall as them and no
/// taller than the window's safe area above the keyboard.
///
/// The menu changes its position depending on the available space, always trying to be fully
/// visible. First it tries to line its start up with the start of its anchor, or its end with the
/// end of its anchor if it is [aligned](Self::align) so, then the other way, and then to go
/// against the edge of the window. Vertically, it tries to
/// put its top against the bottom of its anchor, then its bottom against the top of its anchor,
/// then its middle on the top of its anchor, and then to go against the edge of the window, 48 dp
/// inside the window's safe area and above the keyboard.
///
/// The menu is shown while it is rendered, and takes all input while it is: a touch outside it or
/// the system's back asks the app to dismiss it, and the app does so by no longer rendering it. It
/// takes input focus from the element that has it, and gives it back when it goes. It grows from
/// 80% of its size and fades in as it appears, and shrinks and fades out as it goes, about the
/// point of it that faces its anchor. A touch while it shrinks goes to what is beneath it. Each time
/// it is shown, its column is scrolled to the top. Accessibility services see only the menu while it is shown.
///
/// The style that the app gives the menu is that of its surface, around the column.
#[derive(IntoElement)]
#[must_use]
pub struct DropdownMenu {
	id: ElementId,
	on_dismiss_request: DismissHandler,
	align: AnchorAlign,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for DropdownMenu {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DropdownMenu")
			.field("id", &self.id)
			.field("align", &self.align)
			.finish_non_exhaustive()
	}
}

impl DropdownMenu {
	/// A menu of the children that it is given, which calls `on_dismiss_request` when the user
	/// tries to dismiss it by clicking outside or pressing the back button. Its `id` keeps where
	/// its column is scrolled to while it is shown.
	pub fn new(
		id: impl Into<ElementId>,
		on_dismiss_request: impl Fn(&DismissRequest, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			id: id.into(),
			on_dismiss_request: Rc::new(on_dismiss_request),
			align: AnchorAlign::Start,
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// How the menu lines up with its anchor below or above it: by their starts, the default,
	/// their middles or their ends, such as under a trigger at the end of a bar.
	pub fn align(mut self, align: AnchorAlign) -> Self {
		self.align = align;
		self
	}
}

impl ParentElement for DropdownMenu {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for DropdownMenu {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for DropdownMenu {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for DropdownMenu {}

impl RenderOnce for DropdownMenu {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let on_click_outside = Rc::clone(&self.on_dismiss_request);
		let on_back = self.on_dismiss_request;
		surface(
			self.id,
			self.align,
			&self.style,
			self.interactivity,
			self.children,
			window,
			cx,
		)
		.modal()
		.on_click_outside(move |_, window, cx| {
			on_click_outside(&DismissRequest::ClickOutside, window, cx);
		})
		.on_back(move |_, window, cx| on_back(&DismissRequest::Back, window, cx))
	}
}

/// The overlay of a menu of `children`, placed against the element it is declared in and lined
/// up with it by `align`, and its surface, as wide as the widest child, with `style`, with the
/// children in a column that scrolls, whose `id` keeps where it is scrolled to while it is shown.
fn surface(
	id: ElementId, align: AnchorAlign, style: &StyleRefinement, app: Interactivity,
	children: Vec<AnyElement>, window: &Window, cx: &App,
) -> Overlay {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let safe_area = window.safe_area_insets();
	// Compose measures a popup at most the height of the window's visible display frame, which
	// leaves out the bars and the keyboard.
	let room = window.viewport_size().height
		- safe_area.top
		- safe_area.bottom.max(window.keyboard_inset());
	let mut surface = div()
		.flex()
		.flex_col()
		.max_h(room)
		.py(px(VERTICAL_PADDING))
		.rounded(theme.shapes.extra_small)
		.bg(scheme.surface_container)
		.elevation(px(ELEVATION))
		.child(
			div()
				.id(id)
				.flex()
				.flex_col()
				.overflow_y_scroll()
				.children(children),
		);
	surface.style().refine(style);
	surface.interactivity().merge(app);
	overlay()
		.anchor(AnchorSide::Bottom, align)
		.edge_margin(px(0.), px(VERTICAL_MARGIN))
		.flex()
		.flex_col()
		.items_start()
		.transition(Animated::Scale, theme.motion.fast_spatial)
		.transition(Animated::Opacity, theme.motion.fast_effects)
		.entrance(|style| style.scale(CLOSED_SCALE).opacity(0.))
		.exit(|style| style.scale(CLOSED_SCALE).opacity(0.))
		.child(surface)
}

/// [Material Design dropdown menu](https://m3.material.io/components/menus/overview) item.
///
/// Menus display a list of choices on a temporary surface. They appear when users interact with a
/// button, action, or other control.
///
/// An item is its text, in the theme's `label_large`, between optional leading and trailing
/// icons, which the item sizes and colors. It is at least 112 and at most 280 dp wide, and at
/// least 48 dp tall, and stretches across the menu. Its text wraps where it is too long for that.
/// It is pressed with a ripple, and accessibility services read its text and offer to click it,
/// once it is given [`on_click`](Self::on_click). An item given [`selected`](Self::selected) is
/// one of a choice, as a sort order is. The style that the app gives the item is its own.
#[derive(IntoElement)]
#[must_use]
pub struct DropdownMenuItem {
	id: ElementId,
	text: SharedString,
	leading_icon: Option<Icon>,
	trailing_icon: Option<Icon>,
	on_click: Option<ClickHandler>,
	disabled: bool,
	selected: Option<bool>,
	stretches: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for DropdownMenuItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DropdownMenuItem")
			.field("id", &self.id)
			.field("text", &self.text)
			.field("leading_icon", &self.leading_icon)
			.field("trailing_icon", &self.trailing_icon)
			.field("disabled", &self.disabled)
			.field("selected", &self.selected)
			.finish_non_exhaustive()
	}
}

impl DropdownMenuItem {
	/// An item with `text`, the text of the menu item. Its `id` tells it apart from the menu's
	/// other items.
	pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
		Self {
			id: id.into(),
			text: text.into(),
			leading_icon: None,
			trailing_icon: None,
			on_click: None,
			disabled: false,
			selected: None,
			stretches: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when this menu item is clicked.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// The icon displayed at the beginning of the item's text.
	pub fn leading_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.leading_icon = Some(Icon::new(icon));
		self
	}

	/// The icon displayed at the end of the item's text.
	pub fn trailing_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.trailing_icon = Some(Icon::new(icon));
		self
	}

	/// Whether this menu item does nothing for now. A disabled item does not respond to user
	/// input, and it appears visually disabled and disabled to accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// Whether this item is the one chosen of the menu's items given this. A selected item is on
	/// the theme's tertiary container color, its text and icons in the color on that, and
	/// accessibility services are told that each item given this is a radio button, selected or
	/// not, as Compose's selectable item is.
	pub fn selected(mut self, selected: bool) -> Self {
		self.selected = Some(selected);
		self
	}

	/// The item stretched across a menu wider than its greatest width, as Compose's item fills an
	/// exposed dropdown menu as wide as its field.
	fn stretched(mut self) -> Self {
		self.stretches = true;
		self
	}
}

impl Styled for DropdownMenuItem {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for DropdownMenuItem {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for DropdownMenuItem {}

impl RenderOnce for DropdownMenuItem {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let (container, content, icon_content) = if self.selected == Some(true) {
			let content = scheme.on_tertiary_container;
			(Some(scheme.tertiary_container), content, content)
		} else {
			(None, scheme.on_surface, scheme.on_surface_variant)
		};
		let (container, text_color, icon_color) = if self.disabled {
			let dim = |color: Rgba| Hsla::from(color).alpha(DISABLED_CONTENT_OPACITY);
			(container.map(dim), dim(content), dim(content))
		} else {
			(
				container.map(Hsla::from),
				content.into(),
				icon_content.into(),
			)
		};
		let icon = |icon: Icon| icon.flex_none().size(px(ICON_SIZE)).text_color(icon_color);
		let leading = self.leading_icon.is_some();
		let trailing = self.trailing_icon.is_some();
		let mut item = div()
			.id(self.id)
			.flex()
			.items_center()
			.min_w(px(ITEM_MIN_WIDTH))
			.when(!self.stretches, |item| item.max_w(px(ITEM_MAX_WIDTH)))
			.min_h(px(ITEM_MIN_HEIGHT))
			.px(px(ITEM_PADDING))
			.type_style(theme.typography.label_large)
			.when_some(container, Styled::bg)
			.accessibility(|a| {
				let a = a.disabled(self.disabled);
				match self.selected {
					Some(selected) => a.role(Role::RadioButton).selected(selected),
					None => a,
				}
			})
			.when_some(
				self.on_click.filter(|_| !self.disabled),
				|item, on_click| {
					item.ripple(state::ripple(content.into()))
						.on_click(on_click)
				},
			)
			.when_some(self.leading_icon, |item, leading| item.child(icon(leading)))
			.child(
				div()
					.flex_1()
					.min_w(px(0.))
					.when(leading, |text| text.pl(px(ITEM_PADDING)))
					.when(trailing, |text| text.pr(px(ITEM_PADDING)))
					.text_color(text_color)
					.child(self.text),
			)
			.when_some(self.trailing_icon, |item, trailing| {
				item.child(icon(trailing))
			});
		item.style().refine(&self.style);
		item.merged(self.interactivity)
	}
}
