// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SearchBar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SearchBarTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SearchViewTokens.kt`.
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

//! Material's docked and full-screen search bars: a field with the results of the search under
//! it.

use std::rc::Rc;
use std::time::Duration;
use std::{fmt, mem};

use gpui::android::{
	AccessibleElement, AnchorAlign, AnchorSide, Animated, BackHandlingElement, CubicBezier,
	ImeAction, MeasuredElement, TextInput, TextInputState, Timing, TransitionElement, WindowExt,
	overlay, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, ElementId, Entity, FocusHandle, Hsla, Interactivity, Pixels, ReadGlobal,
	Refineable, Rgba, SharedString, Stateful, StyleRefinement, Subscription, Window, div, px,
	relative,
};

use crate::down_while_shown::DownWhileShown;
use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement};
use crate::laid_out_width::{LaidOutWidth, keep_width};
use crate::text_field::{ConfigureInput, icon_box};
use crate::{ColorScheme, Theme, TypeStyleExt};

const HEIGHT: f32 = 56.;
const WIDTH: f32 = 360.;
const MAX_WIDTH: f32 = 720.;
const PADDING: f32 = 16.;
const ICON_OFFSET: f32 = 4.;
const RESULTS_MIN_HEIGHT: f32 = 240.;
const RESULTS_MAX_SHARE: f32 = 2. / 3.;
const DIVIDER: f32 = 1.;
const SELECTION_OPACITY: f32 = 0.4;
const DISABLED_OPACITY: f32 = 0.38;
/// `MotionTokens.DurationLong4` with `MotionTokens.EasingEmphasizedDecelerateCubicBezier`.
const FADE: Duration = Duration::from_millis(600);
const FADING: CubicBezier = CubicBezier::new(0.05, 0.7, 0.1, 1.);

type ExpandedChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Where a search bar shows its results while the app has it expanded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expansion {
	/// In a table that hangs below its field over what is under it.
	Docked,
	/// Under its field, which fills the element that the search bar is in.
	FullScreen,
}

/// [Material Design search](https://m3.material.io/components/search/overview).
///
/// A search bar represents a floating search field that allows users to enter a keyword or phrase
/// and get relevant information. It can be used as a way to navigate through an app via search
/// queries.
///
/// A docked search bar shows the results of the search in a bounded table below its field while
/// the app has it [expanded](Self::docked): its [children](ParentElement), such as list items,
/// under a divider, in a column that scrolls, at least 240 dp tall and at most two thirds of the
/// window, and no lower than the keyboard or the bottom of the safe area. The table hangs in an
/// overlay over what is under the search bar, which takes no room for it. A touch outside the
/// search bar and its results asks the app to collapse it as the finger goes down, and goes on to
/// what it is on. It is an alternative to a full-screen search on a large screen.
///
/// A [full-screen](Self::full_screen) search bar fills the element it is in while the app has it
/// expanded, with its field, square, at the top and its results under it, as
/// Compose's `SearchBar` does, so the app gives it an element that takes the screen, under the
/// status bar.
///
/// The field asks the app to expand the search bar when it gains focus, as a tap on it gives it,
/// and back asks the app to collapse it. Once the app collapses it, the field loses focus, which
/// hides the keyboard. The user searches with the keyboard's search key, which the app hears of as
/// a [`TextInputEvent::Submit`](gpui::android::TextInputEvent::Submit) of its state.
///
/// An [inline](Self::inline) search bar is only its field, which never expands, as a filter at the
/// top of a list is.
///
/// The search bar is 360 dp wide unless the app's style sizes it, at most 720 dp, and its field is
/// 56 dp tall, round at its ends while it is collapsed. Accessibility services are told the field
/// is "Search", and while the results are shown that it has "Suggestions below", in the user's
/// language.
#[derive(IntoElement)]
#[must_use]
pub struct SearchBar {
	id: ElementId,
	state: Entity<TextInputState>,
	expanded: bool,
	expansion: Expansion,
	on_expanded_change: Option<ExpandedChange>,
	placeholder: Option<SharedString>,
	leading_icon: Option<AnyElement>,
	trailing_icon: Option<AnyElement>,
	disabled: bool,
	configure_input: Option<ConfigureInput>,
	results: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for SearchBar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("SearchBar")
			.field("id", &self.id)
			.field("state", &self.state)
			.field("expanded", &self.expanded)
			.field("expansion", &self.expansion)
			.field("placeholder", &self.placeholder)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl SearchBar {
	/// A docked search bar whose field edits `state`, which shows its results while it is
	/// `expanded`, and calls `on_expanded_change` with whether the user asks for it to be expanded.
	/// Its `id` keeps whether it was expanded, so that its field loses focus as it collapses.
	pub fn docked(
		id: impl Into<ElementId>, state: &Entity<TextInputState>, expanded: bool,
		on_expanded_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			expanded,
			on_expanded_change: Some(Rc::new(on_expanded_change)),
			..Self::inline(id, state)
		}
	}

	/// A full-screen search bar whose field edits `state`, which fills the element it is in and
	/// shows its results while it is `expanded`, and calls `on_expanded_change` with whether the
	/// user asks for it to be expanded. Its `id` keeps whether it was expanded, so that its field
	/// loses focus as it collapses.
	pub fn full_screen(
		id: impl Into<ElementId>, state: &Entity<TextInputState>, expanded: bool,
		on_expanded_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
	) -> Self {
		Self {
			expansion: Expansion::FullScreen,
			..Self::docked(id, state, expanded, on_expanded_change)
		}
	}

	/// A search bar whose field edits `state` and that never expands, so it shows none of its
	/// children.
	pub fn inline(id: impl Into<ElementId>, state: &Entity<TextInputState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			expanded: false,
			expansion: Expansion::Docked,
			on_expanded_change: None,
			placeholder: None,
			leading_icon: None,
			trailing_icon: None,
			disabled: false,
			configure_input: None,
			results: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The text that the field shows while it is empty.
	pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
		self.placeholder = Some(placeholder.into());
		self
	}

	/// The icon at the start of the field, typically a magnifying glass, or a button that goes
	/// back.
	pub fn leading_icon(mut self, icon: impl IntoElement) -> Self {
		self.leading_icon = Some(icon.into_any_element());
		self
	}

	/// The icon at the end of the field, such as a button that clears it.
	pub fn trailing_icon(mut self, icon: impl IntoElement) -> Self {
		self.trailing_icon = Some(icon.into_any_element());
		self
	}

	/// Whether the field is disabled: it does not respond to user input, so a docked search bar
	/// never asks to expand, and its text, placeholder and a text in an icon's place are in the
	/// theme's on surface color at 38% of its opacity, and it appears disabled to accessibility
	/// services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// Has `configure` change the field's input once the search bar has set it up, for what the
	/// search bar does not set itself, such as [autofill hints](TextInput::autofill_hints) or a
	/// [test tag](AccessibleElement::test_tag). What it sets takes the place of what the search
	/// bar set.
	pub fn configure_input(
		mut self, configure: impl FnOnce(TextInput) -> TextInput + 'static,
	) -> Self {
		self.configure_input = Some(Box::new(configure));
		self
	}
}

impl Styled for SearchBar {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for SearchBar {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for SearchBar {}

impl ParentElement for SearchBar {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.results.extend(elements);
	}
}

/// What a search bar keeps between renders: the app's latest handler, whether the app had it
/// expanded, and what asks for it to be expanded as its field gains focus.
struct Coupling {
	change: ExpandedChange,
	expanded: bool,
	_focus: Subscription,
}

impl Coupling {
	/// Keeps by `id` what couples the field, which `field` focuses, to the app's latest `change`,
	/// and takes focus from the field once the app collapses the search bar.
	fn keep(
		id: ElementId, field: &FocusHandle, change: &ExpandedChange, expanded: bool,
		window: &mut Window, cx: &mut App,
	) {
		let coupling = window.use_keyed_state(id, cx, |window, cx| {
			Self::new(field, Rc::clone(change), expanded, window, cx)
		});
		let was_expanded = coupling.update(cx, |coupling, _| {
			coupling.change = Rc::clone(change);
			mem::replace(&mut coupling.expanded, expanded)
		});
		if was_expanded && !expanded && field.is_focused(window) {
			window.blur(cx);
		}
	}

	fn new(
		field: &FocusHandle, change: ExpandedChange, expanded: bool, window: &mut Window,
		cx: &mut Context<Self>,
	) -> Self {
		let focus = cx.on_focus(field, window, |coupling, window, cx| {
			if !coupling.expanded {
				(coupling.change)(&true, window, cx);
			}
		});
		Self {
			change,
			expanded,
			_focus: focus,
		}
	}
}

/// What a docked search bar keeps to hang its results under its field: how wide it is, where its
/// bottom is in the window while it is expanded, and whether a finger went down on its field while
/// they were shown.
struct Dropdown {
	width: Entity<LaidOutWidth>,
	bottom: Entity<BarBottom>,
	down: Entity<DownWhileShown>,
}

/// Where in the window the host laid out the bottom of an expanded docked search bar, once it has.
struct BarBottom(Option<Pixels>);

impl RenderOnce for SearchBar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let expanded = self.expanded;
		let change = self.on_expanded_change;
		if let Some(change) = &change {
			let field = self.state.read(cx).focus_handle().clone();
			Coupling::keep(self.id.clone(), &field, change, expanded, window, cx);
		}
		let dropdown = (change.is_some() && self.expansion == Expansion::Docked)
			.then(|| Dropdown::new(self.id.clone(), window, cx));
		let full_screen = expanded && self.expansion == Expansion::FullScreen;

		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let strings = window.host_strings();
		let label = strings.search.clone();
		let suggestions = expanded.then(|| strings.suggestions_available.clone());
		let beside = |icon: Option<&AnyElement>| match icon {
			Some(_) => ICON_OFFSET + MINIMUM_INTERACTIVE_SIZE,
			None => PADDING,
		};
		let dimmed = Hsla::from(scheme.on_surface).alpha(DISABLED_OPACITY);
		let content = |color: Rgba| if self.disabled { dimmed } else { color.into() };
		let input = text_input(&self.state)
			.hint(self.placeholder.unwrap_or_default())
			.hint_color(content(scheme.on_surface_variant))
			.ime_action(ImeAction::Search)
			.disabled(self.disabled)
			.cursor_color(scheme.primary)
			.selection_color(Hsla::from(scheme.primary).alpha(SELECTION_OPACITY))
			.flex_1()
			.min_w(px(0.))
			.py(px(PADDING))
			.pl(px(beside(self.leading_icon.as_ref())))
			.pr(px(beside(self.trailing_icon.as_ref())))
			.text_color(content(scheme.on_surface))
			.type_style(theme.typography.body_large)
			.accessibility(|a| {
				let a = a.label(label);
				match suggestions {
					Some(suggestions) => a.state_description(suggestions),
					None => a,
				}
			})
			.merged(self.interactivity)
			.when_some(self.configure_input, |input, configure| configure(input));
		let round = px(HEIGHT / 2.);
		let docked = theme.shapes.extra_large;
		let bar = div()
			.relative()
			.flex()
			.min_h(px(HEIGHT))
			.bg(scheme.surface_container_high)
			.map(|bar| {
				if full_screen {
					bar
				} else if expanded {
					bar.rounded_t(docked)
				} else {
					bar.rounded(round)
				}
			})
			.child(input)
			.children(self.leading_icon.map(|icon| {
				icon_box(icon, content(scheme.on_surface))
					.left(px(ICON_OFFSET))
					.id("leading")
			}))
			.children(self.trailing_icon.map(|icon| {
				icon_box(icon, content(scheme.on_surface_variant))
					.right(px(ICON_OFFSET))
					.id("trailing")
			}))
			.when_some(dropdown.as_ref().filter(|_| expanded), |bar, dropdown| {
				DownWhileShown::keep(bar, true, &dropdown.down)
			});
		let mut root = div()
			.id(self.id)
			.flex()
			.flex_col()
			.w(px(WIDTH))
			.max_w(px(MAX_WIDTH));
		root.style().refine(&self.style);
		let root = root
			.child(bar)
			.when_some(dropdown.as_ref(), |root, dropdown| {
				root.on_layout(keep_width(dropdown.width.clone()))
			});
		let Some(change) = change.filter(|_| expanded) else {
			return root;
		};
		let back = Rc::clone(&change);
		let root = root.on_back(move |_, window, cx| back(&false, window, cx));
		match dropdown {
			Some(dropdown) => dropdown.hang(root, self.results, &scheme, change, window, cx),
			None => fill(root, self.results, &scheme),
		}
	}
}

/// `root`, an expanded full-screen search bar, filling the element it is in, with the results of
/// `items` under its field.
fn fill(root: Stateful<Div>, items: Vec<AnyElement>, scheme: &ColorScheme) -> Stateful<Div> {
	let results = results(items, |list| list.flex_1().min_h(px(0.)), scheme);
	root.size_full()
		.max_w(relative(1.))
		.child(fading(results.flex_1().min_h(px(0.))))
}

impl Dropdown {
	fn new(id: ElementId, window: &mut Window, cx: &mut App) -> Self {
		window.with_id(id, |window| Self {
			width: window.use_keyed_state("width", cx, |_, _| LaidOutWidth(None)),
			bottom: window.use_keyed_state("bottom", cx, |_, _| BarBottom(None)),
			down: window.use_keyed_state("down", cx, |_, _| DownWhileShown::default()),
		})
	}

	/// `root`, an expanded docked search bar, with the results of `items` hanging below its field in
	/// an overlay, as wide as the bar, with as much room as there is above the keyboard and the
	/// bottom of the safe area once the bar's bottom is known, which asks the app with `change` to
	/// collapse the bar on a touch outside it and the bar.
	fn hang(
		self, root: Stateful<Div>, items: Vec<AnyElement>, scheme: &ColorScheme,
		change: ExpandedChange, window: &Window, cx: &App,
	) -> Stateful<Div> {
		let window_height = window.viewport_size().height;
		let mut most = window_height * RESULTS_MAX_SHARE;
		if let Some(bottom) = self.bottom.read(cx).0 {
			let covered = window
				.safe_area_insets()
				.bottom
				.max(window.keyboard_inset());
			most = most.min((window_height - bottom - covered - px(DIVIDER)).max(px(0.)));
		}
		let corner = Theme::global(cx).shapes.extra_large;
		let bounded =
			|list: Stateful<Div>| list.min_h(px(RESULTS_MIN_HEIGHT).min(most)).max_h(most);
		let results = results(items, bounded, scheme)
			.rounded_b(corner)
			.when_some(self.width.read(cx).0, |results, width| results.w(px(width)));
		let Self { bottom, down, .. } = self;
		let hanging = overlay()
			.anchor(AnchorSide::Bottom, AnchorAlign::Start)
			.flex()
			.flex_col()
			.items_start()
			.on_click_outside(move |_, window, cx| {
				if !DownWhileShown::take(&down, cx) {
					change(&false, window, cx);
				}
			})
			.child(results);
		root.on_layout_in_window(move |bounds, _, cx| {
			bottom.update(cx, |bottom, cx| {
				if bottom.0 != Some(bounds.bottom()) {
					bottom.0 = Some(bounds.bottom());
					cx.notify();
				}
			});
		})
		.child(fading(hanging))
	}
}

/// What a search bar shows under its field while it is expanded: a divider, and `items` under it in
/// a column that scrolls, which `sized` sizes, on the bar's container color.
fn results(
	items: Vec<AnyElement>, sized: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
	scheme: &ColorScheme,
) -> Stateful<Div> {
	let list = div()
		.id("list")
		.flex()
		.flex_col()
		.overflow_y_scroll()
		.child(div().flex().flex_col().flex_none().children(items));
	div()
		.id("results")
		.flex()
		.flex_col()
		.bg(scheme.surface_container_high)
		.child(div().h(px(DIVIDER)).bg(scheme.outline))
		.child(sized(list))
}

/// `element`, fading in as it enters and out as it exits.
fn fading<E: TransitionElement>(element: E) -> E {
	element
		.transition(Animated::Opacity, Timing::tween(FADE, FADING))
		.entrance(|style| style.opacity(0.))
		.exit(|style| style.opacity(0.))
}
