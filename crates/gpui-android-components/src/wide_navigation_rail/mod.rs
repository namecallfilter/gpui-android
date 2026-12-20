// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WideNavigationRail.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationItem.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailCollapsedTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailExpandedTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailBaselineItemTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailVerticalItemTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailHorizontalItemTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationRailColorTokens.kt`.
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

//! Material's wide navigation rail.

mod modal;
mod moves;

use std::{fmt, mem};

use gpui::android::{
	Accessibility, AccessibleElement, Animated, DrivenElement, MeasuredElement, SafeAreaElement,
	Sides, Timing, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, Hsla, Interactivity,
	JustifyContent, Pixels, ReadGlobal, SharedString, Stateful, StyleRefinement, Window, div, px,
};

pub use self::modal::ModalWideNavigationRail;
use self::moves::{ItemMoves, Labels, Moves, RailMoves};
use crate::expansion::Expansion;
use crate::icon_slot::Icon;
use crate::interactive::MergedElement;
use crate::navigation_item::{self, Grows, ICON_SIZE, NavigationItem, Parts};
use crate::{Badge, ColorScheme, IconSlot, Theme, TypeStyle, TypeStyleExt, state};

const COLLAPSED_WIDTH: f32 = 96.;
const EXPANDED_MIN_WIDTH: f32 = 220.;
const EXPANDED_MAX_WIDTH: f32 = 360.;
const TOP_SPACE: f32 = 44.;
const HEADER_SPACE: f32 = 40.;
const COLLAPSED_ITEM_SPACE: f32 = 4.;
const ITEM_SIDE_SPACE: f32 = 20.;
const COLLAPSED_ITEM_MIN_HEIGHT: f32 = 64.;
const EXPANDED_ITEM_MIN_HEIGHT: f32 = 48.;
const INDICATOR_SIDE_SPACE: f32 = 16.;
const COLLAPSED_INDICATOR_VERTICAL_SPACE: f32 = 4.;
const EXPANDED_INDICATOR_VERTICAL_SPACE: f32 = 16.;
const INDICATOR_TO_LABEL: f32 = 4.;
const ICON_TO_LABEL: f32 = 8.;

/// [Material Design wide navigation rail](https://m3.material.io/components/navigation-rail/overview).
///
/// Wide navigation rails provide access to primary destinations in apps when using tablet and
/// desktop screens.
///
/// The rail is collapsed unless it is made [`expanded`](Self::expanded). A collapsed rail is 96 dp
/// wide, with each item's icon above its label. An expanded rail has each item's icon before its
/// label, and is as wide as its widest item and 20 dp, or as its header, from 220 dp to 360 dp, each
/// no wider than the window.
/// When the app expands or collapses it, the rail's width, its items and their indicators move to
/// their new places with the theme's `default_spatial`, and each label fades out and in again
/// beside or under its icon.
///
/// The rail is on the theme's surface color, as tall as its parent, and padded at its top, its
/// bottom and its left by the window's safe area. A [`header`](Self::header), such as a menu
/// button or a floating action button, is at its top, 44 dp down, and the items are 40 dp below
/// it, arranged in the rest of the rail as the [`arrangement`](Self::arrangement) says.
///
/// The rail lays its items out itself, so it takes them with [`item`](Self::item) and
/// [`items`](Self::items) rather than as children. It keeps how far it has moved with
/// [`Window::use_keyed_state`] by its `id`, and each item keeps the size of its label by the
/// item's id inside the rail's, so that two rails keep theirs apart. The style that the app gives
/// the rail is its own.
#[derive(IntoElement)]
#[must_use]
pub struct WideNavigationRail {
	id: ElementId,
	expanded: bool,
	header: Option<AnyElement>,
	arrangement: VerticalArrangement,
	items: Vec<WideNavigationRailItem>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

/// Where a [`WideNavigationRail`]'s items are in the height they have, as Compose's
/// `Arrangement.Vertical` places them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VerticalArrangement {
	/// At the top, under the header.
	#[default]
	Top,
	/// In the middle of the rail, whatever its header.
	Center,
	/// At the bottom.
	Bottom,
	/// The first at the top and the last at the bottom, with equal space between them.
	SpaceBetween,
	/// With equal space around each.
	SpaceAround,
	/// With equal space between them and before the first and after the last.
	SpaceEvenly,
}

impl fmt::Debug for WideNavigationRail {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("WideNavigationRail")
			.field("id", &self.id)
			.field("expanded", &self.expanded)
			.field("arrangement", &self.arrangement)
			.field("items", &self.items)
			.finish_non_exhaustive()
	}
}

impl WideNavigationRail {
	/// A collapsed rail with no header and no items.
	pub fn new(id: impl Into<ElementId>) -> Self {
		Self {
			id: id.into(),
			expanded: false,
			header: None,
			arrangement: VerticalArrangement::Top,
			items: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Whether the rail is expanded.
	pub fn expanded(mut self, expanded: bool) -> Self {
		self.expanded = expanded;
		self
	}

	/// Shows `header` at the top of the rail, above its items.
	pub fn header(mut self, header: impl IntoElement) -> Self {
		self.header = Some(header.into_any_element());
		self
	}

	/// Where the items are in the height they have.
	pub fn arrangement(mut self, arrangement: VerticalArrangement) -> Self {
		self.arrangement = arrangement;
		self
	}

	/// Puts `item` at the end of the rail.
	pub fn item(mut self, item: WideNavigationRailItem) -> Self {
		self.items.push(item);
		self
	}

	/// Puts `items` at the end of the rail, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = WideNavigationRailItem>) -> Self {
		self.items.extend(items);
		self
	}

	/// The rail on no surface: its header and items, padded by the window's safe area. While
	/// `expansion` moves it, it is laid out at each step of its motion, and without one it is laid
	/// out at rest. Its header is `header_top` below where it would be.
	fn laid_out(
		self, expansion: Option<&Entity<Expansion>>, header_top: Option<Pixels>,
		window: &mut Window, cx: &mut App,
	) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let under = theme.typography.label_medium;
		let beside = theme.typography.label_large;
		let spatial = theme.motion.default_spatial;
		let effects = theme.motion.default_effects;
		let widths = ExpandedWidths::in_window(f32::from(window.viewport_size().width));
		let look = Look {
			scheme: &scheme,
			under,
			beside,
			ripple: state::ripple(scheme.on_surface.into()),
			spatial,
			effects,
			beside_room: widths.beside_label(),
		};
		// The rail keeps the sizes of its labels and its header by its id, so that a modal rail's
		// two rails share them.
		let (measured, header_width): (Vec<(WideNavigationRailItem, Entity<LabelSizes>)>, _) =
			window.with_id(self.id, |window| {
				let header_width = window.use_keyed_state("header", cx, |_, _| HeaderWidth(None));
				let measured = self
					.items
					.into_iter()
					.map(|item| {
						let sizes = window.use_keyed_state(item.item.id.clone(), cx, |_, _| {
							LabelSizes::default()
						});
						(item, sizes)
					})
					.collect();
				(measured, header_width)
			});
		let labels: Option<Vec<Labels>> = measured
			.iter()
			.map(|(_, sizes)| sizes.read(cx).measured())
			.collect();
		let header_measured = if self.header.is_some() {
			header_width.read(cx).0
		} else {
			Some(0.)
		};
		let sizes = labels.zip(header_measured);
		let moves = expansion.and_then(|expansion| {
			// The rail moves by the sizes of its labels and its header, and goes where it is going
			// at once while the host has not laid all of them out.
			expansion.update(cx, |expansion, cx| {
				if sizes.is_some() {
					expansion.go_to(self.expanded, [spatial], cx);
				} else {
					expansion.jump_to(self.expanded, cx);
				}
			});
			sizes.and_then(|(labels, header_width)| {
				Moves::of(expansion.read(cx), labels, header_width, widths)
			})
		});
		let layout = match &moves {
			Some(moves) => Layout::Moving(moves),
			None if self.expanded => Layout::Expanded,
			None => Layout::Collapsed,
		};
		let items = measured
			.into_iter()
			.enumerate()
			.map(|(index, (item, sizes))| item.drawn(&look, layout, index, &sizes));
		let centered = self.arrangement == VerticalArrangement::Center;
		let header = self
			.header
			.map(|header| header_in(header, centered, header_top, header_width));
		let rail = div()
			.flex()
			.flex_col()
			.h_full()
			.when(!centered, |rail| rail.pt(px(TOP_SPACE)));
		let rail = match layout {
			Layout::Collapsed => rail.w(px(COLLAPSED_WIDTH)),
			Layout::Expanded => rail.min_w(px(widths.least)).max_w(px(widths.greatest)),
			Layout::Moving(moves) => rail.bind(&moves.value, moves.rail.width()),
		};
		div()
			.flex()
			.h_full()
			.safe_area_padding_at(Sides::TOP | Sides::BOTTOM | Sides::LEFT)
			.child(
				rail.children(header)
					.child(items_column(self.arrangement, layout).children(items)),
			)
	}
}

impl Styled for WideNavigationRail {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for WideNavigationRail {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for WideNavigationRail {}

impl RenderOnce for WideNavigationRail {
	fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let style = mem::take(&mut self.style);
		let interactivity = mem::take(&mut self.interactivity);
		let expansion = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
			Expansion::new(self.expanded, cx)
		});
		let surface = Theme::global(cx).colors.scheme(window).surface;
		let mut rail = self
			.laid_out(Some(&expansion), None, window, cx)
			.bg(surface);
		rail.style().refine(&style);
		rail.merged(interactivity)
	}
}

/// The header in the box that places it at the top of a rail, which is `centered` or not, and
/// `top` further down if that is given, telling `width` how wide it is laid out.
fn header_in(
	header: AnyElement, centered: bool, top: Option<Pixels>, width: Entity<HeaderWidth>,
) -> Div {
	let measured = div()
		.id("header")
		.when_some(top, Styled::pt)
		.on_layout(move |bounds, _, cx| {
			let laid_out = Some(f32::from(bounds.size.width));
			width.update(cx, |width, cx| {
				if width.0 != laid_out {
					width.0 = laid_out;
					cx.notify();
				}
			});
		})
		.child(header);
	let placed = div().flex().flex_col().items_start();
	// A centered rail's items are in the middle of all of it, as if there were no header, which
	// still widens an expanded rail.
	if centered {
		placed.h(px(0.)).child(measured.mt(px(TOP_SPACE)))
	} else {
		placed.pb(px(HEADER_SPACE)).child(measured)
	}
}

/// The selectable group that a rail laid out as `layout` has its items in, which places them as
/// `arrangement` says.
fn items_column(arrangement: VerticalArrangement, layout: Layout<'_>) -> Div {
	let mut column = div()
		.flex()
		.flex_col()
		.flex_1()
		.accessibility(Accessibility::selectable_group);
	column.style().justify_content = Some(match arrangement {
		VerticalArrangement::Top => JustifyContent::FlexStart,
		VerticalArrangement::Center => JustifyContent::Center,
		VerticalArrangement::Bottom => JustifyContent::FlexEnd,
		VerticalArrangement::SpaceBetween => JustifyContent::SpaceBetween,
		VerticalArrangement::SpaceAround => JustifyContent::SpaceAround,
		VerticalArrangement::SpaceEvenly => JustifyContent::SpaceEvenly,
	});
	match layout {
		Layout::Collapsed => column.gap_y(px(COLLAPSED_ITEM_SPACE)),
		Layout::Expanded => column.items_start(),
		Layout::Moving(moves) => column
			.items_start()
			.bind(&moves.value, RailMoves::item_space()),
	}
}

/// An item of a [`WideNavigationRail`]: an icon in an indicator, and a label under it while the
/// rail is collapsed and beside it while it is expanded.
///
/// The indicator of a selected item is a pill in the theme's secondary container color behind the
/// icon, or behind the icon and label while the rail is expanded. It grows from its start and fades
/// in when the item is selected, and shrinks and fades out when it is not, with the theme's
/// `default_spatial`. A press anywhere on the item ripples in the indicator's pill. The icon's color
/// changes at once when the item is selected or not, and the label's with the theme's
/// `default_effects`.
///
/// An accessibility service is told an item is a tab, whether it is selected and whether it is
/// disabled, and reads it with its label.
#[must_use]
pub struct WideNavigationRailItem {
	item: NavigationItem,
}

impl fmt::Debug for WideNavigationRailItem {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("WideNavigationRailItem")
			.field("item", &self.item)
			.finish()
	}
}

impl WideNavigationRailItem {
	/// An item that shows `icon`, 24 dp square, with `label`, and is `selected` or not.
	pub fn new(
		id: impl Into<ElementId>, label: impl Into<SharedString>, icon: impl Into<IconSlot>,
		selected: bool,
	) -> Self {
		Self {
			item: NavigationItem::new(id, label, Icon::new(icon), selected),
		}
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

	/// What the item draws in a rail laid out as `layout`, as the item at `index`, telling `sizes`
	/// how big its labels are laid out.
	fn drawn(
		self, look: &Look<'_>, layout: Layout<'_>, index: usize, sizes: &Entity<LabelSizes>,
	) -> Stateful<Div> {
		let beside = match layout {
			Layout::Collapsed => false,
			Layout::Expanded => true,
			Layout::Moving(moves) => moves.expanding,
		};
		let colors = self.item.colors(look.scheme, beside);
		let indicator = self.item.indicator(look.scheme, look.spatial, Grows::Start);
		let Parts {
			root,
			label,
			icon,
			interactive,
		} = self.item.into_parts(colors.icon);
		let labels =
			|id: &'static str,
			 style: TypeStyle,
			 set: fn(&mut LabelSizes, (f32, f32), &mut Context<LabelSizes>)| {
				let sizes = sizes.clone();
				div()
					.id(id)
					.type_style(style)
					.text_color(colors.label)
					.transition(Animated::TextColor, look.effects)
					.on_layout(move |bounds, _, cx| {
						let size = (f32::from(bounds.size.width), f32::from(bounds.size.height));
						sizes.update(cx, |sizes, cx| set(sizes, size, cx));
					})
					.child(label.clone())
			};
		let under = labels("under", look.under, LabelSizes::set_under)
			.w(px(COLLAPSED_WIDTH))
			.text_center();
		let next_to =
			labels("beside", look.beside, LabelSizes::set_beside).max_w(px(look.beside_room));
		let parts = Placed::new(layout, index, look.beside_room);
		root.map(|root| parts.root(root)).child(
			parts
				.content
				.child(indicator_place(layout, index).child(indicator))
				.child(parts.icon.child(icon))
				.child(parts.under.child(under))
				.child(parts.beside.child(next_to))
				.when(interactive, |content| {
					content.child(
						indicator_place(layout, index).child(navigation_item::ripple(look.ripple)),
					)
				}),
		)
	}
}

/// The boxes that place an item's parts in a rail laid out one way. Each label is in a box of its
/// own, so it stays where it is in its box and the host tells the app of its frame only when its
/// size changes.
struct Placed<'a> {
	layout: Layout<'a>,
	index: usize,
	content: Div,
	icon: Div,
	under: Div,
	beside: Div,
}

impl<'a> Placed<'a> {
	fn new(layout: Layout<'a>, index: usize, beside_room: f32) -> Self {
		let hidden = |label: Div| {
			label
				.absolute()
				.invisible()
				.accessibility(Accessibility::hidden)
		};
		// Out of an expanded rail's row, the label beside the icon has as much room as in it, so that
		// the host lays it out, and tells its size, the same in each layout.
		let roomy = |label: Div| label.flex().w(px(beside_room));
		match layout {
			Layout::Collapsed => Self {
				layout,
				index,
				content: div()
					.relative()
					.flex()
					.flex_col()
					.items_center()
					.w(px(COLLAPSED_WIDTH)),
				icon: div().my(px(COLLAPSED_INDICATOR_VERTICAL_SPACE)),
				under: div().mt(px(INDICATOR_TO_LABEL)),
				beside: hidden(roomy(div())),
			},
			Layout::Expanded => Self {
				layout,
				index,
				content: div()
					.relative()
					.flex()
					.items_center()
					.pl(px(ITEM_SIDE_SPACE + INDICATOR_SIDE_SPACE))
					.pr(px(INDICATOR_SIDE_SPACE))
					.py(px(EXPANDED_INDICATOR_VERTICAL_SPACE)),
				icon: div(),
				under: hidden(div()),
				beside: div().ml(px(ICON_TO_LABEL)),
			},
			Layout::Moving(moves) => {
				let item = &moves.items[index];
				let value = &moves.value;
				let at_top_left = || div().absolute().top_0().left_0();
				let read = |label: Div, read: bool| {
					label.when(!read, |label| label.accessibility(Accessibility::hidden))
				};
				Self {
					layout,
					index,
					content: at_top_left().bind(value, item.content_top()),
					icon: at_top_left()
						.ml(px(ITEM_SIDE_SPACE + INDICATOR_SIDE_SPACE))
						.bind(value, item.icon_top()),
					under: read(
						at_top_left()
							.bind(value, item.under_top())
							.bind(value, ItemMoves::under_opacity()),
						!moves.expanding,
					),
					beside: read(
						roomy(at_top_left())
							.bind(value, item.beside_left())
							.bind(value, item.beside_top())
							.bind(value, ItemMoves::beside_opacity()),
						moves.expanding,
					),
				}
			}
		}
	}

	fn root(&self, root: Stateful<Div>) -> Stateful<Div> {
		match self.layout {
			Layout::Collapsed => root
				.flex()
				.flex_col()
				.justify_center()
				.min_h(px(COLLAPSED_ITEM_MIN_HEIGHT)),
			Layout::Expanded => root
				.flex()
				.flex_col()
				.justify_center()
				.min_h(px(EXPANDED_ITEM_MIN_HEIGHT))
				.mr(px(ITEM_SIDE_SPACE)),
			Layout::Moving(moves) => {
				let item = &moves.items[self.index];
				root.relative()
					.bind(&moves.value, item.width())
					.bind(&moves.value, item.height())
			}
		}
	}
}

/// Where the item at `index` has its indicator, and the ripple of a press on it, in a rail laid out
/// as `layout`.
fn indicator_place(layout: Layout<'_>, index: usize) -> Div {
	let place = div().absolute().top_0().left(px(ITEM_SIDE_SPACE));
	match layout {
		Layout::Collapsed => place
			.w(px(2. * INDICATOR_SIDE_SPACE + ICON_SIZE))
			.h(px(2. * COLLAPSED_INDICATOR_VERTICAL_SPACE + ICON_SIZE)),
		Layout::Expanded => place.bottom_0().right_0(),
		Layout::Moving(moves) => {
			let item = &moves.items[index];
			place
				.bind(&moves.value, item.pill_width())
				.bind(&moves.value, item.pill_height())
		}
	}
}

/// What a rail's items are drawn with: the theme's parts, and the room that the window leaves the
/// labels beside their icons.
struct Look<'a> {
	scheme: &'a ColorScheme,
	/// The type style of the label under an item's icon.
	under: TypeStyle,
	/// The type style of the label beside an item's icon.
	beside: TypeStyle,
	ripple: Hsla,
	spatial: Timing,
	effects: Timing,
	/// How wide the label beside an item's icon can be laid out, in dp.
	beside_room: f32,
}

/// How wide an expanded rail can be in its window, in dp: from upstream's least to its greatest
/// width, each no wider than the window.
#[derive(Debug, Clone, Copy)]
struct ExpandedWidths {
	least: f32,
	greatest: f32,
}

impl ExpandedWidths {
	fn in_window(window_width: f32) -> Self {
		Self {
			least: EXPANDED_MIN_WIDTH.min(window_width),
			greatest: EXPANDED_MAX_WIDTH.min(window_width),
		}
	}

	/// How wide the label beside an item's icon can be laid out, so that the item fits the widest
	/// expanded rail.
	fn beside_label(self) -> f32 {
		self.greatest - ITEM_SIDE_SPACE - ItemMoves::expanded_width(0.)
	}
}

/// How a rail lays itself out: at rest collapsed or expanded, where the layout places everything,
/// or moving between them, where its value does.
#[derive(Clone, Copy)]
enum Layout<'a> {
	Collapsed,
	Expanded,
	Moving(&'a Moves),
}

struct HeaderWidth(Option<f32>);

#[derive(Debug, Default)]
struct LabelSizes {
	under: Option<(f32, f32)>,
	beside: Option<(f32, f32)>,
}

impl LabelSizes {
	fn set_under(&mut self, size: (f32, f32), cx: &mut Context<Self>) {
		if self.under != Some(size) {
			self.under = Some(size);
			cx.notify();
		}
	}

	fn set_beside(&mut self, size: (f32, f32), cx: &mut Context<Self>) {
		if self.beside != Some(size) {
			self.beside = Some(size);
			cx.notify();
		}
	}

	fn measured(&self) -> Option<Labels> {
		let (_, under_height) = self.under?;
		let (beside_width, beside_height) = self.beside?;
		Some(Labels {
			under_height,
			beside_width,
			beside_height,
		})
	}
}
