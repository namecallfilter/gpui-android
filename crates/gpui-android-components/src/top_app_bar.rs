// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/AppBarTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/AppBarSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/AppBarMediumFlexibleTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/AppBarLargeFlexibleTokens.kt`.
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

//! Top app bars, which display information and actions at the top of a screen, and how they follow
//! the content that scrolls under them.

use std::fmt;

use gpui::android::{
	Accessibility, AccessibleElement, Bound, DrivenElement, DrivenValue, SafeAreaElement, Sides,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, Context, Div, Entity, Hsla, Interactivity, ListState, Pixels,
	ReadGlobal, Rgba, ScrollHandle, SharedString, StyleRefinement, Window, div, px,
};

use crate::interactive::MergedElement;
use crate::{BarAction, ColorScheme, Theme, TypeStyle, TypeStyleExt, Typography, motion};

const SMALL_HEIGHT: f32 = 64.;
const MEDIUM_HEIGHT: f32 = 112.;
const MEDIUM_SUBTITLED_HEIGHT: f32 = 136.;
const LARGE_HEIGHT: f32 = 120.;
const LARGE_SUBTITLED_HEIGHT: f32 = 152.;
const HORIZONTAL_PADDING: f32 = 4.;
const TITLE_INSET: f32 = 12.;
const MEDIUM_TITLE_BOTTOM_PADDING: f32 = 24.;
const LARGE_TITLE_BOTTOM_PADDING: f32 = 28.;
/// Control points of `TopTitleAlphaEasing`.
const TOP_TITLE_ALPHA_EASING: [f32; 4] = [0.8, 0., 0.8, 0.15];
/// Control points of `FastOutLinearInEasing` (`TopAppBarColors.containerColor`).
const CONTAINER_COLOR_EASING: [f32; 4] = [0.4, 0., 1., 1.];
const EASED_STEPS: u16 = 12;

/// How far the content scrolls from its top before a one-row bar is in its scrolled color, in dp.
/// Upstream starts a fade to it once the content has scrolled 1% of the bar's 64 dp, 0.64 dp, so
/// the color has changed by the time upstream's starts, and a drag goes past it within a frame.
const SCROLLED_DISTANCE: f32 = 1.;

/// How far above its baseline Roboto, Android's sans serif font, reaches, in parts of its size: the
/// ascender of its `hhea` table, 1900 units of 2048.
const FONT_ASCENT: f32 = 1900. / 2048.;

/// How far below its baseline Roboto reaches, in parts of its size: the descender of its `hhea`
/// table, 500 units of 2048.
const FONT_DESCENT: f32 = 500. / 2048.;

/// [Material Design top app bar](https://m3.material.io/components/top-app-bar/overview).
///
/// Top app bars display information and actions at the top of a screen.
///
/// A [small](Self::small) bar has its navigation icon, its title and its actions in one row. A
/// [medium](Self::medium) or [large](Self::large) bar has its navigation icon and its actions in a
/// row at its top, and its title larger in a row under them, which collapses as the content under
/// the bar scrolls, as [`TopAppBarScroll`] says. Then the title fades out of the lower row, and
/// into the top row in the small bar's size. Accessibility services read neither row's title but
/// the bar, labelled with the title and the subtitle, however far it has collapsed.
///
/// The bar lies over the top of the element it is in, across its width, and takes every touch that
/// starts on it, as an element that [occludes](InteractiveElement::occlude) does. The app puts it
/// over the content, and pads the content's top by
/// [`expanded_height`](Self::expanded_height) and the safe area's top, so that the content starts
/// under the bar. The bar draws its color under the status bar, and pads what is in it by the
/// window's safe area at its top, left and right, so it belongs at the top of the window.
///
/// The bar is on the theme's surface color, and its scrolled color is the surface container color.
/// A standard or outlined navigation icon, or a [custom](BarAction::custom) one, is in the on
/// surface color, and such an action in the on surface variant color. The title is in the on surface color and the subtitle in the on surface
/// variant color. The style that the app gives the bar is its own.
#[derive(IntoElement)]
#[must_use]
pub struct TopAppBar {
	kind: Kind,
	title: SharedString,
	title_content: Option<TitleContent>,
	subtitle: Option<SharedString>,
	centered: bool,
	navigation_icon: Option<BarAction>,
	actions: Vec<BarAction>,
	scroll: Option<Entity<TopAppBarScroll>>,
	safe_area: Sides,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type TitleContent = Box<dyn Fn() -> AnyElement>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Small,
	Medium,
	Large,
}

impl fmt::Debug for TopAppBar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TopAppBar")
			.field("kind", &self.kind)
			.field("title", &self.title)
			.field("subtitle", &self.subtitle)
			.field("centered", &self.centered)
			.field("navigation_icon", &self.navigation_icon)
			.field("actions", &self.actions)
			.finish_non_exhaustive()
	}
}

impl TopAppBar {
	/// A small bar with `title`, as Compose's `TopAppBar` draws it: one row 64 dp tall, with the
	/// title in the theme's title large style.
	pub fn small(title: impl Into<SharedString>) -> Self {
		Self::new(Kind::Small, title.into())
	}

	/// A medium bar with `title`, as Compose's `MediumFlexibleTopAppBar` draws it: 112 dp tall, or
	/// 136 dp with a subtitle, and collapsing to 64 dp, with the title in the theme's headline
	/// medium style while it is expanded.
	pub fn medium(title: impl Into<SharedString>) -> Self {
		Self::new(Kind::Medium, title.into())
	}

	/// A large bar with `title`, as Compose's `LargeFlexibleTopAppBar` draws it: 120 dp tall, or
	/// 152 dp with a subtitle, and collapsing to 64 dp, with the title in the theme's display small
	/// style while it is expanded.
	pub fn large(title: impl Into<SharedString>) -> Self {
		Self::new(Kind::Large, title.into())
	}

	fn new(kind: Kind, title: SharedString) -> Self {
		Self {
			kind,
			title,
			title_content: None,
			subtitle: None,
			centered: false,
			navigation_icon: None,
			actions: Vec::new(),
			scroll: None,
			safe_area: Sides::TOP | Sides::RIGHT | Sides::LEFT,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Draws what `content` returns in place of the title's text, in the title's color and type
	/// style, in each row that shows the title: the one row of a small bar, and both rows of a
	/// medium or large bar. A medium or large bar is still labelled with its title for
	/// accessibility services.
	pub fn title_content<E: IntoElement>(mut self, content: impl Fn() -> E + 'static) -> Self {
		self.title_content = Some(Box::new(move || content().into_any_element()));
		self
	}

	/// Puts `subtitle` under the title, which makes a medium or large bar taller.
	pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
		self.subtitle = Some(subtitle.into());
		self
	}

	/// Centers the title and the subtitle across the bar, as Compose's `CenterAlignedTopAppBar`
	/// and a `titleHorizontalAlignment` of `CenterHorizontally` do, as far as the navigation icon
	/// and the actions leave room.
	pub fn centered(mut self) -> Self {
		self.centered = true;
		self
	}

	/// Puts `icon` at the start of the bar, in the on surface color if it is a standard or an
	/// outlined icon button or a [custom](BarAction::custom) element.
	pub fn navigation_icon(mut self, icon: impl Into<BarAction>) -> Self {
		self.navigation_icon = Some(icon.into());
		self
	}

	/// Puts `action` at the end of the bar's actions, in the on surface variant color if it is a
	/// standard or an outlined icon button or a [custom](BarAction::custom) element.
	pub fn action(mut self, action: impl Into<BarAction>) -> Self {
		self.actions.push(action.into());
		self
	}

	/// Puts `actions` at the end of the bar's actions, in order.
	pub fn actions(mut self, actions: impl IntoIterator<Item = impl Into<BarAction>>) -> Self {
		self.actions.extend(actions.into_iter().map(Into::into));
		self
	}

	/// Has the bar follow the content that `scroll` tracks.
	pub fn scroll(mut self, scroll: &Entity<TopAppBarScroll>) -> Self {
		self.scroll = Some(scroll.clone());
		self
	}

	/// Pads the bar's rows by the safe area at `sides` in place of its top, left and right, as
	/// Compose's `windowInsets` does: `Sides::NONE` for a bar that is not at the top of the window.
	pub fn safe_area_sides(mut self, sides: Sides) -> Self {
		self.safe_area = sides;
		self
	}

	/// How tall the bar is under the safe area while it is expanded, by which the app pads the
	/// top of the content under it, with the safe area's top, as
	/// `div().pt(bar.expanded_height()).safe_area_padding_at(Sides::TOP)` pads it.
	#[must_use]
	pub fn expanded_height(&self) -> Pixels {
		px(self.kind.expanded_height(self.subtitle.is_some()))
	}
}

impl Kind {
	fn expanded_height(self, subtitled: bool) -> f32 {
		match (self, subtitled) {
			(Self::Small, _) => SMALL_HEIGHT,
			(Self::Medium, false) => MEDIUM_HEIGHT,
			(Self::Medium, true) => MEDIUM_SUBTITLED_HEIGHT,
			(Self::Large, false) => LARGE_HEIGHT,
			(Self::Large, true) => LARGE_SUBTITLED_HEIGHT,
		}
	}

	/// How far the bar collapses, in dp: a small bar all of its height, and a medium or large bar
	/// to a small bar's height.
	fn distance(self, subtitled: bool) -> f32 {
		match self {
			Self::Small => SMALL_HEIGHT,
			Self::Medium | Self::Large => self.expanded_height(subtitled) - SMALL_HEIGHT,
		}
	}

	fn lower_title(self, typography: &Typography) -> Option<LowerTitle> {
		match self {
			Self::Small => None,
			Self::Medium => Some(LowerTitle {
				title: typography.headline_medium,
				subtitle: typography.label_large,
				baseline: MEDIUM_TITLE_BOTTOM_PADDING,
			}),
			Self::Large => Some(LowerTitle {
				title: typography.display_small,
				subtitle: typography.title_medium,
				baseline: LARGE_TITLE_BOTTOM_PADDING,
			}),
		}
	}
}

impl Styled for TopAppBar {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TopAppBar {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TopAppBar {}

impl RenderOnce for TopAppBar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let subtitled = self.subtitle.is_some();
		let distance = self.kind.distance(subtitled);
		let following = self.scroll.map_or_else(Following::default, |scroll| {
			scroll.update(cx, |scroll, cx| scroll.follow(distance, cx))
		});
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let drawn = Drawn {
			title: self.title,
			title_content: self.title_content,
			subtitle: self.subtitle,
			centered: self.centered,
			navigation_icon: self
				.navigation_icon
				.map(|icon| icon.colored(scheme.on_surface.into())),
			actions: self
				.actions
				.into_iter()
				.map(|action| action.colored(scheme.on_surface_variant.into()))
				.collect(),
			safe_area: self.safe_area,
			scheme: &scheme,
			typography: &theme.typography,
		};
		let bar = div().occlude().absolute().top_0().left_0().w_full();
		let mut bar = match self.kind.lower_title(&theme.typography) {
			Some(lower) => drawn.two_rows(bar, lower, distance, &following),
			None => drawn.one_row(bar, &following),
		};
		bar.style().refine(&self.style);
		bar.merged(self.interactivity)
	}
}

struct Drawn<'a> {
	title: SharedString,
	title_content: Option<TitleContent>,
	subtitle: Option<SharedString>,
	centered: bool,
	navigation_icon: Option<AnyElement>,
	actions: Vec<AnyElement>,
	safe_area: Sides,
	scheme: &'a ColorScheme,
	typography: &'a Typography,
}

/// The styles of the title and the subtitle in the lower row of a medium or large bar, and how far
/// above the row's bottom the baseline of the last of them is, in dp, where they fit under the
/// row's top.
#[derive(Clone, Copy)]
struct LowerTitle {
	title: TypeStyle,
	subtitle: TypeStyle,
	baseline: f32,
}

impl Drawn<'_> {
	/// `bar` as a small bar, which collapses its one row out of sight, and takes its scrolled
	/// color as soon as the content is off its top.
	fn one_row(self, bar: Div, following: &Following) -> Div {
		let scheme = self.scheme;
		let title = self.title(self.typography.title_large, self.typography.label_medium);
		let row = row(self.navigation_icon, title, self.actions, self.centered).overflow_hidden();
		let row = match &following.collapse {
			Some(collapse) => row.bind(
				collapse,
				Bound::height([(0., px(SMALL_HEIGHT)), (SMALL_HEIGHT, px(0.))]),
			),
			None => row.h(px(SMALL_HEIGHT)),
		};
		let bar = match &following.offset {
			Some(offset) => bar.bind(
				offset,
				Bound::background([
					(0., scheme.surface),
					(SCROLLED_DISTANCE, scheme.surface_container),
				]),
			),
			None => bar.bg(scheme.surface),
		};
		bar.child(rows(self.safe_area, [row]))
	}

	/// `bar` as a medium or large bar, whose lower row, with the title in `lower`'s styles,
	/// collapses by `distance` dp, while the bar takes its scrolled color and the title fades from
	/// the lower row into the top row. The bar is labelled with the title for accessibility
	/// services in place of the two rows' titles, so that they read it once.
	fn two_rows(self, bar: Div, lower: LowerTitle, distance: f32, following: &Following) -> Div {
		let scheme = self.scheme;
		let label = match &self.subtitle {
			Some(subtitle) => SharedString::from(format!("{}, {subtitle}", self.title)),
			None => self.title.clone(),
		};
		let top_title = self
			.title(self.typography.title_large, self.typography.label_medium)
			.accessibility(Accessibility::hidden);
		let top_title = match &following.collapse {
			Some(collapse) => {
				let stops = motion::curve_points(TOP_TITLE_ALPHA_EASING, EASED_STEPS)
					.map(|(part, alpha)| (part * distance, alpha));
				top_title.bind(collapse, Bound::opacity(stops))
			}
			None => top_title.opacity(0.),
		};
		let (last_line, title_height) = if self.subtitle.is_some() {
			(
				lower.subtitle,
				lower.title.line_height + lower.subtitle.line_height,
			)
		} else {
			(lower.title, lower.title.line_height)
		};
		// Upstream's `TopAppBarLayout` lowers the title from where its baseline belongs as far as it
		// takes to fit under the row's top.
		let bottom_padding = (px(lower.baseline) - below_baseline(last_line))
			.min(px(distance) - title_height)
			.max(px(0.));
		let lower_title = self
			.title(lower.title, lower.subtitle)
			.accessibility(Accessibility::hidden);
		let lower_title = match &following.collapse {
			Some(collapse) => {
				lower_title.bind(collapse, Bound::opacity([(0., 1.), (distance, 0.)]))
			}
			None => lower_title,
		};
		let lower_row = row(None, lower_title, Vec::new(), self.centered)
			.absolute()
			.left_0()
			.bottom_0()
			.w_full()
			.pb(bottom_padding);
		let lower_row = div().relative().overflow_hidden().child(lower_row);
		let (bar, lower_row) = match &following.collapse {
			Some(collapse) => (
				bar.bind(
					collapse,
					Bound::background(
						motion::curve_points(CONTAINER_COLOR_EASING, EASED_STEPS).map(
							|(part, change)| {
								let scrolled = Rgba {
									a: change,
									..scheme.surface_container
								};
								(part * distance, scheme.surface.blend(scrolled))
							},
						),
					),
				),
				lower_row.bind(
					collapse,
					Bound::height([(0., px(distance)), (distance, px(0.))]),
				),
			),
			None => (bar.bg(scheme.surface), lower_row.h(px(distance))),
		};
		let top_row =
			row(self.navigation_icon, top_title, self.actions, self.centered).h(px(SMALL_HEIGHT));
		bar.accessibility(|accessibility| accessibility.label(label))
			.child(rows(self.safe_area, [top_row, lower_row]))
	}

	/// The title in `title_style` over the subtitle in `subtitle_style`, each on one line that
	/// ends in an ellipsis where it does not fit.
	fn title(&self, title_style: TypeStyle, subtitle_style: TypeStyle) -> Div {
		let line = |style: TypeStyle, color: Hsla, text: AnyElement| {
			div()
				.truncate()
				.type_style(style)
				.text_color(color)
				.child(text)
		};
		let title = match &self.title_content {
			Some(content) => content(),
			None => self.title.clone().into_any_element(),
		};
		div()
			.flex()
			.flex_col()
			.when(self.centered, Styled::items_center)
			.child(line(title_style, self.scheme.on_surface.into(), title))
			.when_some(self.subtitle.clone(), |title, subtitle| {
				title.child(line(
					subtitle_style,
					self.scheme.on_surface_variant.into(),
					subtitle.into_any_element(),
				))
			})
	}
}

/// The rows of a bar, one under another, padded by the safe area at `sides`.
fn rows(sides: Sides, rows: impl IntoIterator<Item = Div>) -> Div {
	div()
		.safe_area_padding_at(sides)
		.flex()
		.flex_col()
		.children(rows)
}

/// A row of a bar: the navigation icon, or the title's least inset, then `title`, then the
/// actions, each centered down the row. A centered title is centered across the row, and moved
/// from the middle as far as it takes to clear the icon and the actions, as upstream's
/// `TopAppBarLayout` places it.
fn row(
	navigation_icon: Option<AnyElement>, title: Div, actions: Vec<AnyElement>, centered: bool,
) -> Div {
	let start = div().flex().items_center();
	let start = match navigation_icon {
		Some(icon) => start.pl(px(HORIZONTAL_PADDING)).child(icon),
		None => start.min_w(px(TITLE_INSET)),
	};
	let end = div()
		.flex()
		.items_center()
		.justify_end()
		.pr(px(HORIZONTAL_PADDING))
		.children(actions);
	let title = title.min_w_0().px(px(HORIZONTAL_PADDING));
	let (start, title, end) = if centered {
		(start.flex_1(), title, end.flex_1())
	} else {
		(start.flex_none(), title.flex_1(), end.flex_none())
	};
	div()
		.flex()
		.items_center()
		.child(start)
		.child(title)
		.child(end)
}

/// How far a line of text in `style` reaches below its baseline: half of what its line height is
/// more than its font's height, and the font's descent, as the host lays a line out.
fn below_baseline(style: TypeStyle) -> Pixels {
	style.line_height / 2. + style.size * ((FONT_DESCENT - FONT_ASCENT) / 2.)
}

/// How a [`TopAppBar`] follows the content that scrolls under it, as Compose's
/// `TopAppBarScrollBehavior` has it. The app makes one as it makes the content's [`ScrollHandle`]
/// or [`ListState`], with `cx.new(|cx| TopAppBarScroll::pinned(&handle, cx))`, keeps the entity,
/// and gives it to the bar on each render with [`scroll`](TopAppBar::scroll).
///
/// The host moves the bar as the content scrolls, whether or not the app thread is free, and tells
/// the app nothing of it. A one-row bar takes its scrolled color as soon as the content scrolls
/// from its top, and goes back to its color as the content comes back to it. A medium or large bar
/// moves to its scrolled color as it collapses.
///
/// A list tells how far it is scrolled from its top only while its first item is in sight, as
/// [`DrivenValue::list_offset`] says, so the app makes that item the room under the bar: an
/// element as tall as the bar's [`expanded_height`](TopAppBar::expanded_height) and the safe
/// area's top, as `div().pt(bar.expanded_height()).safe_area_padding_at(Sides::TOP)` is. The bar
/// has then collapsed as far as it does before the item is out of sight.
pub struct TopAppBarScroll {
	/// How far the content is scrolled from its top.
	offset: Entity<DrivenValue>,
	follow: Follow,
}

/// What a [`TopAppBarScroll`] has a bar do as the content scrolls.
enum Follow {
	/// The bar stays as it is, and takes its scrolled color while the content is off its top.
	Pinned,
	/// The bar collapses as the content scrolls down, as far as it collapses, and expands as the
	/// content scrolls back up, wherever the content is. Each bar collapses by a value made for
	/// its distance.
	EnterAlways {
		content: Content,
		collapses: Vec<Collapse>,
	},
	/// The bar collapses as far as the content is scrolled from its top.
	ExitUntilCollapsed,
}

/// The content that a [`TopAppBarScroll`] follows.
enum Content {
	Element(ScrollHandle),
	List(ListState),
}

struct Collapse {
	value: Entity<DrivenValue>,
	distance: f32,
}

#[derive(Default)]
struct Following {
	offset: Option<Entity<DrivenValue>>,
	collapse: Option<Entity<DrivenValue>>,
}

impl fmt::Debug for TopAppBarScroll {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let follow = match self.follow {
			Follow::Pinned => "Pinned",
			Follow::EnterAlways { .. } => "EnterAlways",
			Follow::ExitUntilCollapsed => "ExitUntilCollapsed",
		};
		f.debug_struct("TopAppBarScroll")
			.field("follow", &follow)
			.finish_non_exhaustive()
	}
}

impl TopAppBarScroll {
	/// A bar that stays as it is while the element that tracks `handle` scrolls, as Compose's
	/// `pinnedScrollBehavior` has it. A one-row bar takes its scrolled color while the element is
	/// scrolled from its top.
	pub fn pinned(handle: &ScrollHandle, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::scroll_offset(handle, Axis::Vertical, cx)),
			follow: Follow::Pinned,
		}
	}

	/// A bar that stays as it is while a list that shows `list` scrolls, as
	/// [`pinned`](Self::pinned) has it. The list's first item is the room under the bar, as tall
	/// as the bar's [`expanded_height`](TopAppBar::expanded_height) and the safe area's top.
	pub fn pinned_in_list(list: &ListState, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::list_offset(list, cx)),
			follow: Follow::Pinned,
		}
	}

	/// A bar that collapses as the element that tracks `handle` scrolls down, and expands as soon
	/// as it scrolls back up, as Compose's `enterAlwaysScrollBehavior` has it. A small bar
	/// collapses out of sight, and a medium or large bar to its top row. The bar expands too when
	/// the app takes the element to its top, or leaves it too little content to scroll. A one-row
	/// bar takes its scrolled color while the element is scrolled from its top.
	pub fn enter_always(handle: &ScrollHandle, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::scroll_offset(handle, Axis::Vertical, cx)),
			follow: Follow::EnterAlways {
				content: Content::Element(handle.clone()),
				collapses: Vec::new(),
			},
		}
	}

	/// A bar that collapses as a list that shows `list` scrolls down, and expands as soon as it
	/// scrolls back up, as [`enter_always`](Self::enter_always) has it. The list's first item is
	/// the room under the bar, as tall as the bar's [`expanded_height`](TopAppBar::expanded_height)
	/// and the safe area's top.
	pub fn enter_always_in_list(list: &ListState, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::list_offset(list, cx)),
			follow: Follow::EnterAlways {
				content: Content::List(list.clone()),
				collapses: Vec::new(),
			},
		}
	}

	/// A bar that collapses as far as the element that tracks `handle` is scrolled from its top,
	/// and expands only as it comes back to it, as Compose's `exitUntilCollapsedScrollBehavior`
	/// has it. A small bar collapses out of sight, and a medium or large bar to its top row. A
	/// one-row bar takes its scrolled color while the element is scrolled from its top.
	pub fn exit_until_collapsed(handle: &ScrollHandle, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::scroll_offset(handle, Axis::Vertical, cx)),
			follow: Follow::ExitUntilCollapsed,
		}
	}

	/// A bar that collapses as far as a list that shows `list` is scrolled from its top, as
	/// [`exit_until_collapsed`](Self::exit_until_collapsed) has it. The list's first item is the
	/// room under the bar, as tall as the bar's [`expanded_height`](TopAppBar::expanded_height)
	/// and the safe area's top. The list is first drawn with a blank 48 logical pixels tall for
	/// each item, before the items' views come. A list aligned to its bottom whose blanks put its
	/// first item out of sight has the bar collapsed, in its scrolled color, from its first frame,
	/// and one whose blanks do not has the bar expanded until the views come.
	pub fn exit_until_collapsed_in_list(list: &ListState, cx: &mut Context<Self>) -> Self {
		Self {
			offset: cx.new(|cx| DrivenValue::list_offset(list, cx)),
			follow: Follow::ExitUntilCollapsed,
		}
	}

	/// The value of how far the content is scrolled from its top, in logical pixels, that the bar
	/// follows. The host moves it as the content scrolls, and tells the app where it is only while
	/// the app observes it, so an app binds its own elements to it, such as a title that fades in,
	/// rather than reading it on each frame. Of a list, it moves only while the list's first item
	/// is in sight, as [`DrivenValue::list_offset`] says.
	#[must_use]
	pub fn offset(&self) -> &Entity<DrivenValue> {
		&self.offset
	}

	/// What a bar that collapses by `distance` dp follows.
	fn follow(&mut self, distance: f32, cx: &mut Context<Self>) -> Following {
		let collapse = match &mut self.follow {
			Follow::Pinned => None,
			Follow::EnterAlways { content, collapses } => {
				#[expect(
					clippy::float_cmp,
					reason = "a distance is a whole number of dp, from the bars' heights"
				)]
				let made = collapses
					.iter()
					.find(|collapse| collapse.distance == distance);
				if let Some(collapse) = made {
					Some(collapse.value.clone())
				} else {
					let value = cx.new(|cx| content.movement(distance, cx));
					collapses.push(Collapse {
						value: value.clone(),
						distance,
					});
					Some(value)
				}
			}
			Follow::ExitUntilCollapsed => Some(self.offset.clone()),
		};
		Following {
			offset: Some(self.offset.clone()),
			collapse,
		}
	}
}

impl Content {
	/// A value that the content's scrolls move from 0 to `distance`.
	fn movement(&self, distance: f32, cx: &mut Context<DrivenValue>) -> DrivenValue {
		match self {
			Self::Element(handle) => {
				DrivenValue::scroll_movement(handle, Axis::Vertical, 0.0..=distance, cx)
			}
			Self::List(list) => DrivenValue::list_movement(list, 0.0..=distance, cx),
		}
	}
}
