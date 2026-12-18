// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TimePickerTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TimeInputTokens.kt`.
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

//! What a time picker and a time input both show: the boxes of the hour and the minute, the colon
//! between them and the buttons that pick AM or PM.

use gpui::android::{
	Accessibility, AccessibleElement, Animated, HostStrings, LayoutDirection, RippleElement, Role,
	TouchTargetElement, TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{App, Div, Entity, FontWeight, ReadGlobal, SharedString, Stateful, Window, div, px};

use super::state::{TimePickerSelectionMode, TimePickerState};
use crate::interactive::MINIMUM_INTERACTIVE_SIZE;
use crate::{Theme, TypeStyle, TypeStyleExt, state};

pub(super) const SELECTOR_WIDTH: f32 = 96.;
const SEPARATOR_WIDTH: f32 = 24.;
const SEPARATOR_RISE: f32 = 4.;
const PERIOD_WIDTH: f32 = 52.;
const PERIOD_SPACE: f32 = 4.;
const PERIOD_CHECKED_CORNER: f32 = 12.;

/// A row of the boxes of the hour and the minute, with the colon between them, in `type_style`,
/// which is from left to right in a window laid out from right to left too, followed by the AM
/// and PM buttons, `height` dp tall, unless `state` is on the 24-hour clock.
pub(super) fn clock_display(
	hour: impl IntoElement, minute: impl IntoElement, height: f32, type_style: TypeStyle,
	state: &Entity<TimePickerState>, window: &Window, cx: &App,
) -> Div {
	let theme = Theme::global(cx);
	let separator = div()
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.w(px(SEPARATOR_WIDTH))
		.h(px(height))
		.text_color(theme.colors.scheme(window).on_surface)
		.accessibility(Accessibility::hidden)
		.child(div().relative().top(px(-SEPARATOR_RISE)).child(":"));
	let numbers = div()
		.flex()
		.items_start()
		.when(
			window.layout_direction() == LayoutDirection::RightToLeft,
			Styled::flex_row_reverse,
		)
		.type_style(type_style)
		.child(hour)
		.child(separator)
		.child(minute);
	let period = (!state.read(cx).is_24_hour()).then(|| period_toggle(state, height, window, cx));
	div().flex().items_start().child(numbers).children(period)
}

/// The box of the hour or the minute, as `selection` says, that shows `value` and has the time
/// picker pick it when it is clicked, `height` dp tall. Its colors are those of an error unless it
/// is `valid`.
pub(super) fn time_selector(
	selection: TimePickerSelectionMode, value: u8, valid: bool, height: f32,
	state: &Entity<TimePickerState>, window: &Window, cx: &App,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let picker = state.read(cx);
	let selected = picker.selection() == selection;
	let (container, content) = match (valid, selected) {
		(false, _) => (scheme.error_container, scheme.on_error_container),
		(true, true) => (scheme.primary_container, scheme.on_primary_container),
		(true, false) => (scheme.surface_container_highest, scheme.on_surface),
	};
	let strings = window.host_strings();
	let (id, name) = match selection {
		TimePickerSelectionMode::Hour => ("hour", &strings.select_hour),
		TimePickerSelectionMode::Minute => ("minute", &strings.select_minutes),
	};
	let label = format!(
		"{name}, {}",
		number_label(selection, picker.is_24_hour(), value, strings)
	);
	let state = state.clone();
	div()
		.id(id)
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.w(px(SELECTOR_WIDTH))
		.h(px(height))
		.rounded(theme.shapes.small)
		.bg(container)
		.text_color(content)
		.ripple(state::ripple(content.into()))
		.accessibility(|a| a.role(Role::RadioButton).label(label).selected(selected))
		.on_click(move |_, _, cx| {
			state.update(cx, |state, cx| {
				if state.selection() != selection {
					state.set_selection(selection, cx);
				}
			});
		})
		.child(format!("{value:02}"))
}

/// What accessibility services read of `number` on a dial that picks `selection`, on the 24-hour
/// clock if `is_24_hour`.
pub(super) fn number_label(
	selection: TimePickerSelectionMode, is_24_hour: bool, number: u8, strings: &HostStrings,
) -> SharedString {
	let template = match selection {
		TimePickerSelectionMode::Minute => &strings.minute_suffix,
		TimePickerSelectionMode::Hour if is_24_hour => &strings.hour_24h_suffix,
		TimePickerSelectionMode::Hour => &strings.hour_suffix,
	};
	let number = number.to_string();
	let formatted = if template.contains("%1$d") {
		template.replace("%1$d", &number)
	} else {
		template.replace("%d", &number)
	};
	formatted.into()
}

/// The AM and PM buttons, one over the other, `height` dp tall with 4 dp between them, which
/// move the hour by 12 hours while it is valid.
fn period_toggle(state: &Entity<TimePickerState>, height: f32, window: &Window, cx: &App) -> Div {
	let label = window.host_strings().select_am_or_pm.clone();
	let item = (height - PERIOD_SPACE) / 2.;
	let toggle = div()
		.flex()
		.flex_col()
		.gap_y(px(PERIOD_SPACE))
		.w(px(PERIOD_WIDTH))
		.h(px(height))
		.accessibility(|a| a.label(label).selectable_group())
		.child(period(false, item, state, window, cx))
		.child(period(true, item, state, window, cx));
	div().flex_none().pl(px(PERIOD_SPACE)).child(toggle)
}

/// The button of the hours after noon if `pm`, or before it otherwise, `height` dp tall, which is
/// checked while the time is in them.
fn period(
	pm: bool, height: f32, state: &Entity<TimePickerState>, window: &Window, cx: &App,
) -> Stateful<Div> {
	let checked = state.read(cx).is_pm() == pm;
	let strings = window.host_strings();
	let label = if pm { &strings.pm } else { &strings.am }.clone();
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let (container, content) = if checked {
		(scheme.primary_container, scheme.on_primary_container)
	} else {
		(scheme.surface_container_lowest, scheme.on_surface_variant)
	};
	let corner = if checked {
		PERIOD_CHECKED_CORNER
	} else {
		height / 2.
	};
	let style = theme.typography.title_medium;
	let weight = if checked {
		FontWeight::BOLD
	} else {
		style.weight
	};
	let state = state.clone();
	div()
		.id(if pm { "pm" } else { "am" })
		.flex()
		.items_center()
		.justify_center()
		.h(px(height))
		.rounded(px(corner))
		.bg(container)
		.text_color(content)
		.type_style(TypeStyle { weight, ..style })
		.touch_target(px(MINIMUM_INTERACTIVE_SIZE))
		.ripple(state::ripple(content.into()))
		.active(|style| style.rounded(px(PERIOD_CHECKED_CORNER)))
		.transition(Animated::CornerRadii, theme.motion.fast_spatial)
		.accessibility(|a| a.role(Role::Checkbox).checked(checked).selected(checked))
		.on_click(move |_, _, cx| {
			state.update(cx, |state, cx| {
				if state.is_pm() != pm && state.is_hour_input_valid() {
					let hour = state.hour();
					state.set_hour(if pm { hour + 12 } else { hour - 12 }, cx);
				}
			});
		})
		.child(label)
}
