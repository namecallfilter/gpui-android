use std::time::{Duration, Instant};

use gpui::SharedString;
use gpui::android::HostCalendar;

const GROUPED: u16 = 5;

/// When a message was sent. Messages of the sample conversations were sent at a minute of a day
/// before the app started, and the rest while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sent {
	/// `minute` minutes past midnight, `day` days from today: 0 today and -1 yesterday.
	At { day: i16, minute: u16 },
	/// While the app runs.
	Now(Instant),
}

impl Sent {
	/// `hour`:`minute` on the day `day` days from today.
	#[must_use]
	pub const fn at(day: i16, hour: u16, minute: u16) -> Self {
		Self::At {
			day,
			minute: hour * 60 + minute,
		}
	}

	/// The day it was sent on, in days from today.
	#[must_use]
	pub fn day(self) -> i16 {
		match self {
			Self::At { day, .. } => day,
			Self::Now(_) => 0,
		}
	}

	/// Whether a message sent at `self` and one sent at `other` by the same author belong in one
	/// group of bubbles.
	#[must_use]
	pub fn is_near(self, other: Self) -> bool {
		match (self, other) {
			(
				Self::At { day, minute },
				Self::At {
					day: other_day,
					minute: other_minute,
				},
			) => day == other_day && minute.abs_diff(other_minute) <= GROUPED,
			(Self::Now(_), Self::Now(_)) => true,
			_ => false,
		}
	}

	/// The time of day, as a thread shows it under a group of bubbles.
	#[must_use]
	pub fn time(self) -> SharedString {
		match self {
			Self::At { minute, .. } => clock(minute),
			Self::Now(instant) => ago(instant.elapsed()),
		}
	}

	/// The time, or the day if it was not today, as the inbox shows it.
	#[must_use]
	pub fn short(self, calendar: &HostCalendar) -> SharedString {
		match self.day() {
			0 => self.time(),
			-1 => "Yesterday".into(),
			day => weekday(day, calendar)
				.chars()
				.take(3)
				.collect::<String>()
				.into(),
		}
	}
}

/// The header of the messages sent `day` days from today.
#[must_use]
pub fn day_label(day: i16, calendar: &HostCalendar) -> SharedString {
	match day {
		0 => "Today".into(),
		-1 => "Yesterday".into(),
		day => weekday(day, calendar),
	}
}

fn weekday(day: i16, calendar: &HostCalendar) -> SharedString {
	// 1 January 1970, day 0, was a Thursday, and the calendar's weekdays start on Monday.
	let monday_based = (calendar.today + i64::from(day) + 3).rem_euclid(7);
	let index = usize::try_from(monday_based).expect("a remainder of 7 is a weekday");
	calendar.weekdays[index].clone()
}

fn clock(minute: u16) -> SharedString {
	let (hour, minute) = (minute / 60, minute % 60);
	let half = if hour < 12 { "AM" } else { "PM" };
	let hour = match hour % 12 {
		0 => 12,
		hour => hour,
	};
	format!("{hour}:{minute:02} {half}").into()
}

fn ago(elapsed: Duration) -> SharedString {
	match elapsed.as_secs() / 60 {
		0 => "Now".into(),
		minutes @ 1..60 => format!("{minutes} min").into(),
		minutes => format!("{} hr", minutes / 60).into(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_clock_has_twelve_hours_from_midnight_and_from_noon() {
		assert_eq!(clock(0), "12:00 AM");
		assert_eq!(clock(9 * 60 + 41), "9:41 AM");
		assert_eq!(clock(12 * 60 + 5), "12:05 PM");
		assert_eq!(clock(23 * 60 + 59), "11:59 PM");
	}

	#[test]
	fn messages_of_one_author_group_within_five_minutes_of_one_day() {
		let morning = Sent::at(0, 9, 41);
		assert!(morning.is_near(Sent::at(0, 9, 46)));
		assert!(!morning.is_near(Sent::at(0, 9, 47)));
		assert!(!morning.is_near(Sent::at(-1, 9, 41)));
		assert!(!morning.is_near(Sent::Now(Instant::now())));
	}
}
