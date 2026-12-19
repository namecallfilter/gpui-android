// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Checkbox.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/CheckboxTokens.kt`.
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

//! Material's checkbox.

use std::fmt;

use gpui::android::{
	AccessibleElement, Animated, RippleElement, Role, StrokeTrim, TouchTargetElement,
	TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, BorderStyle, Bounds, ElementId, Hsla, Interactivity, LineCap, Path, PathBuilder,
	PathStyle, Pixels, ReadGlobal, SharedString, StrokeOptions, StyleRefinement, Window, canvas,
	div, point, px, quad, transparent_black,
};

use crate::interactive::{
	ChangeHandler, MINIMUM_INTERACTIVE_SIZE, MergedElement, drawn_box, interactive_box,
};
use crate::{ColorScheme, Theme, state};

const STATE_LAYER_SIZE: f32 = 40.;
const CHECKBOX_SIZE: f32 = 20.;
const CHECKBOX_PADDING: f32 = 2.;
const RADIUS: f32 = 2.;
const STROKE_WIDTH: f32 = 2.;
const DISABLED_OPACITY: f32 = 0.38;

/// [Material Design checkbox](https://m3.material.io/components/checkbox/overview).
///
/// Checkboxes allow users to select one or more items from a set. Checkboxes can turn an option on
/// or off.
///
/// A checkbox with [`Checkbox::on_change`] takes up a box at least 48 dp square, with its box,
/// 20 dp square, in the middle, and takes touches in the 48 dp around its middle. The style the app
/// gives the checkbox is the box's, as [the crate's docs](crate) say. A checkbox without it is only
/// drawn, with 2 dp around its box, and the style the app gives it is its own, with the box in its
/// middle.
///
/// An accessibility service is told a checkbox with [`Checkbox::on_change`] is a checkbox, whether
/// it is checked and disabled, and its label.
#[derive(IntoElement)]
#[must_use]
pub struct Checkbox {
	id: ElementId,
	label: SharedString,
	checked: bool,
	on_change: Option<ChangeHandler>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for Checkbox {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Checkbox")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("checked", &self.checked)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl Checkbox {
	/// A checkbox checked if `checked` is, which accessibility services read as `label` once it is
	/// given [`Checkbox::on_change`].
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			checked,
			on_change: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called with the state that the checkbox is to have when it is clicked. Without it, the
	/// checkbox is only drawn: it takes no touches and tells accessibility services nothing, as
	/// where something else around it, such as a toggleable list item, takes its input and tells
	/// it its state.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}

	/// Whether the checkbox is disabled: it takes no touches, looks so and is told so to
	/// accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	fn colors(&self, scheme: &ColorScheme) -> Colors {
		let disabled = Hsla::from(scheme.on_surface).alpha(DISABLED_OPACITY);
		let (fill, outline) = match (self.checked, self.disabled) {
			(true, false) => (scheme.primary.into(), transparent_black()),
			(false, false) => (transparent_black(), scheme.on_surface_variant.into()),
			(true, true) => (disabled, transparent_black()),
			(false, true) => (transparent_black(), disabled),
		};
		Colors {
			check: if self.checked {
				scheme.on_primary.into()
			} else {
				transparent_black()
			},
			fill,
			outline,
		}
	}
}

impl Styled for Checkbox {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Checkbox {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Checkbox {}

impl RenderOnce for Checkbox {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let colors = self.colors(&scheme);
		let stroke = floored(STROKE_WIDTH, window.scale_factor());
		let check = if self.checked { 1. } else { 0. };
		// A change moves with the transitions that the drawing had before it, so each state has the
		// timing of the change away from it.
		let timing = if self.checked {
			theme.motion.fast_effects
		} else {
			theme.motion.default_spatial
		};
		let drawing = canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				window.paint_quad(quad(
					bounds,
					px(RADIUS),
					colors.fill,
					px(stroke),
					colors.outline,
					BorderStyle::default(),
				));
				window.paint_path(check_path(bounds, check, stroke), colors.check);
			},
		)
		.flex_none()
		.size(px(CHECKBOX_SIZE))
		.when(!self.disabled, |drawing| {
			drawing.transition(Animated::Drawing, timing)
		});
		let Some(on_change) = self.on_change else {
			return drawn_box(&self.style, CHECKBOX_PADDING)
				.merged(self.interactivity)
				.child(drawing)
				.into_any_element();
		};
		let toggled = !self.checked;
		let container = div()
			.id(self.id)
			.flex()
			.flex_none()
			.items_center()
			.justify_center()
			.size(px(STATE_LAYER_SIZE))
			.rounded(px(STATE_LAYER_SIZE / 2.))
			.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
			.accessibility(|a| {
				a.role(Role::Checkbox)
					.label(self.label)
					.checked(self.checked)
					.disabled(self.disabled)
			})
			.when(!self.disabled, |container| {
				container
					.ripple(state::ripple(Hsla::from(scheme.on_surface)))
					.on_click(move |_, window, cx| on_change(&toggled, window, cx))
			})
			.merged(self.interactivity)
			.child(drawing);
		interactive_box(&self.style, MINIMUM_INTERACTIVE_SIZE, window)
			.justify_center()
			.child(container)
			.into_any_element()
	}
}

#[derive(Clone, Copy)]
struct Colors {
	check: Hsla,
	fill: Hsla,
	outline: Hsla,
}

/// `width` dp to the whole device pixel at or under it, at `scale_factor` device pixels to the dp.
fn floored(width: f32, scale_factor: f32) -> f32 {
	(width * scale_factor).floor() / scale_factor
}

/// The check in the box in `bounds`, `width` dp wide with square caps, drawn `fraction` of the way
/// from its left end.
fn check_path(bounds: Bounds<Pixels>, fraction: f32, width: f32) -> Path {
	let size = f32::from(bounds.size.width);
	let at = |x: f32, y: f32| bounds.origin + point(px(x * size), px(y * size));
	let options = StrokeOptions {
		line_width: width,
		line_cap: LineCap::Square,
		..StrokeOptions::default()
	};
	let mut builder = PathBuilder::default()
		.with_style(PathStyle::Stroke(options))
		.trim(0., fraction);
	builder.move_to(at(0.2, 0.5));
	builder.line_to(at(0.4, 0.7));
	builder.line_to(at(0.8, 0.3));
	builder.build().expect("a checkbox's bounds are finite")
}
