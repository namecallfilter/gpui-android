// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SplitButton.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/HorizontalCenterOptically.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SplitButtonXSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SplitButtonSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SplitButtonMediumTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SplitButtonLargeTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SplitButtonXLargeTokens.kt`.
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

//! Material's split buttons.

use std::fmt;

use gpui::android::{AccessibleElement, Animated, TransitionElement, WindowExt};
use gpui::prelude::*;
use gpui::{App, Interactivity, ReadGlobal, SharedString, StyleRefinement, Window, div, px};

use crate::button::Button;
use crate::interactive::{ChangeHandler, MergedElement, interactive_box};
use crate::{ButtonSize, IconSlot, Theme, state};

const BETWEEN_SPACE: f32 = 2.;
const BUTTON_MIN_WIDTH: f32 = 48.;
/// Fraction of corner-radius asymmetry by which the trailing icon shifts optically toward smaller corners.
const CENTER_OPTICALLY_COEFFICIENT: f32 = 0.11;

#[derive(Debug, Clone, Copy)]
struct Metrics {
	leading_start_space: f32,
	leading_end_space: f32,
	trailing_space: f32,
	trailing_icon_size: f32,
	inner_corner: f32,
	inner_pressed_corner: f32,
}

impl Metrics {
	fn new(size: ButtonSize) -> Self {
		match size {
			ButtonSize::ExtraSmall => Self {
				leading_start_space: 12.,
				leading_end_space: 10.,
				trailing_space: 13.,
				trailing_icon_size: 22.,
				inner_corner: 4.,
				inner_pressed_corner: 8.,
			},
			ButtonSize::Small => Self {
				leading_start_space: 16.,
				leading_end_space: 12.,
				trailing_space: 13.,
				trailing_icon_size: 22.,
				inner_corner: 4.,
				inner_pressed_corner: 12.,
			},
			ButtonSize::Medium => Self {
				leading_start_space: 24.,
				leading_end_space: 24.,
				trailing_space: 15.,
				trailing_icon_size: 26.,
				inner_corner: 4.,
				inner_pressed_corner: 12.,
			},
			ButtonSize::Large => Self {
				leading_start_space: 48.,
				leading_end_space: 48.,
				trailing_space: 29.,
				trailing_icon_size: 38.,
				inner_corner: 8.,
				inner_pressed_corner: 20.,
			},
			ButtonSize::ExtraLarge => Self {
				leading_start_space: 64.,
				leading_end_space: 64.,
				trailing_space: 43.,
				trailing_icon_size: 50.,
				inner_corner: 12.,
				inner_pressed_corner: 20.,
			},
		}
	}

	/// The padding at the start and the end of the trailing button that moves its icon toward the
	/// smaller of its corners at its start, of radius `start`, and at its end, of radius `end`, so
	/// that the icon looks centered between them.
	fn centered_optically(self, start: f32, end: f32) -> (f32, f32) {
		let space = self.trailing_space;
		let offset = (CENTER_OPTICALLY_COEFFICIENT * (start - end)).clamp(-space, space);
		(space + offset, space - offset)
	}
}

/// [Material Design split button](https://m3.material.io/components/split-button/overview).
///
/// A split button is a pair of buttons 2 dp apart. The leading button performs a primary action,
/// and the trailing button, which shows an icon, performs a secondary action that is contextually
/// related to the primary action, such as opening a menu of more actions.
///
/// The leading button is a [`Button`], whose kind, size, [colors](Button::colors), label, icon,
/// handler and disabled state the split button keeps, and the trailing button is of the same kind,
/// size and colors and is disabled with it. The size, one of the five [`ButtonSize`]s, sets the buttons' height, padding, icons and
/// type style, and the corners where they meet. Each
/// button's corners where they meet round further while it is pressed. The trailing button is
/// checked or not: a checked one has full corners at both sides, as a button has at its ends, is
/// under the state layer of a pressed button, and is told checked to accessibility services, as
/// one whose menu is open is.
///
/// Choose the best split button for an action based on the amount of emphasis it needs: a filled
/// leading button for the highest emphasis, a tonal one for a middle ground, an elevated one for a
/// tonal one with a shadow, and an outlined one for medium emphasis. Material has no split button
/// of text buttons, and a text leading button gives one whose buttons have no containers.
///
/// The split button takes up a box at least 48 dp tall, in which its buttons are centered and as
/// tall as each other, and in which each takes touches in the 48 dp of the box's height around it.
/// The style that the app gives the split button is the box's, as [the crate's docs](crate) say,
/// and a width it gives the box widens the leading button. The style that it gives the leading
/// button is not used, nor is its [shape](Button::shape) or
/// [content padding](Button::content_padding).
#[derive(IntoElement)]
#[must_use]
pub struct SplitButton {
	leading: Button,
	label: SharedString,
	icon: IconSlot,
	checked: bool,
	on_change: Option<ChangeHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for SplitButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("SplitButton")
			.field("leading", &self.leading)
			.field("label", &self.label)
			.field("checked", &self.checked)
			.finish_non_exhaustive()
	}
}

impl SplitButton {
	/// A split button whose leading button is `leading` and whose trailing button shows `icon`,
	/// which accessibility services are told is `label`, and is `checked` or not.
	pub fn new(
		leading: Button, label: impl Into<SharedString>, icon: impl Into<IconSlot>, checked: bool,
	) -> Self {
		Self {
			leading,
			label: label.into(),
			icon: icon.into(),
			checked,
			on_change: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when the trailing button is clicked, with whether it is to be checked: the opposite
	/// of whether it is. The trailing button stays as the app renders it.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}
}

impl Styled for SplitButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for SplitButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for SplitButton {}

impl RenderOnce for SplitButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let motion = Theme::global(cx).motion.default_effects;
		let checked = self.checked;
		let (leading, trailing) = self.leading.split("trailing");
		let trailing = trailing
			.icon(self.icon)
			.when_some(self.on_change, |trailing, on_change| {
				trailing.on_click(move |_, window, cx| on_change(&!checked, window, cx))
			});
		let leading = leading.drawn(window, cx);
		let trailing = trailing.drawn(window, cx);
		let metrics = Metrics::new(leading.size);
		let line = f32::from(leading.metrics.type_style.line_height) * window.font_scale();
		let full = line.max(leading.metrics.height) / 2.;
		let leading_container = leading
			.container
			.min_w(px(BUTTON_MIN_WIDTH))
			.py(px(0.))
			.pl(px(metrics.leading_start_space))
			.pr(px(metrics.leading_end_space))
			.rounded(px(full))
			.rounded_tr(px(metrics.inner_corner))
			.rounded_br(px(metrics.inner_corner))
			.when(!leading.disabled, |container| {
				container.active(|style| {
					style
						.rounded_tr(px(metrics.inner_pressed_corner))
						.rounded_br(px(metrics.inner_pressed_corner))
				})
			})
			.children(leading.icon)
			.child(div().min_w(px(0.)).child(leading.label));
		let inner = if checked { full } else { metrics.inner_corner };
		let (start, end) = metrics.centered_optically(inner, full);
		let (pressed_start, pressed_end) =
			metrics.centered_optically(metrics.inner_pressed_corner, full);
		let colors = &trailing.colors;
		let layered = |color| state::pressed_layer(color, colors.content);
		let trailing_container = trailing
			.container
			.flex_none()
			.min_w(px(BUTTON_MIN_WIDTH))
			.py(px(0.))
			.pl(px(start))
			.pr(px(end))
			.rounded(px(full))
			.rounded_tl(px(inner))
			.rounded_bl(px(inner))
			.when(checked, |container| {
				container
					.bg(layered(colors.container))
					.when_some(colors.outline, |container, outline| {
						container.border_color(layered(outline))
					})
			})
			.when(!trailing.disabled, |container| {
				container.active(|style| {
					style
						.rounded_tl(px(metrics.inner_pressed_corner))
						.rounded_bl(px(metrics.inner_pressed_corner))
						.pl(px(pressed_start))
						.pr(px(pressed_end))
				})
			})
			.transition(Animated::CornerRadii, motion)
			.transition(Animated::Padding, motion)
			.accessibility(|a| a.label(self.label).checked(checked))
			.children(
				trailing
					.icon
					.map(|icon| icon.size(px(metrics.trailing_icon_size))),
			);
		let buttons = div()
			.flex()
			.flex_grow_1()
			.gap_x(px(BETWEEN_SPACE))
			.child(leading_container)
			.child(trailing_container);
		interactive_box(&self.style, 0., window)
			.id(leading.id)
			.child(buttons)
			.merged(self.interactivity)
	}
}
