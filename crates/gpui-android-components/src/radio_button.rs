// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/RadioButton.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/RadioButtonTokens.kt`.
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

//! Material's radio button.

use std::fmt;

use gpui::android::{
	AccessibleElement, Animated, RippleElement, Role, TouchTargetElement, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, BorderStyle, Bounds, ClickEvent, ElementId, Hsla, Interactivity, ReadGlobal, SharedString,
	StyleRefinement, Window, canvas, div, px, quad, size, transparent_black,
};

use crate::interactive::{MINIMUM_INTERACTIVE_SIZE, MergedElement, drawn_box, interactive_box};
use crate::{Theme, state};

const STATE_LAYER_SIZE: f32 = 40.;
const ICON_SIZE: f32 = 20.;
const RADIO_BUTTON_PADDING: f32 = 2.;
const DOT_SIZE: f32 = 12.;
const STROKE_WIDTH: f32 = 2.;
const DISABLED_OPACITY: f32 = 0.38;

/// [Material Design radio button](https://m3.material.io/components/radio-button/overview).
///
/// Radio buttons allow users to select one option from a set.
///
/// A radio button with [`RadioButton::on_click`] takes up a box at least 48 dp square, with its
/// ring, 20 dp across, in the middle, and takes touches in the 48 dp around its middle. The style
/// the app gives the radio button is the box's, as [the crate's docs](crate) say. A radio button
/// without it is only drawn, with 2 dp around its ring, and the style the app gives it is its own,
/// with the ring in its middle.
///
/// An accessibility service is told a radio button with [`RadioButton::on_click`] is a radio
/// button, whether it is selected and disabled, and its label.
#[derive(IntoElement)]
#[must_use]
pub struct RadioButton {
	id: ElementId,
	label: SharedString,
	selected: bool,
	on_click: Option<ClickHandler>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl fmt::Debug for RadioButton {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("RadioButton")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("selected", &self.selected)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl RadioButton {
	/// A radio button selected if `selected` is, which accessibility services read as `label` once
	/// it is given [`RadioButton::on_click`].
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: bool) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			selected,
			on_click: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Called when the radio button is clicked. Without it, the radio button is only drawn: it
	/// takes no touches and tells accessibility services nothing, as where something else around
	/// it, such as a selectable list item, takes its input and tells it its state.
	pub fn on_click(
		mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}

	/// Whether the radio button is disabled: it takes no touches, looks so and is told so to
	/// accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}
}

impl Styled for RadioButton {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for RadioButton {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for RadioButton {}

impl RenderOnce for RadioButton {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let color: Hsla = match (self.selected, self.disabled) {
			(true, false) => scheme.primary.into(),
			(false, false) => scheme.on_surface_variant.into(),
			(_, true) => Hsla::from(scheme.on_surface).alpha(DISABLED_OPACITY),
		};
		let dot = if self.selected {
			DOT_SIZE - STROKE_WIDTH
		} else {
			0.
		};
		let drawing = canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				window.paint_quad(quad(
					bounds,
					px(ICON_SIZE / 2.),
					transparent_black(),
					px(STROKE_WIDTH),
					color,
					BorderStyle::default(),
				));
				window.paint_quad(quad(
					Bounds::centered_at(bounds.center(), size(px(dot), px(dot))),
					px(dot / 2.),
					color,
					px(0.),
					transparent_black(),
					BorderStyle::default(),
				));
			},
		)
		.flex_none()
		.size(px(ICON_SIZE))
		.when(!self.disabled, |drawing| {
			drawing.transition(Animated::Drawing, theme.motion.fast_spatial)
		});
		let Some(on_click) = self.on_click else {
			return drawn_box(&self.style, RADIO_BUTTON_PADDING)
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
				a.role(Role::RadioButton)
					.label(self.label)
					.selected(self.selected)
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
