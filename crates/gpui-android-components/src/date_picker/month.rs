// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/DatePicker.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/DatePickerModalTokens.kt`.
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

//! A date picker's calendar: the buttons that move it between months and show its years, the
//! days of the week, and a pager of months, or the years in place of the days.

use gpui::android::{
	Accessibility, AccessibleElement, Animated, ListElement, LiveRegion, RippleElement, Role,
	StyledExt, TouchTargetElement, TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, Hsla, JustifyContent, ReadGlobal, SharedString, Svg, Window, div,
	list, px, transparent_black,
};

use super::format::{fill, format_date, localized_number};
use super::{CalendarDate, DatePickerState};
use crate::state::ripple;
use crate::{ColorScheme, Divider, IconButton, Theme, TypeStyleExt};

const HORIZONTAL_PADDING: f32 = 12.;
const NAVIGATION_HEIGHT: f32 = 56.;
const CELL_SIZE: f32 = 48.;
const DATE_SIZE: f32 = 40.;
const WEEKS: u8 = 6;
const YEAR_WIDTH: f32 = 72.;
const YEAR_HEIGHT: f32 = 36.;
const YEARS_SPACING: f32 = 16.;
const TODAY_OUTLINE_WIDTH: f32 = 1.;
const DISABLED_OPACITY: f32 = 0.38;
const YEAR_BUTTON_HEIGHT: f32 = 40.;
const YEAR_BUTTON_PADDING: f32 = 12.;
const YEAR_BUTTON_ICON_SPACING: f32 = 8.;
const YEAR_BUTTON_ICON_SIZE: f32 = 24.;

pub(super) struct NavigationIcons {
	pub(super) previous_month: Svg,
	pub(super) next_month: Svg,
	pub(super) year_menu: Svg,
}

pub(super) fn calendar(
	state: &Entity<DatePickerState>, icons: NavigationIcons, window: &Window, cx: &App,
) -> Div {
	let theme = Theme::global(cx);
	let colors = theme.colors.scheme(window);
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let years_visible = picker.year_picker_visible();
	let column = div()
		.flex()
		.flex_col()
		.type_style(theme.typography.body_large)
		.child(navigation(state, icons, window, cx));
	if years_visible {
		let years = list(picker.years_list().clone(), {
			let state = state.clone();
			move |index, window, cx| year(&state, index, window, cx)
		})
		.lanes(u16::try_from(super::state::YEARS_IN_ROW).expect("3 fits a `u16`"))
		.size_full();
		let height = CELL_SIZE * f32::from(WEEKS + 1) - 1.;
		return column.child(
			div()
				.flex()
				.flex_col()
				.accessibility(|a| {
					a.pane_title(
						window
							.host_strings()
							.date_picker_year_picker_pane_title
							.clone(),
					)
				})
				.child(
					div()
						.h(px(height))
						.px(px(HORIZONTAL_PADDING))
						.bg(colors.surface_container_high)
						.child(years),
				)
				.child(Divider::horizontal()),
		);
	}
	let mut weekdays = div()
		.flex()
		.flex_row()
		.items_center()
		.w_full()
		.min_h(px(CELL_SIZE));
	weekdays.style().justify_content = Some(JustifyContent::SpaceEvenly);
	for offset in 0..7 {
		let day = usize::from(calendar.first_day_of_week - 1 + offset) % 7;
		weekdays = weekdays.child(
			div()
				.flex()
				.flex_none()
				.items_center()
				.justify_center()
				.size(px(CELL_SIZE))
				.text_color(colors.on_surface)
				.accessibility(|a| a.label(calendar.standalone_weekdays[day].clone()))
				.child(
					div()
						.accessibility(Accessibility::hidden)
						.child(calendar.narrow_weekdays[day].clone()),
				),
		);
	}
	let months = list(picker.months().clone(), {
		let state = state.clone();
		move |index, window, cx| month(&state, index, window, cx)
	})
	.paged()
	.horizontal()
	.w_full()
	.h(px(CELL_SIZE * f32::from(WEEKS)));
	column.child(
		div()
			.flex()
			.flex_col()
			.px(px(HORIZONTAL_PADDING))
			.child(weekdays)
			.child(months),
	)
}

fn navigation(
	state: &Entity<DatePickerState>, icons: NavigationIcons, window: &Window, cx: &App,
) -> Div {
	let theme = Theme::global(cx);
	let colors = theme.colors.scheme(window);
	let strings = window.host_strings();
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let years_visible = picker.year_picker_visible();
	let shown = format_date(
		picker.displayed_month(),
		&calendar.year_month_pattern,
		calendar,
	);
	let icon_label = if years_visible {
		&strings.date_picker_switch_to_day_selection
	} else {
		&strings.date_picker_switch_to_year_selection
	};
	let label = format!("{shown}, {icon_label}");
	let content = Hsla::from(colors.on_surface_variant);
	let year_button = div()
		.id("years")
		.flex()
		.flex_row()
		.flex_none()
		.items_center()
		.gap_x(px(YEAR_BUTTON_ICON_SPACING))
		.h(px(YEAR_BUTTON_HEIGHT))
		.px(px(YEAR_BUTTON_PADDING))
		.rounded_full()
		.type_style(theme.typography.label_large)
		.text_color(content)
		.touch_target(px(CELL_SIZE))
		.ripple(ripple(content))
		.accessibility(|a| {
			a.role(Role::Button)
				.label(label)
				.live_region(LiveRegion::Polite)
		})
		.on_click({
			let state = state.clone();
			move |_, _, cx| state.update(cx, DatePickerState::toggle_year_picker)
		})
		.child(shown)
		.child(
			icons
				.year_menu
				.flex_none()
				.size(px(YEAR_BUTTON_ICON_SIZE))
				.text_color(content)
				.when(years_visible, |icon| icon.rotate(180.)),
		);
	let row = div()
		.flex()
		.flex_row()
		.items_center()
		.w_full()
		.h(px(NAVIGATION_HEIGHT))
		.px(px(HORIZONTAL_PADDING))
		.child(year_button);
	if years_visible {
		return row;
	}
	let index = picker.displayed_index();
	let arrow = |id: &'static str, label: &SharedString, icon: Svg, months: i64, last: bool| {
		let state = state.clone();
		IconButton::standard(id, label.clone(), icon.auto_mirrored())
			.content_color(content)
			.disabled(last)
			.on_click(move |_, _, cx| state.update(cx, |state, cx| state.move_months(months, cx)))
	};
	row.justify_between().child(
		div()
			.flex()
			.flex_row()
			.child(arrow(
				"previous",
				&strings.date_picker_switch_to_previous_month,
				icons.previous_month,
				-1,
				index == 0,
			))
			.child(arrow(
				"next",
				&strings.date_picker_switch_to_next_month,
				icons.next_month,
				1,
				index + 1 >= picker.month_count(),
			)),
	)
}

fn month(
	state: &Entity<DatePickerState>, index: usize, window: &mut Window, cx: &mut App,
) -> AnyElement {
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let first = picker.month_at(index);
	let leading = usize::from((first.day_of_week() + 7 - calendar.first_day_of_week) % 7);
	let days = usize::from(first.days_in_month());
	let mut weeks = div().flex().flex_col().size_full();
	weeks.style().justify_content = Some(JustifyContent::SpaceEvenly);
	for week in 0..usize::from(WEEKS) {
		let mut row = div().flex().flex_row().items_center().w_full();
		row.style().justify_content = Some(JustifyContent::SpaceEvenly);
		for weekday in 0..7 {
			let cell = week * 7 + weekday;
			let date = (leading..leading + days).contains(&cell).then(|| {
				let day = u8::try_from(cell - leading + 1).expect("a month has at most 31 days");
				CalendarDate::new(first.year(), first.month(), day).expect("the month has this day")
			});
			row = row.child(
				div()
					.flex()
					.flex_none()
					.items_center()
					.justify_center()
					.size(px(CELL_SIZE))
					.children(date.map(|date| day(state, date, window, cx))),
			);
		}
		weeks = weeks.child(row);
	}
	weeks.into_any_element()
}

fn day(
	state: &Entity<DatePickerState>, date: CalendarDate, window: &Window, cx: &App,
) -> impl IntoElement {
	let theme = Theme::global(cx);
	let colors = theme.colors.scheme(window);
	let strings = window.host_strings();
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let selected = picker.selected_date() == Some(date);
	let enabled = picker.is_selectable(date);
	let today = date == CalendarDate::from_epoch_day(calendar.today);
	let (primary, on_primary) = (Hsla::from(colors.primary), Hsla::from(colors.on_primary));
	let on_surface = Hsla::from(colors.on_surface);
	let container = match (selected, enabled) {
		(true, true) => primary,
		(true, false) => primary.alpha(DISABLED_OPACITY),
		(false, _) => transparent_black(),
	};
	let content = match (selected, enabled, today) {
		(true, true, _) => on_primary,
		(true, false, _) => on_primary.alpha(DISABLED_OPACITY),
		(false, true, true) => primary,
		(false, true, false) => on_surface,
		(false, false, _) => on_surface.alpha(DISABLED_OPACITY),
	};
	let written = format_date(date, &calendar.year_month_weekday_day_pattern, calendar);
	let label = if today {
		format!("{}, {written}", strings.date_picker_today_description)
	} else {
		written
	};
	let number = localized_number(i64::from(date.day()), 1, calendar.zero_digit);
	let state = state.clone();
	marked(
		div()
			.id(("day", usize::from(date.day())))
			.size(px(DATE_SIZE)),
		container,
		content,
		today && !selected,
		&colors,
	)
	.accessibility(|a| {
		a.role(Role::Button)
			.label(label)
			.selected(selected)
			.disabled(!enabled)
	})
	.when(enabled, |day| {
		day.ripple(ripple(content)).on_click(move |_, window, cx| {
			state.update(cx, |state, cx| {
				state.set_selected_date(Some(date), window, cx);
			});
		})
	})
	.transition(Animated::Background, theme.motion.default_effects)
	.transition(Animated::TextColor, theme.motion.default_effects)
	.child(div().accessibility(Accessibility::hidden).child(number))
}

fn year(
	state: &Entity<DatePickerState>, index: usize, window: &mut Window, cx: &mut App,
) -> AnyElement {
	let theme = Theme::global(cx);
	let colors = theme.colors.scheme(window);
	let strings = window.host_strings();
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let year =
		picker.years().start() + i32::try_from(index).expect("a date picker's years are `i32`s");
	let selected = year == picker.displayed_month().year();
	let current = year == CalendarDate::from_epoch_day(calendar.today).year();
	let (container, content) = if selected {
		(colors.primary.into(), colors.on_primary.into())
	} else if current {
		(transparent_black(), colors.primary.into())
	} else {
		(transparent_black(), colors.on_surface_variant.into())
	};
	let shown = localized_number(i64::from(year), 1, calendar.zero_digit);
	let label = fill(&strings.date_picker_navigate_to_year_description, &[&shown]);
	let state = state.clone();
	div()
		.flex()
		.items_center()
		.justify_center()
		.w_full()
		.py(px(YEARS_SPACING / 2.))
		.child(
			marked(
				div()
					.id(("year", index))
					.w(px(YEAR_WIDTH))
					.h(px(YEAR_HEIGHT)),
				container,
				content,
				current && !selected,
				&colors,
			)
			.accessibility(|a| a.role(Role::Button).label(label).selected(selected))
			.ripple(ripple(content))
			.on_click(move |_, _, cx| state.update(cx, |state, cx| state.select_year(year, cx)))
			.transition(Animated::Background, theme.motion.default_effects)
			.transition(Animated::TextColor, theme.motion.default_effects)
			.child(div().accessibility(Accessibility::hidden).child(shown)),
		)
		.into_any_element()
}

/// `pill`, a day or a year, as a pill in `container` with its text in `content`, with an outline
/// in the primary color if it is `outlined`, which takes touches in at least 48 dp.
fn marked<E: Styled + TouchTargetElement + FluentBuilder>(
	pill: E, container: Hsla, content: Hsla, outlined: bool, colors: &ColorScheme,
) -> E {
	pill.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.rounded_full()
		.bg(container)
		.text_color(content)
		.when(outlined, |pill| {
			pill.border(px(TODAY_OUTLINE_WIDTH))
				.border_overlay()
				.border_color(colors.primary)
		})
		.touch_target(px(CELL_SIZE))
}
