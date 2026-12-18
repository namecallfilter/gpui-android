// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/CalendarModel.kt`, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/internal/CalendarModelImpl.android.kt` and `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/CalendarLocale.android.kt`.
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

//! How a date picker writes and reads dates in the user's locale.

use gpui::android::HostCalendar;

use super::CalendarDate;

const DELIMITERS: [char; 3] = ['/', '-', '.'];

/// `date` written as `pattern` says, in the names and the digits of `calendar`.
///
/// A field that the pattern has and a date picker does not write, such as an era, is left out.
pub(super) fn format_date(date: CalendarDate, pattern: &str, calendar: &HostCalendar) -> String {
	let mut written = String::new();
	let mut chars = pattern.chars().peekable();
	while let Some(c) = chars.next() {
		if c == '\'' {
			if chars.next_if_eq(&'\'').is_some() {
				written.push('\'');
				continue;
			}
			while let Some(quoted) = chars.next() {
				if quoted != '\'' {
					written.push(quoted);
				} else if chars.next_if_eq(&'\'').is_some() {
					written.push('\'');
				} else {
					break;
				}
			}
		} else if c.is_ascii_alphabetic() {
			let mut width = 1;
			while chars.next_if_eq(&c).is_some() {
				width += 1;
			}
			write_field(&mut written, date, c, width, calendar);
		} else {
			written.push(c);
		}
	}
	written
}

fn write_field(
	written: &mut String, date: CalendarDate, letter: char, width: usize, calendar: &HostCalendar,
) {
	let month = usize::from(date.month() - 1);
	match (letter, width) {
		('y' | 'u' | 'Y', 2) => {
			let year = i64::from(date.year()).rem_euclid(100);
			written.push_str(&localized_number(year, 2, calendar.zero_digit));
		}
		('y' | 'u' | 'Y', _) => {
			written.push_str(&localized_number(
				i64::from(date.year()),
				width,
				calendar.zero_digit,
			));
		}
		('M' | 'L', 1 | 2) => {
			written.push_str(&localized_number(
				i64::from(date.month()),
				width,
				calendar.zero_digit,
			));
		}
		('M' | 'L', 3) => written.push_str(&calendar.short_months[month]),
		('M', _) => written.push_str(&calendar.months[month]),
		('L', _) => written.push_str(&calendar.standalone_months[month]),
		('d', _) => written.push_str(&localized_number(
			i64::from(date.day()),
			width,
			calendar.zero_digit,
		)),
		('E', _) => written.push_str(&calendar.weekdays[usize::from(date.day_of_week() - 1)]),
		('c', _) => {
			written.push_str(&calendar.standalone_weekdays[usize::from(date.day_of_week() - 1)]);
		}
		_ => {}
	}
}

/// `number` in the digits that start at `zero_digit`, with no grouping, at least `width` digits
/// long, as Compose's `toLocalString` writes it with Android's `NumberFormat`.
pub(super) fn localized_number(number: i64, width: usize, zero_digit: char) -> String {
	format!("{number:0width$}")
		.chars()
		.map(|c| match c.to_digit(10) {
			Some(digit) => char::from_u32(u32::from(zero_digit) + digit)
				.expect("the nine characters after a zero digit are its other digits"),
			None => c,
		})
		.collect()
}

/// The value of `c` as one of the digits that start at `zero_digit`, or as an ASCII digit.
pub(super) fn digit_value(c: char, zero_digit: char) -> Option<u32> {
	c.to_digit(10).or_else(|| {
		u32::from(c)
			.checked_sub(u32::from(zero_digit))
			.filter(|digit| *digit < 10)
	})
}

/// `template`, one of the host's strings, with `%1$s`, `%2$s` and so on filled in with `args`, as
/// Java's `String.format` fills them.
pub(super) fn fill(template: &str, args: &[&str]) -> String {
	args.iter()
		.enumerate()
		.fold(template.to_owned(), |filled, (index, arg)| {
			filled.replace(&format!("%{}$s", index + 1), arg)
		})
}

/// The pattern that a date is typed in, made from the locale's short date pattern as Compose's
/// `datePatternAsInputFormat` makes it: two digits for the day and the month, four for the year,
/// and the locale's delimiter between them, as `MM/dd/yyyy` in English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InputFormat {
	with_delimiters: String,
}

impl InputFormat {
	pub(super) fn new(short_date_pattern: &str) -> Self {
		let kept: Vec<char> = short_date_pattern
			.chars()
			.filter(|c| matches!(c, 'd' | 'M' | 'y') || DELIMITERS.contains(c))
			.collect();
		let mut with_delimiters = String::new();
		for run in kept.chunk_by(|a, b| a == b) {
			let (field, widest) = match run[0] {
				'd' => ("dd", 2),
				'M' => ("MM", 2),
				'y' => ("yyyy", 4),
				_ => {
					with_delimiters.extend(run);
					continue;
				}
			};
			for _ in 0..run.len().div_ceil(widest) {
				with_delimiters.push_str(field);
			}
		}
		let mut with_delimiters = with_delimiters.replace("My", "M/y");
		if with_delimiters.ends_with('.') {
			with_delimiters.pop();
		}
		Self { with_delimiters }
	}

	/// The pattern as the user is shown it, in capitals: `MM/DD/YYYY` in English.
	pub(super) fn shown(&self) -> String {
		self.with_delimiters.to_uppercase()
	}

	/// The pattern without its delimiter, which is what the user types: `MMddyyyy` in English.
	fn without_delimiters(&self) -> String {
		match self
			.with_delimiters
			.chars()
			.find(|c| DELIMITERS.contains(c))
		{
			Some(delimiter) => self.with_delimiters.replace(delimiter, ""),
			None => self.with_delimiters.clone(),
		}
	}

	pub(super) fn digit_count(&self) -> usize {
		self.without_delimiters().chars().count()
	}

	/// The digits that the user types for `date`, in ASCII.
	pub(super) fn digits(&self, date: CalendarDate) -> String {
		let calendar = HostCalendar {
			zero_digit: '0',
			..HostCalendar::default()
		};
		format_date(date, &self.without_delimiters(), &calendar)
	}

	/// The date that `digits`, as many as [`digit_count`](Self::digit_count) says, are in this
	/// format, as Java's `LocalDate.parse` reads them in its smart style: a day past the end of
	/// its month is the month's last, and a year is at least 1. The digits are ASCII digits or
	/// those that start at `zero_digit`.
	pub(super) fn parse(&self, digits: &str, zero_digit: char) -> Option<CalendarDate> {
		let mut digits = digits.chars();
		let (mut year, mut month, mut day) = (None, None, None);
		let pattern: Vec<char> = self.without_delimiters().chars().collect();
		for run in pattern.chunk_by(|a, b| a == b) {
			let mut value = 0;
			for _ in run {
				value = value * 10 + digit_value(digits.next()?, zero_digit)?;
			}
			match run[0] {
				'y' => year = Some(value),
				'M' => month = Some(value),
				'd' => day = Some(value),
				_ => return None,
			}
		}
		if digits.next().is_some() {
			return None;
		}
		let year = i32::try_from(year?).ok().filter(|year| *year >= 1)?;
		let month = u8::try_from(month?).ok()?;
		let day = u8::try_from(day?)
			.ok()
			.filter(|day| (1..=31).contains(day))?;
		let first = CalendarDate::new(year, month, 1)?;
		CalendarDate::new(year, month, day.min(first.days_in_month()))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn makes_input_formats_as_compose_does() {
		let cases = [
			("M/d/yy", "MM/dd/yyyy"),
			("dd.MM.yy", "dd.MM.yyyy"),
			("y. M. d.", "yyyy.MM.dd"),
			("d/M/y", "dd/MM/yyyy"),
			("y-MM-dd", "yyyy-MM-dd"),
			("dd/MM/y", "dd/MM/yyyy"),
			("MMy", "MM/yyyy"),
		];
		for (pattern, expected) in cases {
			assert_eq!(
				InputFormat::new(pattern).with_delimiters,
				expected,
				"{pattern}"
			);
		}
		assert_eq!(InputFormat::new("M/d/yy").shown(), "MM/DD/YYYY");
		assert_eq!(InputFormat::new("dd.MM.yy").digit_count(), 8);
	}

	#[test]
	fn parses_as_java_does_in_its_smart_style() {
		let format = InputFormat::new("M/d/yy");
		assert_eq!(
			format.parse("12112026", '0'),
			CalendarDate::new(2026, 12, 11)
		);
		assert_eq!(
			format.parse("02312026", '0'),
			CalendarDate::new(2026, 2, 28)
		);
		assert_eq!(format.parse("13012026", '0'), None);
		assert_eq!(format.parse("12322026", '0'), None);
		assert_eq!(format.parse("12110000", '0'), None);
		assert_eq!(
			format.parse("١٢١١٢٠٢٦", '٠'),
			CalendarDate::new(2026, 12, 11)
		);
	}

	#[test]
	fn writes_patterns_with_the_hosts_names() {
		let calendar = HostCalendar::default();
		let date = CalendarDate::new(2026, 12, 11).unwrap();
		assert_eq!(
			format_date(date, "EEEE, MMMM d, y", &calendar),
			"Friday, December 11, 2026"
		);
		assert_eq!(format_date(date, "MMM d, y", &calendar), "Dec 11, 2026");
		assert_eq!(
			format_date(date, "d 'de' LLLL ''yy", &calendar),
			"11 de December '26"
		);
		assert_eq!(InputFormat::new("dd.MM.yy").digits(date), "11122026");
	}

	#[test]
	fn fills_numbered_arguments() {
		assert_eq!(
			fill("Date out of expected year range %1$s - %2$s", &[
				"1900", "2100"
			]),
			"Date out of expected year range 1900 - 2100"
		);
		assert_eq!(localized_number(2026, 1, '٠'), "٢٠٢٦");
	}
}
