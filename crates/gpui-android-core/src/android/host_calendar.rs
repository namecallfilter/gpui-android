use crate::SharedString;

/// The user's calendar as the host has it: what day it is where they are, and how the first of
/// their [locales](super::WindowExt::locales) names the months and the days of the week, writes
/// a date and its digits, as Java's `java.time` and Android's `DateFormat` have them in the
/// Gregorian calendar.
///
/// A pattern is one of Unicode's date patterns, as `DateTimeFormatter.ofPattern` reads it: `y`
/// is the year, `M` the month as it is written in a date and `L` as it is written alone, `d` the
/// day of the month, `E` the day of the week, letters between `'` are written as they are, and a
/// letter's count is the width it is written in.
///
/// See [`WindowExt::host_calendar`](super::WindowExt::host_calendar).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostCalendar {
	/// Today in the user's time zone, as the number of days since 1 January 1970, as Java's
	/// `LocalDate.toEpochDay` counts them. The host tells the app again when the date, the time or
	/// the time zone changes.
	pub today: i64,
	/// The day that a week starts on, from 1 for Monday to 7 for Sunday, as ISO 8601 numbers the
	/// days.
	pub first_day_of_week: u8,
	/// The full name of each month, from January, as it is written in a date: "December" in
	/// English, `MMMM`.
	pub months: [SharedString; 12],
	/// The full name of each month as it is written alone, `LLLL`.
	pub standalone_months: [SharedString; 12],
	/// The short name of each month as it is written in a date: "Dec" in English, `MMM`.
	pub short_months: [SharedString; 12],
	/// The full name of each day of the week, from Monday, as it is written in a date: "Friday"
	/// in English, `EEEE`.
	pub weekdays: [SharedString; 7],
	/// The full name of each day of the week, from Monday, as it is written alone, `cccc`.
	pub standalone_weekdays: [SharedString; 7],
	/// The narrow name of each day of the week, from Monday, as it is written alone: "F" in
	/// English, `ccccc`.
	pub narrow_weekdays: [SharedString; 7],
	/// The pattern of a short date, "M/d/yy" in English, as Java's
	/// `DateTimeFormatterBuilder.getLocalizedDateTimePattern` gives it for `FormatStyle.SHORT`.
	pub short_date_pattern: SharedString,
	/// The pattern of a month and its year, "MMMM y" in English, Android's best pattern for the
	/// skeleton `yMMMM`.
	pub year_month_pattern: SharedString,
	/// The pattern of a date with the month's short name, "MMM d, y" in English, Android's best
	/// pattern for the skeleton `yMMMd`.
	pub year_abbr_month_day_pattern: SharedString,
	/// The pattern of a date with the day of the week, "EEEE, MMMM d, y" in English, Android's
	/// best pattern for the skeleton `yMMMMEEEEd`.
	pub year_month_weekday_day_pattern: SharedString,
	/// The digit zero of the locale's numbers, after which its other nine digits come, as Java's
	/// `DecimalStyle.getZeroDigit` gives it: `0` in English and `٠` in Arabic.
	pub zero_digit: char,
}

const MONTHS: [&str; 12] = [
	"January",
	"February",
	"March",
	"April",
	"May",
	"June",
	"July",
	"August",
	"September",
	"October",
	"November",
	"December",
];

const WEEKDAYS: [&str; 7] = [
	"Monday",
	"Tuesday",
	"Wednesday",
	"Thursday",
	"Friday",
	"Saturday",
	"Sunday",
];

impl Default for HostCalendar {
	/// The calendar of English in the United States on 1 January 1970, which a window has until a
	/// host gives it the user's.
	fn default() -> Self {
		Self {
			today: 0,
			first_day_of_week: 7,
			months: MONTHS.map(SharedString::from),
			standalone_months: MONTHS.map(SharedString::from),
			short_months: MONTHS.map(|month| SharedString::from(&month[..3])),
			weekdays: WEEKDAYS.map(SharedString::from),
			standalone_weekdays: WEEKDAYS.map(SharedString::from),
			narrow_weekdays: WEEKDAYS.map(|day| SharedString::from(&day[..1])),
			short_date_pattern: "M/d/yy".into(),
			year_month_pattern: "MMMM y".into(),
			year_abbr_month_day_pattern: "MMM d, y".into(),
			year_month_weekday_day_pattern: "EEEE, MMMM d, y".into(),
			zero_digit: '0',
		}
	}
}
