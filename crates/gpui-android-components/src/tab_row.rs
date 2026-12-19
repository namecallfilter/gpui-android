// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TabRow.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/PrimaryNavigationTabTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SecondaryNavigationTabTokens.kt`.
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

//! Material's fixed and scrollable tab rows.

use std::{fmt, mem};

use gpui::android::{
	Accessibility, AccessibleElement, Animated, FrameElement, FrameHandle, MeasuredElement,
	ScrollHandleExt, StyledExt, Timing, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, Div, ElementId, Entity, Hsla, Interactivity, ReadGlobal, ScrollHandle, StyleRefinement,
	Window, div, point, px, relative,
};

use crate::laid_out_width::{LaidOutWidth, keep_width};
use crate::tab::{INDICATOR_HEIGHT, Tab};
use crate::{Divider, Theme};

const MIN_INDICATOR_WIDTH: f32 = 24.;
const SCROLLABLE_MIN_TAB_WIDTH: f32 = 90.;
const SCROLLABLE_EDGE_PADDING: f32 = 52.;

/// [Material Design fixed and scrollable tabs](https://m3.material.io/components/tabs/overview).
///
/// A tab row contains a row of [`Tab`]s, and displays an indicator underneath the currently
/// selected tab. A fixed tab row places its tabs evenly spaced along the entire row, with each tab
/// taking up an equal amount of space. A scrollable tab row places its tabs offset from the
/// starting edge, and allows scrolling to tabs that are placed off screen.
///
/// The row is as wide as its parent, and as tall as its tallest tab, on the theme's surface color,
/// with a [horizontal divider](crate::Divider) along its bottom and the indicator over it. The
/// indicator slides to the tab that becomes selected, and takes that tab's width or a primary
/// row's that of its content, with the theme's `default_spatial`.
///
/// The row lays its tabs out itself, so it takes them with [`tab`](Self::tab) and
/// [`tabs`](Self::tabs) rather than as children. A row keeps the handles of the frames that its
/// indicator follows with [`Window::use_keyed_state`] by its `id`, and a scrollable row keeps the
/// width of each tab by the tab's id inside the row's `id` and how far it scrolls by its `id`, so
/// that two rows keep theirs apart. The style that the app gives the row is its own.
#[derive(IntoElement)]
#[must_use]
pub struct TabRow {
	id: ElementId,
	kind: Kind,
	arrangement: Arrangement,
	selected: usize,
	tabs: Vec<Tab>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
	Primary,
	Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrangement {
	Fixed,
	Scrollable,
}

impl fmt::Debug for TabRow {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TabRow")
			.field("id", &self.id)
			.field("kind", &self.kind)
			.field("arrangement", &self.arrangement)
			.field("selected", &self.selected)
			.field("tabs", &self.tabs)
			.finish_non_exhaustive()
	}
}

impl TabRow {
	/// A row of primary tabs, of which the one at `selected`, counted from 0, is selected.
	///
	/// Primary tabs are placed at the top of the content pane under a top app bar. They display the
	/// main content destinations. Fixed tabs display all tabs in a set simultaneously. They are
	/// best for switching between related content quickly, such as between transportation methods
	/// in a map. To navigate between fixed tabs, tap an individual tab, or swipe left or right in
	/// the content area.
	///
	/// The tabs' content is in the theme's primary color, and the indicator is 3 dp tall, with
	/// rounded ends, as wide as the selected tab's content and at least 24 dp, under its middle.
	pub fn primary(id: impl Into<ElementId>, selected: usize) -> Self {
		Self::new(id.into(), Kind::Primary, Arrangement::Fixed, selected)
	}

	/// A row of secondary tabs, of which the one at `selected`, counted from 0, is selected.
	///
	/// Secondary tabs are used within a content area to further separate related content and
	/// establish hierarchy. Fixed tabs display all tabs in a set simultaneously. To navigate
	/// between fixed tabs, tap an individual tab, or swipe left or right in the content area.
	///
	/// The tabs' content is in the theme's on surface color, and the indicator is 3 dp tall and as
	/// wide as the selected tab.
	pub fn secondary(id: impl Into<ElementId>, selected: usize) -> Self {
		Self::new(id.into(), Kind::Secondary, Arrangement::Fixed, selected)
	}

	/// A scrollable row of primary tabs, of which the one at `selected`, counted from 0, is
	/// selected.
	///
	/// Primary tabs are placed at the top of the content pane under a top app bar. They display the
	/// main content destinations. When a set of tabs cannot fit on screen, use scrollable tabs.
	/// Scrollable tabs can use longer text labels and a larger number of tabs. They are best used
	/// for browsing on touch interfaces.
	///
	/// The tabs are 52 dp from each end of the row, each as wide as its content and 16 dp each side
	/// of it, and at least 90 dp. Their content is in the theme's primary color, and the indicator
	/// is 3 dp tall, with rounded ends, as wide as the selected tab's content and at least 24 dp,
	/// under its middle. Once the host has laid the tabs out, and whenever another tab is selected,
	/// the row glides with the theme's `default_spatial` to have the selected tab in its middle, or
	/// as near as the row's ends let it be.
	pub fn primary_scrollable(id: impl Into<ElementId>, selected: usize) -> Self {
		Self::new(id.into(), Kind::Primary, Arrangement::Scrollable, selected)
	}

	/// A scrollable row of secondary tabs, of which the one at `selected`, counted from 0, is
	/// selected.
	///
	/// Secondary tabs are used within a content area to further separate related content and
	/// establish hierarchy. When a set of tabs cannot fit on screen, use scrollable tabs.
	/// Scrollable tabs can use longer text labels and a larger number of tabs. They are best used
	/// for browsing on touch interfaces.
	///
	/// The tabs are placed as a [primary scrollable row](Self::primary_scrollable)'s are, and the
	/// row scrolls as that one does. Their content is in the theme's on surface color, and the
	/// indicator is 3 dp tall and as wide as the selected tab.
	pub fn secondary_scrollable(id: impl Into<ElementId>, selected: usize) -> Self {
		Self::new(
			id.into(),
			Kind::Secondary,
			Arrangement::Scrollable,
			selected,
		)
	}

	fn new(id: ElementId, kind: Kind, arrangement: Arrangement, selected: usize) -> Self {
		Self {
			id,
			kind,
			arrangement,
			selected,
			tabs: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Puts `tab` at the end of the row.
	pub fn tab(mut self, tab: Tab) -> Self {
		self.tabs.push(tab);
		self
	}

	/// Puts `tabs` at the end of the row, in order.
	pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
		self.tabs.extend(tabs);
		self
	}

	/// The box that the fixed row lays its tabs out in, with the divider and the indicator.
	fn fixed(self, colors: Colors, frames: Frames, window: &mut Window, cx: &mut App) -> Div {
		let count = self.tabs.len();
		let primary = self.kind == Kind::Primary;
		let tabs = self.tabs.into_iter().enumerate().map(|(index, tab)| {
			let selected = index == self.selected;
			let content = (primary && selected).then_some(&frames.content);
			tab.drawn(selected, colors.content, content, window, cx)
				.flex_1()
				.min_w(px(0.))
		});
		let tabs: Vec<_> = tabs.collect();
		let indicator = (self.selected < count).then(|| {
			let indicator = div()
				.absolute()
				.bottom_0()
				.left_0()
				.flex()
				.justify_center()
				.w(relative(1. / float(count)))
				.h(px(INDICATOR_HEIGHT))
				.translate_x(relative(float(self.selected)))
				.transition(Animated::Translate, colors.motion);
			match self.kind {
				Kind::Primary => indicator.child(primary_bar(frames.content, colors)),
				Kind::Secondary => indicator.bg(colors.indicator),
			}
		});
		div()
			.relative()
			.flex()
			.w_full()
			.accessibility(Accessibility::selectable_group)
			.children(tabs)
			.child(Divider::horizontal().absolute().bottom_0().left_0())
			.children(indicator)
	}

	/// The box that the scrollable row scrolls its tabs and the indicator in, over the divider.
	fn scrollable(self, colors: Colors, frames: Frames, window: &mut Window, cx: &mut App) -> Div {
		let count = self.tabs.len();
		let primary = self.kind == Kind::Primary;
		let (scroll, viewport, tabs) = window.with_id(self.id, |window| {
			let scroll = window.use_keyed_state("scroll", cx, |_, _| Centered {
				handle: ScrollHandle::new(),
				tab: None,
			});
			let viewport = window.use_keyed_state("viewport", cx, |_, _| LaidOutWidth(None));
			let tabs: Vec<_> = self
				.tabs
				.into_iter()
				.map(|tab| {
					let width = window.with_id(tab.id().clone(), |window| {
						window.use_keyed_state("width", cx, |_, _| LaidOutWidth(None))
					});
					(tab, width)
				})
				.collect();
			(scroll, viewport, tabs)
		});
		let widths: Vec<Option<f32>> = tabs.iter().map(|(_, width)| width.read(cx).0).collect();
		if let (Some(place), Some(viewport)) =
			(Place::of(&widths, self.selected), viewport.read(cx).0)
		{
			center(&scroll, place, viewport, colors.motion, cx);
		}
		let indicator = (self.selected < count).then(|| {
			let indicator = div()
				.absolute()
				.bottom_0()
				.left_0()
				.flex()
				.justify_center()
				.w_frame(frames.tab.width())
				.h(px(INDICATOR_HEIGHT))
				.translate_x_frame(frames.tab.left())
				.transition(Animated::Translate, colors.motion)
				.transition(Animated::Size, colors.motion);
			match self.kind {
				Kind::Primary => indicator.child(primary_bar(frames.content, colors)),
				Kind::Secondary => indicator.bg(colors.indicator),
			}
		});
		let tabs: Vec<_> = tabs
			.into_iter()
			.enumerate()
			.map(|(index, (tab, width))| {
				let selected = index == self.selected;
				let content = (primary && selected).then_some(&frames.content);
				tab.drawn(selected, colors.content, content, window, cx)
					.flex_none()
					.min_w(px(SCROLLABLE_MIN_TAB_WIDTH))
					.when(selected, |tab| tab.track_frame(&frames.tab))
					.on_layout(keep_width(width))
			})
			.collect();
		div()
			.relative()
			.w_full()
			.child(Divider::horizontal().absolute().bottom_0().left_0())
			.child(
				div()
					.id("tabs")
					.relative()
					.flex()
					.w_full()
					.px(px(SCROLLABLE_EDGE_PADDING))
					.overflow_x_scroll()
					.track_scroll(&scroll.read(cx).handle)
					.on_layout(keep_width(viewport))
					.accessibility(Accessibility::selectable_group)
					.children(tabs)
					.children(indicator),
			)
	}
}

impl Styled for TabRow {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TabRow {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TabRow {}

#[derive(Clone, Copy)]
struct Colors {
	content: Hsla,
	indicator: Hsla,
	motion: Timing,
}

/// The frames that a row's indicator follows: that of its selected tab and that of the tab's
/// content.
#[derive(Clone, Copy)]
struct Frames {
	tab: FrameHandle,
	content: FrameHandle,
}

/// The bar of a primary row's indicator, as wide as the content whose frame `content` names and at
/// least 24 dp, in the indicator's middle.
fn primary_bar(content: FrameHandle, colors: Colors) -> Div {
	div()
		.h_full()
		.w_frame(content.width())
		.min_w(px(MIN_INDICATOR_WIDTH))
		.rounded(px(INDICATOR_HEIGHT / 2.))
		.bg(colors.indicator)
		.transition(Animated::Size, colors.motion)
}

/// How far a scrollable row scrolls, and the tab it last scrolled to have in its middle.
struct Centered {
	handle: ScrollHandle,
	tab: Option<usize>,
}

/// A tab of a scrollable row: its place in the row, and where it is and how wide, in dp.
#[derive(Clone, Copy)]
struct Place {
	index: usize,
	left: f32,
	width: f32,
}

impl Place {
	/// The tab at `index` of a row whose tabs the host last laid out as wide as `widths` says,
	/// once it has laid out that tab and those before it.
	fn of(widths: &[Option<f32>], index: usize) -> Option<Self> {
		let width = (*widths.get(index)?)?;
		let before: Option<f32> = widths[..index].iter().copied().sum();
		Some(Self {
			index,
			left: SCROLLABLE_EDGE_PADDING + before?,
			width,
		})
	}
}

/// Glides the row that `scroll` scrolls, which is `viewport` dp wide, to have the tab at `place` in
/// its middle, unless that is the tab it last did so for, as upstream's `ScrollableTabData` does.
/// The host holds the row within its ends.
fn center(scroll: &Entity<Centered>, place: Place, viewport: f32, motion: Timing, cx: &mut App) {
	scroll.update(cx, |scroll, _| {
		if scroll.tab != Some(place.index) {
			scroll.tab = Some(place.index);
			let offset = place.left + place.width / 2. - viewport / 2.;
			scroll.handle.animate_to(point(px(-offset), px(0.)), motion);
		}
	});
}

impl RenderOnce for TabRow {
	fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let colors = Colors {
			content: match self.kind {
				Kind::Primary => scheme.primary.into(),
				Kind::Secondary => scheme.on_surface.into(),
			},
			indicator: scheme.primary.into(),
			motion: theme.motion.default_spatial,
		};
		let frames = window.with_id(self.id.clone(), |window| {
			let frames = window.use_keyed_state("frames", cx, |_, cx| Frames {
				tab: FrameHandle::new(cx),
				content: FrameHandle::new(cx),
			});
			*frames.read(cx)
		});
		// The row's id, so that a row that takes another's place has views of its own, which the
		// host lays out and tells of.
		let mut row = div().id(self.id.clone()).w_full().bg(scheme.surface);
		row.style().refine(&self.style);
		row.interactivity()
			.merge(mem::take(&mut self.interactivity));
		row.child(match self.arrangement {
			Arrangement::Fixed => self.fixed(colors, frames, window, cx),
			Arrangement::Scrollable => self.scrollable(colors, frames, window, cx),
		})
	}
}

#[expect(
	clippy::cast_precision_loss,
	reason = "a row has far fewer than 2^24 tabs, which an `f32` holds exactly"
)]
fn float(n: usize) -> f32 {
	n as f32
}
