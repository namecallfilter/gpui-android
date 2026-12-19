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

//! Material's docked search bar: a field with the results of the search under it.

use std::rc::Rc;
use std::time::Duration;
use std::{fmt, mem};

use gpui::android::{
	AccessibleElement, Animated, BackHandlingElement, CubicBezier, ImeAction, TextInput,
	TextInputState, Timing, TransitionElement, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ElementId, Entity, FocusHandle, Hsla, Interactivity, ReadGlobal, Refineable,
	Rgba, SharedString, StyleRefinement, Subscription, Window, div, px,
};

use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement};
use crate::text_field::{ConfigureInput, icon_box};
use crate::{Theme, TypeStyleExt};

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

/// [Material Design search](https://m3.material.io/components/search/overview).
///
/// A search bar represents a floating search field that allows users to enter a keyword or phrase
/// and get relevant information. It can be used as a way to navigate through an app via search
/// queries.
///
/// A docked search bar shows the results of the search in a bounded table below its field while
/// the app has it [expanded](Self::docked): its [children](ParentElement), such as list items,
/// under a divider, in a column that scrolls, at least 240 dp tall and at most two thirds of the
/// window. It is an alternative to a full-screen search on a large screen.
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

	/// A search bar whose field edits `state` and that never expands, so it shows none of its
	/// children.
	pub fn inline(id: impl Into<ElementId>, state: &Entity<TextInputState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			expanded: false,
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

impl RenderOnce for SearchBar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let expanded = self.expanded;
		let change = self.on_expanded_change;
		if let Some(change) = &change {
			let field = self.state.read(cx).focus_handle().clone();
			let coupling = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
				Coupling::new(&field, Rc::clone(change), expanded, window, cx)
			});
			let was_expanded = coupling.update(cx, |coupling, _| {
				coupling.change = Rc::clone(change);
				mem::replace(&mut coupling.expanded, expanded)
			});
			if was_expanded && !expanded && field.is_focused(window) {
				window.blur(cx);
			}
		}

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
		let container = scheme.surface_container_high;
		let bar = div()
			.relative()
			.flex()
			.min_h(px(HEIGHT))
			.bg(container)
			.map(|bar| {
				if expanded {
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
			}));
		let results = expanded.then(|| {
			div()
				.id("results")
				.flex()
				.flex_col()
				.bg(container)
				.rounded_b(docked)
				.transition(Animated::Opacity, Timing::tween(FADE, FADING))
				.entrance(|style| style.opacity(0.))
				.exit(|style| style.opacity(0.))
				.child(div().h(px(DIVIDER)).bg(scheme.outline))
				.child(list(self.results, window))
		});
		let mut root = div()
			.id(self.id)
			.flex()
			.flex_col()
			.w(px(WIDTH))
			.max_w(px(MAX_WIDTH));
		root.style().refine(&self.style);
		root.child(bar)
			.children(results)
			.when_some(change.filter(|_| expanded), |root, change| {
				root.on_back(move |_, window, cx| change(&false, window, cx))
			})
	}
}

fn list(results: Vec<AnyElement>, window: &Window) -> impl IntoElement {
	let most = window.viewport_size().height * RESULTS_MAX_SHARE;
	div()
		.id("list")
		.flex()
		.flex_col()
		.overflow_y_scroll()
		.min_h(px(RESULTS_MIN_HEIGHT).min(most))
		.max_h(most)
		.children(results)
}
