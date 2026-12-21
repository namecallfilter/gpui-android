// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Tooltip.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/BasicTooltip.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/PlainTooltipTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/RichTooltipTokens.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! Material's tooltips: plain and rich, the box that shows one over the element it is about, and
//! their state.

use std::fmt;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, AnchorAlign, AnchorSide, Animated, BackHandlingElement, FocusWithinElement,
	GestureElement, LiveRegion, StyledExt, TransitionElement, WindowExt, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Entity, Global, Interactivity, Pixels, ReadGlobal, Refineable,
	StyleRefinement, Task, WeakEntity, Window, div, px,
};

use crate::interactive::MergedElement;
use crate::{Theme, TypeStyle, TypeStyleExt};

const SPACING: f32 = 4.;
const MIN_WIDTH: f32 = 40.;
const MIN_HEIGHT: f32 = 24.;
const PLAIN_MAX_WIDTH: f32 = 200.;
const PLAIN_PADDING_X: f32 = 8.;
const PLAIN_PADDING_Y: f32 = 4.;
const RICH_MAX_WIDTH: f32 = 320.;
const RICH_PADDING_X: f32 = 16.;
const TITLE_BASELINE: f32 = 28.;
const TEXT_BASELINE: f32 = 24.;
const TEXT_BOTTOM_PADDING: f32 = 16.;
const ACTION_MIN_HEIGHT: f32 = 36.;
const ACTION_BOTTOM_PADDING: f32 = 8.;
const RICH_ELEVATION: f32 = 3.;
const HIDDEN_SCALE: f32 = 0.8;
const DURATION: Duration = Duration::from_millis(1500);
/// Roboto ascent and descent fractions of font size.
const ASCENT: f32 = 0.928;
const DESCENT: f32 = 0.244;

/// Whether a [`TooltipBox`]'s tooltip is shown, which the box shows on a long press of the element
/// it is about and while a mouse hovers over it, and the app with [`show`](Self::show).
///
/// Only one tooltip is shown at a time: showing one hides the one that was shown.
#[derive(Debug)]
pub struct TooltipState {
	visible: bool,
	persistent: bool,
	duration: Duration,
	/// What hides a tooltip that is not persistent once it has been shown for a while.
	hiding: Option<Task<()>>,
}

/// The tooltip that was shown last, which another hides as it shows: Compose's
/// `BasicTooltipDefaults.GlobalMutatorMutex`.
#[derive(Default)]
struct Shown(Option<WeakEntity<TooltipState>>);

impl Global for Shown {}

impl TooltipState {
	/// The state of a hidden tooltip. A `persistent` one stays shown until it is dismissed, by a
	/// tap outside it, back or [`dismiss`](Self::dismiss), as a tooltip with an action should,
	/// and one that is not hides itself 1.5 s after it is shown unless it is given another
	/// [`duration`](Self::duration), or sooner, as a touch goes down outside it.
	#[must_use]
	pub fn new(persistent: bool) -> Self {
		Self {
			visible: false,
			persistent,
			duration: DURATION,
			hiding: None,
		}
	}

	/// Has a tooltip that is not persistent hide itself `duration` after it is shown, at once for
	/// zero, instead of 1.5 s. A persistent tooltip stays shown whatever its duration.
	#[must_use]
	pub fn duration(mut self, duration: Duration) -> Self {
		self.duration = duration;
		self
	}

	/// Whether the tooltip is shown.
	#[must_use]
	pub fn is_visible(&self) -> bool {
		self.visible
	}

	/// Whether the tooltip stays shown until it is dismissed.
	#[must_use]
	pub fn is_persistent(&self) -> bool {
		self.persistent
	}

	/// Shows the tooltip, and hides the one that was shown, if another was. A tooltip that is not
	/// persistent hides itself its [`duration`](Self::duration) later.
	///
	/// # Panics
	///
	/// Panics if the tooltip is not persistent and the time that is its duration from now is later
	/// than an [`Instant`](std::time::Instant) can hold.
	pub fn show(&mut self, cx: &mut Context<Self>) {
		self.show_hiding(!self.persistent, cx);
	}

	/// Hides the tooltip.
	pub fn dismiss(&mut self, cx: &mut Context<Self>) {
		self.hiding = None;
		if self.visible {
			self.visible = false;
			cx.notify();
		}
	}

	/// Shows the tooltip, and hides it its duration later if `hides`.
	fn show_hiding(&mut self, hides: bool, cx: &mut Context<Self>) {
		let this = cx.weak_entity();
		let shown = cx.default_global::<Shown>().0.replace(this.clone());
		if let Some(shown) = shown.filter(|shown| *shown != this) {
			// A tooltip that is gone is hidden already.
			let _ = shown.update(cx, TooltipState::dismiss);
		}
		let duration = self.duration;
		self.hiding = hides.then(|| {
			cx.spawn(async move |state, cx| {
				cx.background_executor().timer(duration).await;
				// A tooltip that is gone is hidden already.
				let _ = state.update(cx, TooltipState::dismiss);
			})
		});
		if !self.visible {
			self.visible = true;
			cx.notify();
		}
	}
}

/// [Material Design tooltip](https://m3.material.io/components/tooltips/overview).
///
/// Tooltips provide a descriptive message for an anchor and can be used to call the user's
/// attention to it.
///
/// The box is the element it is about, its anchor: its children. A long press of the anchor, or of
/// a button in it, which then makes no click, and an accessibility service's, shows the tooltip,
/// and a mouse that hovers over the anchor shows it until the mouse leaves, or for as long as it is
/// persistent. A tooltip that is not persistent is also shown while an element in the anchor has
/// keyboard focus, until focus leaves the anchor, and Escape dismisses a tooltip while focus is in
/// the anchor or in the tooltip. While its state is visible, the tooltip is in a layer above the
/// window's content, centered 4 dp above the anchor, or below it where there is no room above. It
/// grows to its size and fades in as it appears, with the theme's fast spatial and fast effects
/// motions, and shrinks and fades out as it goes.
///
/// The box is as big as its anchor unless the app's style or the box's parent makes it bigger, as a
/// parent that stretches its children does, as a flex column does across it and a flex row down it
/// unless it is told otherwise; the box then centers the anchor in itself, and the tooltip is
/// centered over the box and shown by a long press anywhere in it. The style that the app gives the
/// box is its own.
///
/// A touch that goes down outside a tooltip that is not persistent dismisses it as it goes down,
/// and goes on to what it is on, which it taps or scrolls as it would were no tooltip shown. A
/// persistent tooltip takes all input while it is shown: a tap outside it or back dismisses it, and
/// the tap goes to nothing else. Accessibility services are offered the anchor's long press
/// labelled "Show tooltip", and told the tooltip is a pane titled "Tooltip", each in the user's
/// language, and read it as it appears.
#[derive(IntoElement)]
#[must_use]
pub struct TooltipBox {
	state: Entity<TooltipState>,
	tooltip: AnyElement,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for TooltipBox {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TooltipBox")
			.field("state", &self.state)
			.finish_non_exhaustive()
	}
}

impl TooltipBox {
	/// A box whose tooltip is `tooltip`, typically a [`PlainTooltip`] or a [`RichTooltip`], shown
	/// while `state` is visible.
	pub fn new(state: &Entity<TooltipState>, tooltip: impl IntoElement) -> Self {
		Self {
			state: state.clone(),
			tooltip: tooltip.into_any_element(),
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl Styled for TooltipBox {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TooltipBox {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TooltipBox {}

impl ParentElement for TooltipBox {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl RenderOnce for TooltipBox {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			state,
			tooltip,
			children,
			style,
			interactivity,
		} = self;
		let tooltip_state = state.read(cx);
		let (visible, persistent) = (tooltip_state.visible, tooltip_state.persistent);
		let pressed = state.clone();
		let hovered = state.clone();
		let focused = state.clone();
		let escaped = state.clone();
		let mut anchor = div()
			.id(("tooltip-box", state.entity_id().as_u64()))
			.flex()
			.items_center()
			.justify_center()
			.tab_stop(false)
			.on_long_press(move |_, _, cx| pressed.update(cx, TooltipState::show))
			.accessibility(|a| a.long_press_label(window.host_strings().show_tooltip.clone()))
			.on_hover(move |hovering, _, cx| {
				hovered.update(cx, |state, cx| {
					if *hovering {
						state.show_hiding(/* hides= */ false, cx);
					} else if !state.persistent {
						state.dismiss(cx);
					}
				});
			})
			.when(!persistent, |anchor| {
				anchor.on_focus_within(move |within, _, cx| {
					focused.update(cx, |state, cx| {
						if *within {
							state.show_hiding(/* hides= */ false, cx);
						} else {
							state.dismiss(cx);
						}
					});
				})
			})
			.children(children)
			.when(visible, |anchor| {
				anchor
					.capture_key_down(move |event, _, cx| {
						if event.keystroke.key == "escape" {
							escaped.update(cx, TooltipState::dismiss);
							cx.stop_propagation();
						}
					})
					.child(layer(&state, persistent, tooltip, window, cx))
			});
		anchor.style().refine(&style);
		anchor.merged(interactivity)
	}
}

/// The layer that shows `tooltip` over its anchor, which a touch outside it dismisses, and which
/// takes all input if `persistent`.
fn layer(
	state: &Entity<TooltipState>, persistent: bool, tooltip: AnyElement, window: &Window, cx: &App,
) -> impl IntoElement {
	let motion = &Theme::global(cx).motion;
	let pane_title = window.host_strings().tooltip.clone();
	let layer = overlay()
		.anchor(AnchorSide::Top, AnchorAlign::Center)
		.flex()
		.flex_col()
		.items_start()
		.transition(Animated::Scale, motion.fast_spatial)
		.transition(Animated::Opacity, motion.fast_effects)
		.entrance(|style| style.scale(HIDDEN_SCALE).opacity(0.))
		.exit(|style| style.scale(HIDDEN_SCALE).opacity(0.))
		.child(
			div()
				.py(px(SPACING))
				.accessibility(|a| a.pane_title(pane_title).live_region(LiveRegion::Assertive))
				.child(tooltip),
		);
	let outside = state.clone();
	let layer = layer.on_click_outside(move |_, _, cx| outside.update(cx, TooltipState::dismiss));
	if !persistent {
		return layer;
	}
	let back = state.clone();
	layer
		.modal()
		.on_back(move |_, _, cx| back.update(cx, TooltipState::dismiss))
}

/// [Material Design plain tooltip](https://m3.material.io/components/tooltips/overview).
///
/// Plain tooltip that provides a descriptive message.
///
/// Usually used with [`TooltipBox`]. Its children, typically a short text, are in the theme's
/// `body_small` and inverse on surface color, padded 8 dp at the sides and 4 dp above and below, in
/// a box on the theme's inverse surface color with its extra small corners, at least 40 dp wide and
/// 24 dp tall and at most 200 dp wide. The style that the app gives the tooltip is the box's.
#[derive(IntoElement, Default)]
#[must_use]
pub struct PlainTooltip {
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for PlainTooltip {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("PlainTooltip").finish_non_exhaustive()
	}
}

impl PlainTooltip {
	/// A tooltip that shows the children that it is given.
	pub fn new() -> Self {
		Self::default()
	}
}

impl ParentElement for PlainTooltip {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for PlainTooltip {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for PlainTooltip {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for PlainTooltip {}

impl RenderOnce for PlainTooltip {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let mut tooltip = div()
			.min_w(px(MIN_WIDTH))
			.max_w(px(PLAIN_MAX_WIDTH))
			.min_h(px(MIN_HEIGHT))
			.px(px(PLAIN_PADDING_X))
			.py(px(PLAIN_PADDING_Y))
			.rounded(theme.shapes.extra_small)
			.bg(scheme.inverse_surface)
			.text_color(scheme.inverse_on_surface)
			.type_style(theme.typography.body_small)
			.children(self.children);
		tooltip.style().refine(&self.style);
		tooltip.merged(self.interactivity)
	}
}

/// [Material Design rich tooltip](https://m3.material.io/components/tooltips/overview).
///
/// Rich text tooltip that allows the user to pass in a title, text, and action. Tooltips are used
/// to provide a descriptive message.
///
/// Usually used with [`TooltipBox`]. Its children are its text, in the theme's `body_medium`,
/// under its [`title`](Self::title), in its `title_small`, both in the on surface variant color,
/// and over its [`action`](Self::action), in its `label_large` and primary color. They are padded
/// 16 dp at the sides in a box on the theme's surface container color with its medium corners,
/// raised 3 dp, at least 40 dp wide and 24 dp tall and at most 320 dp wide. The title's first
/// baseline is 28 dp below the top. The text's is 24 dp below the title, with 16 dp under the text,
/// if the tooltip has a title or an action, and the text is padded 4 dp above and below
/// otherwise. The action is at least 36 dp tall, with 8 dp under it. The style that the app gives
/// the tooltip is the box's.
#[derive(IntoElement, Default)]
#[must_use]
pub struct RichTooltip {
	title: Option<AnyElement>,
	action: Option<AnyElement>,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for RichTooltip {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("RichTooltip").finish_non_exhaustive()
	}
}

impl RichTooltip {
	/// A tooltip whose text is the children that it is given.
	pub fn new() -> Self {
		Self::default()
	}

	/// Shows `title` above the text.
	pub fn title(mut self, title: impl IntoElement) -> Self {
		self.title = Some(title.into_any_element());
		self
	}

	/// Shows `action`, typically a text button, under the text.
	pub fn action(mut self, action: impl IntoElement) -> Self {
		self.action = Some(action.into_any_element());
		self
	}
}

impl ParentElement for RichTooltip {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for RichTooltip {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for RichTooltip {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for RichTooltip {}

impl RenderOnce for RichTooltip {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let text = div()
			.type_style(typography.body_medium)
			.text_color(scheme.on_surface_variant)
			.children(self.children);
		let text = if self.title.is_none() && self.action.is_none() {
			text.py(px(PLAIN_PADDING_Y))
		} else {
			text.pt(from_baseline(TEXT_BASELINE, typography.body_medium))
				.pb(px(TEXT_BOTTOM_PADDING))
		};
		let mut tooltip = div()
			.flex()
			.flex_col()
			.min_w(px(MIN_WIDTH))
			.max_w(px(RICH_MAX_WIDTH))
			.min_h(px(MIN_HEIGHT))
			.px(px(RICH_PADDING_X))
			.rounded(theme.shapes.medium)
			.bg(scheme.surface_container)
			.elevation(px(RICH_ELEVATION))
			.when_some(self.title, |tooltip, title| {
				tooltip.child(
					div()
						.pt(from_baseline(TITLE_BASELINE, typography.title_small))
						.type_style(typography.title_small)
						.text_color(scheme.on_surface_variant)
						.child(title),
				)
			})
			.child(text)
			.when_some(self.action, |tooltip, action| {
				tooltip.child(
					div()
						.min_h(px(ACTION_MIN_HEIGHT))
						.pb(px(ACTION_BOTTOM_PADDING))
						.type_style(typography.label_large)
						.text_color(scheme.primary)
						.child(action),
				)
			});
		tooltip.style().refine(&self.style);
		tooltip.merged(self.interactivity)
	}
}

/// The space above a text of `style` that puts its first baseline `baseline` dp below the top of
/// that space, as Compose's `paddingFromBaseline` does. The host centers the font's height in each
/// line, as Compose's type scale does.
fn from_baseline(baseline: f32, style: TypeStyle) -> Pixels {
	let to_baseline = (style.line_height + style.size * (ASCENT - DESCENT)) / 2.;
	(px(baseline) - to_baseline).max(px(0.))
}
