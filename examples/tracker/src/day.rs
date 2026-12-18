use gpui::android::HostCalendar;
use gpui::components::CalendarDate;
use serde::{Deserialize, Serialize};

// Howard Hinnant's civil-date epoch offset (days from 0000-03-01 to 1970-01-01).
const EPOCH_FROM_MARCH_OF_0: i64 = 719_468;

const DAYS_IN_400_YEARS: i64 = 146_097;

/// A day, as the number of days since 1 January 1970, which is how
/// [`HostCalendar::today`] counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Day(pub i64);

impl Day {
	/// The day of `date`.
	pub fn of(date: CalendarDate) -> Self {
		let month = i64::from(date.month());
		let year = i64::from(date.year()) - i64::from(month <= 2);
		let era = year.div_euclid(400);
		let year_of_era = year - era * 400;
		// The months counted from March, so that February's leap day ends the year.
		let month_from_march = (month + 9) % 12;
		let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(date.day()) - 1;
		let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
		Self(era * DAYS_IN_400_YEARS + day_of_era - EPOCH_FROM_MARCH_OF_0)
	}

	/// The calendar date of this day.
	pub fn date(self) -> CalendarDate {
		let days = self.0 + EPOCH_FROM_MARCH_OF_0;
		let era = days.div_euclid(DAYS_IN_400_YEARS);
		let day_of_era = days - era * DAYS_IN_400_YEARS;
		let year_of_era =
			(day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
		let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
		let month_from_march = (5 * day_of_year + 2) / 153;
		let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
		let month = (month_from_march + 2) % 12 + 1;
		let year = year_of_era + era * 400 + i64::from(month <= 2);
		CalendarDate::new(
			i32::try_from(year).expect("a tracked day is in a year that an i32 holds"),
			u8::try_from(month).expect("a month is from 1 to 12"),
			u8::try_from(day).expect("a day of a month is from 1 to 31"),
		)
		.expect("each day since the epoch has a date")
	}

	/// The day `days` days before this one.
	pub fn minus(self, days: i64) -> Self {
		Self(self.0 - days)
	}

	/// The day of the week, from 0 for Monday to 6 for Sunday, as [`HostCalendar`] orders their
	/// names.
	pub fn weekday(self) -> usize {
		// 1 January 1970 was a Thursday.
		usize::try_from((self.0 + 3).rem_euclid(7)).expect("a remainder of 7 is from 0 to 6")
	}

	/// The day that `text`, as `MM/DD/YYYY`, names, if it names one.
	pub fn from_typed(text: &str) -> Option<Self> {
		let mut parts = text.split('/');
		let (Some(month), Some(day), Some(year), None) =
			(parts.next(), parts.next(), parts.next(), parts.next())
		else {
			return None;
		};
		if month.len() != 2 || day.len() != 2 || year.len() != 4 {
			return None;
		}
		let date = CalendarDate::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?)?;
		Some(Self::of(date))
	}

	/// This day as `MM/DD/YYYY`, as the entry form takes it.
	pub fn typed(self) -> String {
		let date = self.date();
		format!("{:02}/{:02}/{:04}", date.month(), date.day(), date.year())
	}

	/// This day as the month's short name and the day, as "Dec 9".
	pub fn short(self, calendar: &HostCalendar) -> String {
		let date = self.date();
		format!(
			"{} {}",
			calendar.short_months[month_index(date)],
			date.day()
		)
	}

	/// This day as "Today" or "Yesterday" where it is one of those, and else as [`short`](Self::short)
	/// has it.
	pub fn relative(self, today: Self, calendar: &HostCalendar) -> String {
		match today.0 - self.0 {
			0 => "Today".to_owned(),
			1 => "Yesterday".to_owned(),
			_ => self.short(calendar),
		}
	}

	/// This day with its weekday and its month written out, as "Thursday, December 11".
	pub fn long(self, calendar: &HostCalendar) -> String {
		let date = self.date();
		format!(
			"{}, {} {}",
			calendar.weekdays[self.weekday()],
			calendar.months[month_index(date)],
			date.day()
		)
	}
}

fn month_index(date: CalendarDate) -> usize {
	usize::from(date.month() - 1)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn days_and_dates_round_trip_across_leap_years_and_the_epoch() {
		for (year, month, day, epoch_day) in [
			(1970, 1, 1, 0),
			(1969, 12, 31, -1),
			(2000, 2, 29, 11_016),
			(2024, 3, 1, 19_783),
			(2026, 12, 11, 20_798),
		] {
			let date = CalendarDate::new(year, month, day).unwrap();
			assert_eq!(Day::of(date), Day(epoch_day), "{date}");
			assert_eq!(Day(epoch_day).date(), date);
		}
		assert_eq!(Day(20_798).weekday(), 4, "11 December 2026 is a Friday");
	}

	#[test]
	fn typed_dates_are_whole_and_real() {
		assert_eq!(Day::from_typed("12/11/2026"), Some(Day(20_798)));
		assert_eq!(Day(20_798).typed(), "12/11/2026");
		for text in [
			"12/11/26",
			"13/01/2026",
			"02/30/2026",
			"12/11",
			"1/11/2026",
			"",
		] {
			assert_eq!(Day::from_typed(text), None, "{text:?} is no date");
		}
	}
}
