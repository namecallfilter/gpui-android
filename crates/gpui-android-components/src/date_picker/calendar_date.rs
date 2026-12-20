// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/CalendarModel.kt`.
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

//! A day of the calendar.

use std::fmt;

/// The days from 1 March of the year 0 to 1 January 1970, in the proleptic Gregorian calendar.
const EPOCH_FROM_MARCH_OF_0: i64 = 719_468;

/// The days in 400 years of the Gregorian calendar, after which it repeats.
const DAYS_IN_400_YEARS: i64 = 146_097;

/// A day of the Gregorian calendar, as a [`DatePicker`](super::DatePicker) shows and selects one.
///
/// It is written as an ISO 8601 date, `2026-12-11`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
	year: i32,
	month: u8,
	day: u8,
}

impl CalendarDate {
	/// The day `day` of the month `month`, from 1 for January to 12 for December, of `year`, or
	/// none if that month has no such day.
	#[must_use]
	pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
		((1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day))
			.then_some(Self { year, month, day })
	}

	/// The year.
	#[must_use]
	pub fn year(self) -> i32 {
		self.year
	}

	/// The month, from 1 for January to 12 for December.
	#[must_use]
	pub fn month(self) -> u8 {
		self.month
	}

	/// The day of the month, from 1.
	#[must_use]
	pub fn day(self) -> u8 {
		self.day
	}

	/// The day `days` days after 1 January 1970, or before it if `days` is negative, as Java's
	/// `LocalDate.ofEpochDay` has it.
	///
	/// # Panics
	///
	/// Panics if the day's year is not an `i32`.
	#[must_use]
	pub fn from_epoch_day(days: i64) -> Self {
		let days = days + EPOCH_FROM_MARCH_OF_0;
		let era = days.div_euclid(DAYS_IN_400_YEARS);
		let day_of_era = days.rem_euclid(DAYS_IN_400_YEARS);
		let year_of_era =
			(day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
		let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
		let month_from_march = (5 * day_of_year + 2) / 153;
		let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
		let month = if month_from_march < 10 {
			month_from_march + 3
		} else {
			month_from_march - 9
		};
		let year = year_of_era + era * 400 + i64::from(month <= 2);
		Self {
			year: i32::try_from(year).expect("a date picker's days are in years that are `i32`s"),
			month: u8::try_from(month).expect("a month is from 1 to 12"),
			day: u8::try_from(day).expect("a day of a month is from 1 to 31"),
		}
	}

	/// The days from 1 January 1970 to this day, as Java's `LocalDate.toEpochDay` counts them.
	#[must_use]
	pub fn epoch_day(self) -> i64 {
		let month = i64::from(self.month);
		let year = i64::from(self.year) - i64::from(month <= 2);
		let year_of_era = year.rem_euclid(400);
		let month_from_march = if month > 2 { month - 3 } else { month + 9 };
		let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(self.day) - 1;
		let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
		year.div_euclid(400) * DAYS_IN_400_YEARS + day_of_era - EPOCH_FROM_MARCH_OF_0
	}

	/// The day of the week, from 1 for Monday to 7 for Sunday, as ISO 8601 numbers them.
	#[must_use]
	#[expect(
		clippy::missing_panics_doc,
		reason = "the remainder of a division by 7 always fits a `u8`"
	)]
	pub fn day_of_week(self) -> u8 {
		// 1 January 1970 was a Thursday.
		let monday_based = (self.epoch_day() + 3).rem_euclid(7);
		u8::try_from(monday_based).expect("a remainder of 7 fits a `u8`") + 1
	}

	pub(super) fn first_of_month(self) -> Self {
		Self { day: 1, ..self }
	}

	/// The first day of the month `months` months after this day's, or before it if `months` is
	/// negative.
	///
	/// # Panics
	///
	/// Panics if that month's year is not an `i32`.
	pub(super) fn plus_months(self, months: i64) -> Self {
		let index = i64::from(self.year) * 12 + i64::from(self.month) - 1 + months;
		Self {
			year: i32::try_from(index.div_euclid(12))
				.expect("a date picker's days are in years that are `i32`s"),
			month: u8::try_from(index.rem_euclid(12) + 1).expect("a month is from 1 to 12"),
			day: 1,
		}
	}

	/// How many days this day's month has.
	#[must_use]
	pub fn days_in_month(self) -> u8 {
		days_in_month(self.year, self.month)
	}

	/// The day `days` days after this one, or before it if `days` is negative.
	///
	/// # Panics
	///
	/// Panics if the day's year is not an `i32`.
	#[must_use]
	pub fn plus_days(self, days: i64) -> Self {
		Self::from_epoch_day(self.epoch_day().saturating_add(days))
	}
}

impl fmt::Display for CalendarDate {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
	}
}

/// How many days the month `month`, from 1 for January, of `year` has, or 0 if there is no such
/// month.
fn days_in_month(year: i32, month: u8) -> u8 {
	match month {
		1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
		4 | 6 | 9 | 11 => 30,
		2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
		2 => 28,
		_ => 0,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn epoch_days_round_trip() {
		for days in [-719_528, -1, 0, 59, 60, 11_016, 20_798, 47_541] {
			assert_eq!(CalendarDate::from_epoch_day(days).epoch_day(), days);
		}
		assert_eq!(
			CalendarDate::from_epoch_day(20_798),
			CalendarDate::new(2026, 12, 11).unwrap()
		);
		assert_eq!(
			CalendarDate::from_epoch_day(11_016),
			CalendarDate::new(2000, 2, 29).unwrap()
		);
		assert_eq!(
			CalendarDate::from_epoch_day(-1),
			CalendarDate::new(1969, 12, 31).unwrap()
		);
	}

	#[test]
	fn knows_the_days_of_the_week() {
		assert_eq!(CalendarDate::new(1970, 1, 1).unwrap().day_of_week(), 4);
		assert_eq!(CalendarDate::new(2026, 12, 11).unwrap().day_of_week(), 5);
		assert_eq!(CalendarDate::new(1900, 1, 1).unwrap().day_of_week(), 1);
	}

	#[test]
	fn rejects_days_that_months_lack() {
		assert!(CalendarDate::new(2026, 2, 29).is_none());
		assert!(CalendarDate::new(2024, 2, 29).is_some());
		assert!(CalendarDate::new(1900, 2, 29).is_none());
		assert!(CalendarDate::new(2026, 13, 1).is_none());
		assert!(CalendarDate::new(2026, 4, 0).is_none());
	}

	#[test]
	fn moves_by_months_across_years() {
		let december = CalendarDate::new(2026, 12, 11).unwrap();
		assert_eq!(
			december.plus_months(1),
			CalendarDate::new(2027, 1, 1).unwrap()
		);
		assert_eq!(
			december.plus_months(-12),
			CalendarDate::new(2025, 12, 1).unwrap()
		);
		assert_eq!(december.to_string(), "2026-12-11");
	}

	#[test]
	fn moves_by_days_across_months_and_leap_days() {
		let leap = CalendarDate::new(2024, 2, 28).unwrap();
		assert_eq!(leap.plus_days(1), CalendarDate::new(2024, 2, 29).unwrap());
		assert_eq!(leap.plus_days(2), CalendarDate::new(2024, 3, 1).unwrap());
		assert_eq!(
			CalendarDate::new(2027, 1, 1).unwrap().plus_days(-1),
			CalendarDate::new(2026, 12, 31).unwrap()
		);
		assert_eq!(leap.days_in_month(), 29);
	}
}
