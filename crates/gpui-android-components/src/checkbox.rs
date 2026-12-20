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
	AccessibleElement, Animated, RippleElement, Role, StrokeTrim, Toggled, TouchTargetElement,
	TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, BorderStyle, Bounds, ClickEvent, ElementId, Hsla, Interactivity, LineCap, Path,
	PathBuilder, PathStyle, Pixels, ReadGlobal, SharedString, StrokeOptions, StyleRefinement,
	Window, canvas, div, point, px, quad, transparent_black,
};

use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, drawn_box, interactive_box};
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
#[derive(Debug, IntoElement)]
#[must_use]
pub struct Checkbox {
	checkbox: TriStateCheckbox,
}

impl Checkbox {
	/// A checkbox checked if `checked` is, which accessibility services read as `label` once it is
	/// given [`Checkbox::on_change`].
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
		Self {
			checkbox: TriStateCheckbox::new(id, label, checked.into()),
		}
	}

	/// Called with the state that the checkbox is to have when it is clicked. Without it, the
	/// checkbox is only drawn: it takes no touches and tells accessibility services nothing, as
	/// where something else around it, such as a toggleable list item, takes its input and tells
	/// it its state.
	pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		let toggled = self.checkbox.state == Toggled::False;
		self.checkbox = self
			.checkbox
			.on_click(move |_, window, cx| handler(&toggled, window, cx));
		self
	}

	/// Whether the checkbox is disabled: it takes no touches, looks so and is told so to
	/// accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.checkbox = self.checkbox.disabled(disabled);
		self
	}
}

impl Styled for Checkbox {
	fn style(&mut self) -> &mut StyleRefinement {
		self.checkbox.style()
	}
}

impl InteractiveElement for Checkbox {
	fn interactivity(&mut self) -> &mut Interactivity {
		self.checkbox.interactivity()
	}
}

impl StatefulInteractiveElement for Checkbox {}

impl RenderOnce for Checkbox {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		self.checkbox
	}
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// [Material Design checkbox](https://m3.material.io/components/checkbox/overview) that is
/// checked, not checked, or [mixed](Toggled::Mixed): partly checked, as a checkbox is that stands
/// for a group of options of which some are checked and some not.
///
/// It is drawn, laid out and told to accessibility services as a [`Checkbox`] is, with whether it
/// is checked, not checked or partly, and a mixed one is drawn as a checked one is, with a dash in
/// place of the check, into which the check folds. It takes touches once it is given
/// [`on_click`](Self::on_click), and the app gives it the state it moves to, as one that checks
/// or clears the options it stands for does.
#[derive(IntoElement)]
#[must_use]
pub struct TriStateCheckbox {
	id: ElementId,
	label: SharedString,
	state: Toggled,
	on_click: Option<ClickHandler>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for TriStateCheckbox {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TriStateCheckbox")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("state", &self.state)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl TriStateCheckbox {
	/// A checkbox in `state`, which accessibility services read as `label` once it is given
	/// [`on_click`](Self::on_click).
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, state: Toggled) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			state,
			on_click: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when the checkbox is clicked. Without it, the checkbox is only drawn, as a
	/// [`Checkbox`] without [`on_change`](Checkbox::on_change) is.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether the checkbox is disabled: it takes no touches, looks so and is told so to
	/// accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	fn colors(&self, scheme: &ColorScheme) -> Colors {
		let checked = self.state != Toggled::False;
		let disabled = Hsla::from(scheme.on_surface).alpha(DISABLED_OPACITY);
		let (fill, outline) = match (checked, self.disabled) {
			(true, false) => (scheme.primary.into(), transparent_black()),
			(false, false) => (transparent_black(), scheme.on_surface_variant.into()),
			(true, true) => (disabled, transparent_black()),
			(false, true) => (transparent_black(), disabled),
		};
		Colors {
			check: if checked {
				scheme.on_primary.into()
			} else {
				transparent_black()
			},
			fill,
			outline,
		}
	}
}

impl Styled for TriStateCheckbox {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TriStateCheckbox {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TriStateCheckbox {}

impl RenderOnce for TriStateCheckbox {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let colors = self.colors(&scheme);
		let stroke = floored(STROKE_WIDTH, window.scale_factor());
		let checked = self.state != Toggled::False;
		let check = if checked { 1. } else { 0. };
		let dash = if self.state == Toggled::Mixed { 1. } else { 0. };
		// A change moves with the transitions that the drawing had before it, so each state has the
		// timing of the change away from it.
		let timing = if checked {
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
				window.paint_path(check_path(bounds, check, dash, stroke), colors.check);
			},
		)
		.flex_none()
		.size(px(CHECKBOX_SIZE))
		.when(!self.disabled, |drawing| {
			drawing.transition(Animated::Drawing, timing)
		});
		let Some(on_click) = self.on_click else {
			return drawn_box(&self.style, CHECKBOX_PADDING)
				.merged(self.interactivity)
				.child(drawing)
				.into_any_element();
		};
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
					.checked(self.state)
					.disabled(self.disabled)
			})
			.when(!self.disabled, |container| {
				container
					.ripple(state::ripple(Hsla::from(scheme.on_surface)))
					.on_click(on_click)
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
/// from its left end, and folded `dash` of the way into a dash across the box's middle, as
/// Compose's `crossCenterGravitation` folds it.
fn check_path(bounds: Bounds<Pixels>, fraction: f32, dash: f32, width: f32) -> Path {
	let size = f32::from(bounds.size.width);
	let folded = |at: f32, middle: f32| at + (middle - at) * dash;
	let at = |x: f32, y: f32| bounds.origin + point(px(x * size), px(folded(y, 0.5) * size));
	let options = StrokeOptions {
		line_width: width,
		line_cap: LineCap::Square,
		..StrokeOptions::default()
	};
	let mut builder = PathBuilder::default()
		.with_style(PathStyle::Stroke(options))
		.trim(0., fraction);
	builder.move_to(at(0.2, 0.5));
	builder.line_to(at(folded(0.4, 0.5), 0.7));
	builder.line_to(at(0.8, 0.3));
	builder.build().expect("a checkbox's bounds are finite")
}
