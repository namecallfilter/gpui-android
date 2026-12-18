// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt`.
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

//! The time that a time picker or a time input shows, and which of its hour and minute it picks.

use gpui::Context;

const MAX_HOUR: u8 = 23;
const MAX_MINUTE: u8 = 59;

/// Which of the hour and the minute a time picker picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimePickerSelectionMode {
	/// The time picker picks the hour.
	Hour,
	/// The time picker picks the minute.
	Minute,
}

/// The state of a [`TimePicker`](crate::TimePicker) or a [`TimeInput`](crate::TimeInput): the time
/// that it shows, whether it shows it on the 24-hour clock or on the 12-hour clock with AM and
/// PM, and which of the hour and the minute the user picks.
///
/// The app keeps the state in an entity, as `cx.new(|_| TimePickerState::new(14, 30, false))` makes
/// it, and gives it to the time picker or the time input it renders, which sets the time as the
/// user picks it. The app hears of each change with [`Context::observe`].
///
/// The [`hour`](Self::hour) and the [`minute`](Self::minute) are always valid. A time input also
/// keeps what the user has typed of them while it is not, which is what
/// [`is_input_valid`](Self::is_input_valid) tells of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimePickerState {
	hour: u8,
	minute: u8,
	/// The hour that the user has typed, which is the hour unless the time input takes no such
	/// hour.
	hour_input: u8,
	/// The minute that the user has typed, which is the minute unless it is past 59.
	minute_input: u8,
	is_24_hour: bool,
	selection: TimePickerSelectionMode,
}

impl TimePickerState {
	/// The state of a time picker at `hour`, from 0 to 23, and `minute`, from 0 to 59, which shows
	/// the 24-hour clock if `is_24_hour` and the 12-hour clock otherwise, and which picks the hour
	/// first. Compose takes whether it is the 24-hour clock from the system's settings unless the
	/// app says.
	///
	/// # Panics
	///
	/// Panics if `hour` is past 23 or `minute` is past 59.
	#[must_use]
	pub fn new(hour: u8, minute: u8, is_24_hour: bool) -> Self {
		assert_valid(hour, minute);
		Self {
			hour,
			minute,
			hour_input: hour,
			minute_input: minute,
			is_24_hour,
			selection: TimePickerSelectionMode::Hour,
		}
	}

	/// The hour, from 0 to 23.
	#[must_use]
	pub fn hour(&self) -> u8 {
		self.hour
	}

	/// The minute, from 0 to 59.
	#[must_use]
	pub fn minute(&self) -> u8 {
		self.minute
	}

	/// Whether the time picker shows the 24-hour clock, rather than the 12-hour clock with AM and
	/// PM.
	#[must_use]
	pub fn is_24_hour(&self) -> bool {
		self.is_24_hour
	}

	/// Which of the hour and the minute the time picker picks.
	#[must_use]
	pub fn selection(&self) -> TimePickerSelectionMode {
		self.selection
	}

	/// Whether the time is from noon to midnight.
	#[must_use]
	pub fn is_pm(&self) -> bool {
		self.hour > 11
	}

	/// Whether what the user has typed into a time input is a time: an hour of the clock that it
	/// shows, which is from 12 to 23 while it is PM on the 12-hour clock, and a minute from 0 to
	/// 59.
	#[must_use]
	pub fn is_input_valid(&self) -> bool {
		self.is_hour_input_valid() && self.is_minute_input_valid()
	}

	/// Sets the hour, from 0 to 23.
	///
	/// # Panics
	///
	/// Panics if `hour` is past 23.
	pub fn set_hour(&mut self, hour: u8, cx: &mut Context<Self>) {
		assert_valid(hour, self.minute);
		self.hour = hour;
		self.hour_input = hour;
		cx.notify();
	}

	/// Sets the minute, from 0 to 59.
	///
	/// # Panics
	///
	/// Panics if `minute` is past 59.
	pub fn set_minute(&mut self, minute: u8, cx: &mut Context<Self>) {
		assert_valid(self.hour, minute);
		self.minute = minute;
		self.minute_input = minute;
		cx.notify();
	}

	/// Has the time picker pick the hour or the minute.
	pub fn set_selection(&mut self, selection: TimePickerSelectionMode, cx: &mut Context<Self>) {
		self.selection = selection;
		cx.notify();
	}

	pub(super) fn hour_input(&self) -> u8 {
		self.hour_input
	}

	pub(super) fn minute_input(&self) -> u8 {
		self.minute_input
	}

	/// Takes `hour` as what the user has typed of the hour, and as the hour if it is valid.
	pub(super) fn set_hour_input(&mut self, hour: u8, cx: &mut Context<Self>) {
		if self.is_valid_hour(hour) {
			self.hour = hour;
		}
		self.hour_input = hour;
		cx.notify();
	}

	/// Takes `minute` as what the user has typed of the minute, and as the minute if it is valid.
	pub(super) fn set_minute_input(&mut self, minute: u8, cx: &mut Context<Self>) {
		if minute <= MAX_MINUTE {
			self.minute = minute;
		}
		self.minute_input = minute;
		cx.notify();
	}

	pub(super) fn is_hour_input_valid(&self) -> bool {
		self.is_valid_hour(self.hour_input)
	}

	pub(super) fn is_minute_input_valid(&self) -> bool {
		self.minute_input <= MAX_MINUTE
	}

	/// The hour as the clock shows it: from 0 to 23 on the 24-hour clock, and from 1 to 12 on the
	/// 12-hour clock.
	pub(super) fn hour_for_display(&self) -> u8 {
		if self.is_24_hour {
			self.hour
		} else if self.hour.is_multiple_of(12) {
			12
		} else {
			self.hour % 12
		}
	}

	/// Whether `hour` is an hour of the clock and the half of the day that the state shows.
	fn is_valid_hour(&self, hour: u8) -> bool {
		if self.is_24_hour {
			hour <= MAX_HOUR
		} else if self.is_pm() {
			(12..=MAX_HOUR).contains(&hour)
		} else {
			hour < 12
		}
	}
}

#[track_caller]
fn assert_valid(hour: u8, minute: u8) {
	assert!(hour <= MAX_HOUR, "the hour {hour} is past 23");
	assert!(minute <= MAX_MINUTE, "the minute {minute} is past 59");
}
