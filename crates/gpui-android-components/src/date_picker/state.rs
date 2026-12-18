// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/DatePicker.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/DateInput.kt`.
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

//! The state of a date picker.

use std::fmt;
use std::ops::RangeInclusive;

use gpui::android::{HostStrings, TextInputEvent, TextInputState, WindowExt};
use gpui::prelude::*;
use gpui::{
	Entity, ListAlignment, ListOffset, ListScrollEvent, ListState, SharedString, Subscription,
	Window, px,
};

use super::CalendarDate;
use super::format::{InputFormat, digit_value, fill, format_date, localized_number};

const YEAR_RANGE: RangeInclusive<i32> = 1900..=2100;
pub(super) const YEARS_IN_ROW: i32 = 3;

/// Whether a date picker shows a calendar to pick a date from or a field to type one in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayMode {
	/// Date picker mode: a calendar of a month at a time.
	Picker,
	/// Date text input mode: a field that the date is typed in.
	Input,
}

/// State of a [`DatePicker`](super::DatePicker): the date it has selected, the month it shows,
/// the years it is limited to, its [display mode](DisplayMode), and which dates can be selected.
///
/// The app keeps the state in an entity, made with `cx.new(|cx| DatePickerState::new(window,
/// cx))`, which it gives to the date picker it renders, and reads the date the user selects from
/// it. A view that renders a date picker, or reads its state, is rendered again when the state
/// changes.
pub struct DatePickerState {
	selected: Option<CalendarDate>,
	/// The first day of the month that the calendar shows.
	displayed_month: CalendarDate,
	years: RangeInclusive<i32>,
	display_mode: DisplayMode,
	selectable: Box<dyn Fn(CalendarDate) -> bool>,
	year_picker_visible: bool,
	/// The months of `years`, one to a page, that the calendar is a pager of.
	months: ListState,
	/// The years that the calendar shows in place of a month.
	years_list: ListState,
	input: Entity<TextInputState>,
	/// The last text of the input that was only digits and no longer than a date, which the input
	/// goes back to when the user types anything else.
	accepted: SharedString,
	_input_changes: Subscription,
}

impl fmt::Debug for DatePickerState {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DatePickerState")
			.field("selected", &self.selected)
			.field("displayed_month", &self.displayed_month)
			.field("years", &self.years)
			.field("display_mode", &self.display_mode)
			.field("year_picker_visible", &self.year_picker_visible)
			.finish_non_exhaustive()
	}
}

impl DatePickerState {
	/// The state of a date picker that has no date selected, shows the month that today is in,
	/// in [`DisplayMode::Picker`], is limited to the years from 1900 to 2100, and lets any date in
	/// those be selected.
	pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let today = CalendarDate::from_epoch_day(window.host_calendar().today);
		let input = cx.new(TextInputState::new);
		let input_changes = cx.subscribe_in(&input, window, |state, input, event, window, cx| {
			if *event == TextInputEvent::Changed {
				let text = input.read(cx).text().clone();
				state.typed(text, window, cx);
			}
		});
		let months = ListState::new(0, ListAlignment::Top, px(0.));
		months.set_scroll_handler(cx.listener(
			|state: &mut Self, event: &ListScrollEvent, _, cx| {
				let month = state.month_at(event.visible_range.start);
				if month != state.displayed_month {
					state.displayed_month = month;
					cx.notify();
				}
			},
		));
		let mut state = Self {
			selected: None,
			displayed_month: today.first_of_month(),
			years: YEAR_RANGE,
			display_mode: DisplayMode::Picker,
			selectable: Box::new(|_| true),
			year_picker_visible: false,
			months,
			years_list: ListState::new(0, ListAlignment::Top, px(0.)),
			input,
			accepted: SharedString::default(),
			_input_changes: input_changes,
		};
		state.limit_to(YEAR_RANGE, today);
		state
	}

	/// Limits the date picker to `years`, as Compose's `yearRange` does: a selected date in
	/// another year is no longer selected, and a month shown in another year gives way to the
	/// month that today is in, or to the nearest month in `years`.
	///
	/// # Panics
	///
	/// Panics if `years` is empty.
	#[must_use]
	pub fn year_range(mut self, years: RangeInclusive<i32>, window: &Window) -> Self {
		assert!(
			!years.is_empty(),
			"a date picker's years {years:?} are none"
		);
		let today = CalendarDate::from_epoch_day(window.host_calendar().today);
		self.limit_to(years, today);
		self
	}

	/// Lets the user select only the dates for which `selectable` is true, as Compose's
	/// `SelectableDates.isSelectableDate` does. Other dates are shown disabled in the calendar, and
	/// a date that is typed is an error.
	#[must_use]
	pub fn selectable_dates(mut self, selectable: impl Fn(CalendarDate) -> bool + 'static) -> Self {
		self.selectable = Box::new(selectable);
		self
	}

	/// The date that is selected, if one is.
	#[must_use]
	pub fn selected_date(&self) -> Option<CalendarDate> {
		self.selected
	}

	/// Selects `date`, or no date. A date outside the date picker's years selects none, as
	/// Compose's `selectedDateMillis` has it, whether or not it is
	/// [selectable](Self::selectable_dates).
	///
	/// The field that a date is typed in shows the date's digits, in the pattern of the window's
	/// locale.
	pub fn set_selected_date(
		&mut self, date: Option<CalendarDate>, window: &Window, cx: &mut Context<Self>,
	) {
		self.selected = date.filter(|date| self.years.contains(&date.year()));
		if let Some(date) = self.selected {
			let digits = input_digits(date, window);
			if *self.input.read(cx).text() != digits {
				self.set_input_text(digits.into(), cx);
			}
		}
		cx.notify();
	}

	/// The first day of the month that the calendar shows.
	#[must_use]
	pub fn displayed_month(&self) -> CalendarDate {
		self.displayed_month
	}

	/// Shows the month that `month` is in, unless it is outside the date picker's years.
	pub fn set_displayed_month(&mut self, month: CalendarDate, cx: &mut Context<Self>) {
		if self.years.contains(&month.year()) {
			self.show_month(month);
			cx.notify();
		}
	}

	/// Whether the date picker shows a calendar or a field.
	#[must_use]
	pub fn display_mode(&self) -> DisplayMode {
		self.display_mode
	}

	/// Shows a calendar or a field, as `display_mode` says, which starts with the month of the
	/// selected date, or with its digits in the pattern of the window's locale, if a date is
	/// selected.
	pub fn set_display_mode(
		&mut self, display_mode: DisplayMode, window: &Window, cx: &mut Context<Self>,
	) {
		if let Some(date) = self.selected {
			self.show_month(date);
		}
		let digits = self
			.selected
			.map_or_else(String::new, |date| input_digits(date, window));
		self.set_input_text(digits.into(), cx);
		self.display_mode = display_mode;
		self.year_picker_visible = false;
		cx.notify();
	}

	pub(super) fn months(&self) -> &ListState {
		&self.months
	}

	pub(super) fn month_count(&self) -> usize {
		month_index(*self.years.end(), 12, &self.years) + 1
	}

	/// The first day of the month that is `index` months into the date picker's years.
	pub(super) fn month_at(&self, index: usize) -> CalendarDate {
		let first = CalendarDate::new(*self.years.start(), 1, 1)
			.expect("every year has a first of January");
		first.plus_months(i64::try_from(index).expect("a list has at most `i32::MAX` items"))
	}

	/// How many months into the date picker's years the displayed month is.
	pub(super) fn displayed_index(&self) -> usize {
		month_index(
			self.displayed_month.year(),
			self.displayed_month.month(),
			&self.years,
		)
	}

	/// Shows the month `months` months after the displayed one, or before it if `months` is
	/// negative, if it is in the date picker's years.
	pub(super) fn move_months(&mut self, months: i64, cx: &mut Context<Self>) {
		self.set_displayed_month(self.displayed_month.plus_months(months), cx);
	}

	pub(super) fn years(&self) -> &RangeInclusive<i32> {
		&self.years
	}

	pub(super) fn is_selectable(&self, date: CalendarDate) -> bool {
		(self.selectable)(date)
	}

	pub(super) fn year_picker_visible(&self) -> bool {
		self.year_picker_visible
	}

	pub(super) fn years_list(&self) -> &ListState {
		&self.years_list
	}

	/// Shows the years in place of the month, from a row a little before the displayed year's, or
	/// the month in place of the years.
	pub(super) fn toggle_year_picker(&mut self, cx: &mut Context<Self>) {
		self.year_picker_visible = !self.year_picker_visible;
		if self.year_picker_visible {
			let shown = self.displayed_month.year() - self.years.start() - YEARS_IN_ROW;
			self.years_list.scroll_to(ListOffset {
				item_ix: usize::try_from(shown).unwrap_or(0),
				offset_in_item: px(0.),
			});
		}
		cx.notify();
	}

	/// Shows the displayed month of `year` in place of the years.
	pub(super) fn select_year(&mut self, year: i32, cx: &mut Context<Self>) {
		self.year_picker_visible = false;
		let month = CalendarDate::new(year, self.displayed_month.month(), 1)
			.expect("every month has a first day");
		self.set_displayed_month(month, cx);
		cx.notify();
	}

	pub(super) fn input(&self) -> &Entity<TextInputState> {
		&self.input
	}

	/// The date that `text` is, as the user typed it in the field: none while it is shorter than
	/// a date, or the error that it is, as Compose's `DateInputValidator` words it in the user's
	/// language.
	pub(super) fn entered(
		&self, text: &str, window: &Window,
	) -> Result<Option<CalendarDate>, String> {
		let calendar = window.host_calendar();
		let format = InputFormat::new(&calendar.short_date_pattern);
		if text.chars().count() != format.digit_count() {
			return Ok(None);
		}
		let strings: &HostStrings = window.host_strings();
		let Some(date) = format.parse(text, calendar.zero_digit) else {
			return Err(fill(&strings.date_input_invalid_for_pattern, &[
				&format.shown()
			]));
		};
		if !self.years.contains(&date.year()) {
			let year = |year: i32| localized_number(i64::from(year), 1, calendar.zero_digit);
			return Err(fill(&strings.date_input_invalid_year_range, &[
				&year(*self.years.start()),
				&year(*self.years.end()),
			]));
		}
		if !self.is_selectable(date) {
			let shown = format_date(date, &calendar.year_abbr_month_day_pattern, calendar);
			return Err(fill(&strings.date_input_invalid_not_allowed, &[&shown]));
		}
		Ok(Some(date))
	}

	/// Takes `text`, which the user typed in the field: goes back to the last text if it is not
	/// only digits or is longer than a date, and otherwise selects the date it is, or none, as
	/// Compose's `DateInputTransformation` does.
	fn typed(&mut self, text: SharedString, window: &Window, cx: &mut Context<Self>) {
		let calendar = window.host_calendar();
		let format = InputFormat::new(&calendar.short_date_pattern);
		let digits_only = text
			.chars()
			.all(|c| digit_value(c, calendar.zero_digit).is_some());
		if !digits_only || text.chars().count() > format.digit_count() {
			let accepted = self.accepted.clone();
			self.input
				.update(cx, |input, cx| input.set_text(accepted, cx));
			return;
		}
		let date = self.entered(&text, window).ok().flatten();
		self.accepted = text;
		self.set_selected_date(date, window, cx);
	}

	/// Sets the field's text, which the state takes as typed.
	fn set_input_text(&mut self, text: SharedString, cx: &mut Context<Self>) {
		self.accepted = text.clone();
		self.input.update(cx, |input, cx| input.set_text(text, cx));
	}

	fn show_month(&mut self, date: CalendarDate) {
		self.displayed_month = date.first_of_month();
		self.months.scroll_to(ListOffset {
			item_ix: self.displayed_index(),
			offset_in_item: px(0.),
		});
	}

	/// Limits the date picker to `years`, showing the month of `today` if the displayed month is
	/// not in them.
	fn limit_to(&mut self, years: RangeInclusive<i32>, today: CalendarDate) {
		self.years = years;
		self.selected = self
			.selected
			.filter(|date| self.years.contains(&date.year()));
		if !self.years.contains(&self.displayed_month.year()) {
			self.displayed_month = today.first_of_month();
		}
		self.months.reset(self.month_count());
		let year_count = self.years.end() - self.years.start() + 1;
		self.years_list
			.reset(usize::try_from(year_count).expect("a range of years is not empty"));
		let index = self.displayed_index().min(self.month_count() - 1);
		self.show_month(self.month_at(index));
	}
}

fn input_digits(date: CalendarDate, window: &Window) -> String {
	InputFormat::new(&window.host_calendar().short_date_pattern).digits(date)
}

/// How many months into `years` the month `month` of `year` is: 0 for a month before them.
fn month_index(year: i32, month: u8, years: &RangeInclusive<i32>) -> usize {
	let months = (i64::from(year) - i64::from(*years.start())) * 12 + i64::from(month) - 1;
	usize::try_from(months).unwrap_or(0)
}
