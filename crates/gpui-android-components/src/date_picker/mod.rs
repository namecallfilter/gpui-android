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

//! Material's date picker: a calendar to pick a date from, or a field to type one in.

mod calendar_date;
mod format;
mod input;
mod month;
mod state;

use std::fmt;

use gpui::android::{AccessibleElement, LiveRegion, WindowExt};
use gpui::prelude::*;
use gpui::{
	App, Div, ElementId, Entity, Interactivity, ReadGlobal, Refineable, StyleRefinement, Svg,
	Window, div, px,
};

pub use self::calendar_date::CalendarDate;
use self::format::{fill, format_date};
use self::month::NavigationIcons;
pub use self::state::{DatePickerState, DisplayMode};
use crate::{Divider, IconButton, Theme, TypeStyleExt};

const CONTAINER_WIDTH: f32 = 360.;
const HEADER_HEIGHT: f32 = 120.;
const HEADER_START_PADDING: f32 = 24.;
const HEADER_END_PADDING: f32 = 12.;
const TITLE_TOP_PADDING: f32 = 16.;
const HEADLINE_BOTTOM_PADDING: f32 = 12.;

/// The icons of a [`DatePicker`]'s buttons, which the app gives it as Compose's has Material's
/// own. The date picker sizes and colors them.
#[derive(Debug)]
pub struct DatePickerIcons {
	/// The icon of the button that shows the month before, Material's `KeyboardArrowLeft`, which
	/// the date picker mirrors where the window is laid out from right to left.
	pub previous_month: Svg,
	/// The icon of the button that shows the month after, `KeyboardArrowRight`, which the date
	/// picker mirrors where the window is laid out from right to left.
	pub next_month: Svg,
	/// The icon after the month and the year, `ArrowDropDown`, which the date picker turns upside
	/// down while it shows the years.
	pub year_menu: Svg,
	/// The icon of the button that switches to the field, `Edit`.
	pub input_mode: Svg,
	/// The icon of the button that switches to the calendar, `DateRange`.
	pub picker_mode: Svg,
}

/// [Material Design date picker](https://m3.material.io/components/date-pickers/overview).
///
/// Date pickers let people select a date and preferably should be embedded into Dialogs. See
/// `DatePickerDialog` upstream, which this crate does not have.
///
/// The date picker shows the date that its [`DatePickerState`] has selected in its header, and
/// either a calendar or a field, as the state's [`DisplayMode`] says. A button in the header
/// switches between them, unless the app [hides](Self::show_mode_toggle) it.
///
/// The calendar shows a month at a time, in weeks that start on the first day of the week in the
/// user's locale, with today outlined and the selected day filled. A tap on a day selects it. A
/// swipe or the buttons beside the month's name move to another month, and a tap on the month's
/// name shows the years of the state in its place, a tap on one of which shows the month in that
/// year.
///
/// The field takes the date's digits, in the order of the locale's short date pattern, which it
/// shows while it is empty, as `MM/DD/YYYY` in English. A whole date selects that date, or shows
/// why it cannot, and the digits of a shorter one select none.
///
/// Names, dates and digits are in the user's locale, and what the date picker tells accessibility
/// services is in their language, as [`WindowExt::host_calendar`] and
/// [`WindowExt::host_strings`] have them.
///
/// The date picker is at least 360 dp wide, and fills the width of a parent that stretches it
/// across. The style the app gives it is its own.
#[derive(IntoElement)]
#[must_use]
pub struct DatePicker {
	id: ElementId,
	state: Entity<DatePickerState>,
	icons: DatePickerIcons,
	show_mode_toggle: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for DatePicker {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DatePicker")
			.field("id", &self.id)
			.field("icons", &self.icons)
			.field("show_mode_toggle", &self.show_mode_toggle)
			.finish_non_exhaustive()
	}
}

impl DatePicker {
	/// A date picker of `state`, whose buttons show `icons`.
	pub fn new(
		id: impl Into<ElementId>, state: &Entity<DatePickerState>, icons: DatePickerIcons,
	) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			icons,
			show_mode_toggle: true,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Shows the button that switches between the calendar and the field, if `show`, as it is
	/// unless this says otherwise.
	pub fn show_mode_toggle(mut self, show: bool) -> Self {
		self.show_mode_toggle = show;
		self
	}
}

impl Styled for DatePicker {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for DatePicker {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for DatePicker {}

impl RenderOnce for DatePicker {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			id,
			state,
			icons,
			show_mode_toggle,
			style,
			interactivity,
		} = self;
		let mode = state.read(cx).display_mode();
		let toggle_icon = match mode {
			DisplayMode::Picker => icons.input_mode,
			DisplayMode::Input => icons.picker_mode,
		};
		let header = header(&state, show_mode_toggle.then_some(toggle_icon), window, cx);
		let content = match mode {
			DisplayMode::Picker => {
				let icons = NavigationIcons {
					previous_month: icons.previous_month,
					next_month: icons.next_month,
					year_menu: icons.year_menu,
				};
				month::calendar(&state, icons, window, cx).into_any_element()
			}
			DisplayMode::Input => input::date_input(&state, window, cx).into_any_element(),
		};
		let colors = Theme::global(cx).colors.scheme(window);
		let mut picker = div()
			.id(id)
			.flex()
			.flex_col()
			.min_w(px(CONTAINER_WIDTH))
			.bg(colors.surface_container_high);
		picker.style().refine(&style);
		picker.interactivity().merge(interactivity);
		picker.child(header).child(content)
	}
}

/// The header of a date picker of `state`: its title, the date it has selected, and the button
/// that switches between the calendar and the field, which shows `toggle_icon` if it is shown.
/// Compose's `DateEntryContainer` and `DatePickerHeader`.
fn header(
	state: &Entity<DatePickerState>, toggle_icon: Option<Svg>, window: &Window, cx: &App,
) -> Div {
	let theme = Theme::global(cx);
	let colors = theme.colors.scheme(window);
	let strings = window.host_strings();
	let calendar = window.host_calendar();
	let picker = state.read(cx);
	let (title, headline, description, none, toggle_label, other) = match picker.display_mode() {
		DisplayMode::Picker => (
			&strings.date_picker_title,
			&strings.date_picker_headline,
			&strings.date_picker_headline_description,
			&strings.date_picker_no_selection_description,
			&strings.date_picker_switch_to_input_mode,
			DisplayMode::Input,
		),
		DisplayMode::Input => (
			&strings.date_input_title,
			&strings.date_input_headline,
			&strings.date_input_headline_description,
			&strings.date_input_no_input_description,
			&strings.date_picker_switch_to_calendar_mode,
			DisplayMode::Picker,
		),
	};
	let selected = picker.selected_date();
	let shown = selected.map_or_else(
		|| headline.to_string(),
		|date| format_date(date, &calendar.year_abbr_month_day_pattern, calendar),
	);
	let verbose = selected.map_or_else(
		|| none.to_string(),
		|date| format_date(date, &calendar.year_month_weekday_day_pattern, calendar),
	);
	let description = fill(description, &[&verbose]);
	let toggle = toggle_icon.map(|icon| {
		let state = state.clone();
		IconButton::standard("mode", toggle_label.clone(), icon)
			.content_color(colors.on_surface_variant.into())
			.mr(px(HEADER_END_PADDING))
			.mb(px(HEADER_END_PADDING))
			.on_click(move |_, window, cx| {
				state.update(cx, |state, cx| state.set_display_mode(other, window, cx));
				if other == DisplayMode::Input {
					let input = state.read(cx).input().read(cx).focus_handle().clone();
					window.focus(&input, cx);
				}
			})
	});
	let headline = div()
		.flex_1()
		.min_w_0()
		.pl(px(HEADER_START_PADDING))
		.pr(px(HEADER_END_PADDING))
		.pb(px(HEADLINE_BOTTOM_PADDING))
		.type_style(theme.typography.headline_large)
		.whitespace_nowrap()
		.overflow_hidden()
		.accessibility(|a| a.label(description).live_region(LiveRegion::Polite))
		.child(shown);
	div()
		.flex()
		.flex_col()
		.justify_between()
		.w_full()
		.min_h(px(HEADER_HEIGHT))
		.text_color(colors.on_surface_variant)
		.child(
			div()
				.pl(px(HEADER_START_PADDING))
				.pr(px(HEADER_END_PADDING))
				.pt(px(TITLE_TOP_PADDING))
				.type_style(theme.typography.label_large)
				.child(title.clone()),
		)
		.child(
			div()
				.flex()
				.flex_col()
				.w_full()
				.child(
					div()
						.flex()
						.flex_row()
						.items_center()
						.justify_between()
						.w_full()
						.child(headline)
						.children(toggle),
				)
				.child(Divider::horizontal()),
		)
}
