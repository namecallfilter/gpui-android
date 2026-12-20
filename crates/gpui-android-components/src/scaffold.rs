// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Scaffold.kt`.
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

//! Material's scaffold.

use std::fmt;

use gpui::android::{KeyboardAvoidingElement, SafeAreaElement, Sides, WindowExt};
use gpui::prelude::*;
use gpui::{AnyElement, App, Interactivity, Pixels, ReadGlobal, StyleRefinement, Window, div, px};

use crate::interactive::MergedElement;
use crate::navigation_suite::{NavigationSuite, Shown};
use crate::{SnackbarHost, Theme, TopAppBar};

const FAB_SPACING: f32 = 16.;

/// Where a [`Scaffold`] puts its floating action button across the bottom of its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FabPosition {
	/// At the start, the left in a left-to-right layout.
	Start,
	/// In the middle.
	Center,
	/// At the end, the right in a left-to-right layout.
	#[default]
	End,
}

/// [Material Design layout](https://m3.material.io/foundations/layout/understanding-layout/overview).
///
/// A scaffold lays out a screen's top app bar, its content, its navigation bar or rail or its
/// bottom bar, its floating action button and its snackbars, and keeps each clear of the system
/// bars, the display cutout and the on-screen keyboard. It belongs at the root of the window,
/// filling it.
///
/// - The [top bar](Self::top_bar) lies over the top of the content, which starts under it, or
///   behind it with [`content_behind_top_bar`](Self::content_behind_top_bar).
/// - A [navigation suite](Self::navigation) is a bar at the bottom of a narrow window and a rail at
///   the left of a wider one, and switches as the window is resized, folded or turned, unless its
///   [type](NavigationSuite::suite_type) is set, as to a drawer at the left or to none. A
///   [bottom bar](Self::bottom_bar), such as a [`FlexibleBottomAppBar`](crate::FlexibleBottomAppBar),
///   is at the bottom instead: a scaffold has one or the other, as each replaces the other.
/// - The content is between them, padded by the safe area at each edge of the window that it
///   reaches.
/// - The [floating action button](Self::floating_action_button) is 16 dp above the content's bottom
///   and 16 dp in from its side, where its [position](Self::floating_action_button_position) says.
/// - The [snackbar host](Self::snackbar_host) shows its snackbars above the floating action button,
///   or above the bottom of the content.
///
/// While the on-screen keyboard is up, the scaffold leaves out the bar at the bottom, which the
/// keyboard covers, unless [`hide_bottom_bar_for_keyboard`](Self::hide_bottom_bar_for_keyboard)
/// says otherwise, and its content, floating action button and snackbars stay above the keyboard.
///
/// The scaffold is on the theme's background color, and its content in the on background color.
/// The scaffold lays out its content's children in a column, as a [`div`] with
/// [`flex_col`](Styled::flex_col) does. The style that the app gives the scaffold is its own.
#[derive(IntoElement, Default)]
#[must_use]
pub struct Scaffold {
	top_bar: Option<TopBar>,
	bottom: Option<Bottom>,
	snackbar_host: Option<SnackbarHost>,
	floating_action_button: Option<AnyElement>,
	floating_action_button_position: FabPosition,
	content_behind_top_bar: bool,
	bottom_bar_over_keyboard: bool,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

/// What a [`Scaffold`] shows at its [top](Scaffold::top_bar): a [`TopAppBar`], or any element from
/// [`custom`](Self::custom).
#[must_use]
pub struct TopBar(Bar);

enum Bar {
	TopAppBar(Box<TopAppBar>),
	Custom { element: AnyElement, height: Pixels },
}

impl fmt::Debug for TopBar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match &self.0 {
			Bar::TopAppBar(bar) => f.debug_tuple("TopBar").field(bar).finish(),
			Bar::Custom { height, .. } => f
				.debug_struct("TopBar")
				.field("height", height)
				.finish_non_exhaustive(),
		}
	}
}

impl TopBar {
	/// `element` across the top of the scaffold's content, which starts `height` and the safe
	/// area's top under the top of the window. The element takes every touch that starts on it, as
	/// a top app bar does, and pads what is in it by the safe area at its top, left and right
	/// itself, since it is at the top of the window.
	pub fn custom(element: impl IntoElement, height: Pixels) -> Self {
		Self(Bar::Custom {
			element: element.into_any_element(),
			height,
		})
	}

	/// The bar, and how far it pads the top of the content beyond the safe area.
	fn drawn(self) -> (AnyElement, Pixels) {
		match self.0 {
			Bar::TopAppBar(bar) => {
				let height = bar.expanded_height();
				((*bar).into_any_element(), height)
			}
			Bar::Custom { element, height } => {
				let bar = div().occlude().absolute().top_0().left_0().w_full();
				(bar.child(element).into_any_element(), height)
			}
		}
	}
}

impl From<TopAppBar> for TopBar {
	fn from(bar: TopAppBar) -> Self {
		Self(Bar::TopAppBar(Box::new(bar)))
	}
}

enum Bottom {
	Bar(Box<AnyElement>),
	Navigation(NavigationSuite),
}

impl fmt::Debug for Scaffold {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Scaffold")
			.field("top_bar", &self.top_bar)
			.field("snackbar_host", &self.snackbar_host)
			.field(
				"floating_action_button_position",
				&self.floating_action_button_position,
			)
			.finish_non_exhaustive()
	}
}

impl Scaffold {
	/// A scaffold with nothing in it.
	pub fn new() -> Self {
		Self::default()
	}

	/// Shows `bar`, a [`TopAppBar`] or a [custom](TopBar::custom) one, at the top of the window,
	/// over the top of the content.
	pub fn top_bar(mut self, bar: impl Into<TopBar>) -> Self {
		self.top_bar = Some(bar.into());
		self
	}

	/// Shows `bar` at the bottom of the window, under the content, in place of a navigation suite.
	/// The bar pads itself by the safe area at its bottom, as one at the bottom of the window does.
	/// The scaffold leaves the bar out while the keyboard is up, so a text input, such as a message
	/// composer's, belongs in the content. A bar that [stays](Self::hide_bottom_bar_for_keyboard)
	/// keeps itself above the keyboard, with
	/// [`avoid_keyboard`](gpui::android::KeyboardAvoidingElement::avoid_keyboard) on the element
	/// that it pads by the safe area at its bottom.
	pub fn bottom_bar(mut self, bar: impl IntoElement) -> Self {
		self.bottom = Some(Bottom::Bar(Box::new(bar.into_any_element())));
		self
	}

	/// Shows `suite`'s bar at the bottom of the window, or its rail at the left, in place of a
	/// bottom bar.
	pub fn navigation(mut self, suite: NavigationSuite) -> Self {
		self.bottom = Some(Bottom::Navigation(suite));
		self
	}

	/// Shows the snackbars of `host` above the floating action button, or above the bottom of the
	/// content. The scaffold places the host itself, in place of the overlay that the host is in on
	/// its own.
	pub fn snackbar_host(mut self, host: SnackbarHost) -> Self {
		self.snackbar_host = Some(host);
		self
	}

	/// Shows `button`, such as a [`FloatingActionButton`](crate::FloatingActionButton), over the
	/// bottom of the content.
	pub fn floating_action_button(mut self, button: impl IntoElement) -> Self {
		self.floating_action_button = Some(button.into_any_element());
		self
	}

	/// Where the floating action button is across the bottom of the content: at its end unless
	/// this says otherwise.
	pub fn floating_action_button_position(mut self, position: FabPosition) -> Self {
		self.floating_action_button_position = position;
		self
	}

	/// Whether the content starts at the top of the window, behind the top bar, rather than under
	/// it. Content behind the bar is not padded at its top at all, so that it can scroll under the
	/// bar: the app gives its first item the room under the bar, as tall as the bar's
	/// [`expanded_height`](TopAppBar::expanded_height) and the safe area's top, as
	/// `div().pt(bar.expanded_height()).safe_area_padding_at(Sides::TOP)` is.
	pub fn content_behind_top_bar(mut self, behind: bool) -> Self {
		self.content_behind_top_bar = behind;
		self
	}

	/// Whether the scaffold leaves out the bar at the bottom while the on-screen keyboard is up,
	/// as it does unless this says otherwise. A navigation bar that stays is kept above the
	/// keyboard, with the content; a [bottom bar](Self::bottom_bar) keeps itself there.
	pub fn hide_bottom_bar_for_keyboard(mut self, hide: bool) -> Self {
		self.bottom_bar_over_keyboard = !hide;
		self
	}
}

impl ParentElement for Scaffold {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for Scaffold {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Scaffold {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Scaffold {}

impl RenderOnce for Scaffold {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let (rail, bottom_bar) = match self.bottom {
			None => (None, None),
			Some(Bottom::Bar(bar)) => (None, Some(*bar)),
			Some(Bottom::Navigation(suite)) => match suite.shown(window, cx) {
				Shown::Bar(bar) => (
					None,
					Some(
						bar.avoiding_keyboard(self.bottom_bar_over_keyboard)
							.into_any_element(),
					),
				),
				Shown::Side(side) => (Some(side), None),
				Shown::None => (None, None),
			},
		};
		let bottom_bar = bottom_bar
			.filter(|_| self.bottom_bar_over_keyboard || window.keyboard_inset() == px(0.));
		// The content and what is over it are padded by the safe area at each edge of the window
		// that they reach, as the bars pad themselves at theirs.
		let mut sides = Sides::RIGHT;
		if rail.is_none() {
			sides = sides | Sides::LEFT;
		}
		let at_bottom = bottom_bar.is_none();
		if at_bottom {
			sides = sides | Sides::BOTTOM;
		}
		let (top_bar, top_space) = self.top_bar.map(TopBar::drawn).unzip();
		let (top_padding, content_sides) = if self.content_behind_top_bar {
			(px(0.), sides)
		} else {
			(top_space.unwrap_or(px(0.)), sides | Sides::TOP)
		};
		let content = div()
			.flex()
			.flex_col()
			.size_full()
			.pt(top_padding)
			.safe_area_padding_at(content_sides)
			.when(at_bottom, KeyboardAvoidingElement::avoid_keyboard)
			.children(self.children);
		let floating_action_button = self.floating_action_button.map(|button| {
			let row = div().flex().px(px(FAB_SPACING)).pb(px(FAB_SPACING));
			match self.floating_action_button_position {
				FabPosition::Start => row.justify_start(),
				FabPosition::Center => row.justify_center(),
				FabPosition::End => row.justify_end(),
			}
			.child(button)
		});
		let over_content =
			(self.snackbar_host.is_some() || floating_action_button.is_some()).then(|| {
				div()
					.absolute()
					.inset_0()
					.flex()
					.flex_col()
					.justify_end()
					.safe_area_padding_at(sides)
					.when(at_bottom, KeyboardAvoidingElement::avoid_keyboard)
					.children(self.snackbar_host.map(SnackbarHost::inline))
					.children(floating_action_button)
			});
		let mut scaffold = div()
			.flex()
			.flex_col()
			.size_full()
			.bg(scheme.background)
			.text_color(scheme.on_background);
		scaffold.style().refine(&self.style);
		scaffold
			.merged(self.interactivity)
			.child(
				div().flex().flex_1().min_h(px(0.)).children(rail).child(
					div()
						.relative()
						.flex_1()
						.min_w(px(0.))
						.child(content)
						.children(top_bar)
						.children(over_content),
				),
			)
			.children(bottom_bar)
	}
}
