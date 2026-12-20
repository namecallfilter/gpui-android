use std::time::Duration;
#[cfg(any(target_os = "android", test))]
use std::{array, str};

use gpui_android_wire::Sides;

use crate::android::{HostCalendar, HostStrings, SystemPalette};
use crate::{
	Corners, Edges, InteractiveElement, Pixels, SharedString, Size, WindowAppearance, px, size,
};

/// What a host tells the app of its view and the screen the view is on. The host tells it when it
/// attaches and whenever it changes, and every view is rendered again then.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Environment {
	/// The size of the host's view.
	pub viewport_size: Size<Pixels>,
	/// The number of device pixels to a pixel, which is Android's density-independent pixel.
	pub scale_factor: f32,
	/// How many times its size the host draws text, as the user set in the system's settings.
	pub font_scale: f32,
	/// How many times as long as its own an animation takes, from 0 to 20, as Android's animator
	/// duration scale has it: the scale that developer options set, and 0 while the user has
	/// removed animations or battery saver is on.
	pub animator_duration_scale: f32,
	/// How long UI with controls that hides itself after a while stays at least: the timeout that
	/// the user set in Android's accessibility settings or, where they set none, the longest that an
	/// accessibility service asked for, and zero where none did.
	/// [`recommended_timeout`](super::WindowExt::recommended_timeout) follows it.
	pub interactive_ui_timeout: Duration,
	/// How long UI with text or icons that hides itself after a while stays at least, which the
	/// user or a service asks for as for UI with controls.
	pub non_interactive_ui_timeout: Duration,
	/// Whether a touch exploration service, such as a screen reader, is on, as Android's
	/// `AccessibilityManager.isTouchExplorationEnabled` says.
	/// [`is_touch_exploration_enabled`](super::WindowExt::is_touch_exploration_enabled) gives it.
	pub touch_exploration_enabled: bool,
	/// How far the system bars and the display cutout cover the host's view at each edge.
	pub safe_area: Edges<Pixels>,
	/// How far each kind of system UI covers the host's view at each edge.
	pub window_insets: WindowInsets,
	/// The radius of the display's rounded corner at each corner of the host's window, as
	/// Android's `WindowInsets.getRoundedCorner` has it from Android 12 on: 0 where the window does
	/// not reach a rounded corner of the display, and before Android 12.
	pub display_corner_radii: Corners<Pixels>,
	/// The width that Android first measures a dialog window that wraps its content at, the
	/// platform's `config_prefDialogWidth` for the screen: 320 dp on a phone, and on a device that
	/// has no resource by that name, which is not a public one.
	pub preferred_dialog_width: Pixels,
	/// Dark while the system is in dark mode, and light otherwise.
	pub appearance: WindowAppearance,
	/// The contrast that the user set in Android's settings, from -1 to 1, where 0 is the standard
	/// contrast and 1 the highest, as Android's `UiModeManager.getContrast` has it from Android 14
	/// on, and 0 before.
	pub contrast: f32,
	/// How much the user has Android add to the weight of text, as Android's
	/// `Configuration.fontWeightAdjustment` has it from Android 12 on: 300 while bold text is on,
	/// and 0 while it is off and before Android 12.
	pub font_weight_adjustment: i32,
	/// Whether the user tells the time on the 24-hour clock, as Android's
	/// `DateFormat.is24HourFormat` says: what they set in the system's settings, or what their
	/// locale has where they set nothing.
	pub is_24_hour_format: bool,
	/// The system's color palette, which Android has from Android 12 on.
	pub system_palette: Option<Box<SystemPalette>>,
	/// Which way the host lays the window out.
	pub layout_direction: LayoutDirection,
	/// The user's locales, the one they prefer first, each as a BCP 47 language tag such as `ar-EG`.
	pub locales: Vec<SharedString>,
	/// The strings that the host has in the first of those locales that they are translated to.
	pub host_strings: Box<HostStrings>,
	/// Today, and how the first of those locales names and writes dates.
	pub host_calendar: Box<HostCalendar>,
}

impl Default for Environment {
	/// The environment of a view that no host has told of: empty, at one device pixel to the pixel,
	/// with text at its size, animations at their own durations, UI that hides itself at its own
	/// timeout, touch exploration off, nothing over it, dialogs preferred 320 dp wide, as on a
	/// phone, light, at the standard contrast and text weight, on the 12-hour clock, with no system
	/// palette, from left to right, with no locales, with strings in English and with the calendar
	/// of the United States on 1 January 1970.
	fn default() -> Self {
		Self {
			viewport_size: size(px(0.), px(0.)),
			scale_factor: 1.,
			font_scale: 1.,
			animator_duration_scale: 1.,
			interactive_ui_timeout: Duration::ZERO,
			non_interactive_ui_timeout: Duration::ZERO,
			touch_exploration_enabled: false,
			safe_area: Edges::default(),
			window_insets: WindowInsets::default(),
			display_corner_radii: Corners::default(),
			preferred_dialog_width: px(320.),
			appearance: WindowAppearance::Light,
			contrast: 0.,
			font_weight_adjustment: 0,
			is_24_hour_format: false,
			system_palette: None,
			layout_direction: LayoutDirection::LeftToRight,
			locales: Vec::new(),
			host_strings: Box::default(),
			host_calendar: Box::default(),
		}
	}
}

/// How far each kind of system UI covers the host's view at each edge, as Android's
/// `WindowInsets.getInsets` has it for each type. An edge's inset is how far in from that edge of the
/// view the UI reaches, 0 where it does not reach the view. Before Android 11, which has no insets of
/// each type, the status bars are the system window's inset at the top, the navigation bars its
/// insets at the other edges, and the keyboard what the system window covers at the bottom beyond
/// them.
///
/// See [`WindowExt::window_insets`](super::WindowExt::window_insets).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct WindowInsets {
	/// The status bar, and the bar of a window's caption where it has one.
	pub status_bars: Edges<Pixels>,
	/// The navigation bar, and the taskbar where it shows.
	pub navigation_bars: Edges<Pixels>,
	/// The display cutout: the camera's notch or hole.
	pub display_cutout: Edges<Pixels>,
	/// Where Android takes a swipe for a system gesture, such as going back or home, before the app
	/// gets it.
	pub system_gestures: Edges<Pixels>,
	/// The keyboard: how far up from the bottom of the view it covers it, at the
	/// [`bottom`](Edges::bottom).
	pub ime: Edges<Pixels>,
	/// How far the system bars and the display cutout cover the view while the bars are shown, as
	/// Android's `WindowInsets.getInsetsIgnoringVisibility` has it: the
	/// [`safe_area`](Environment::safe_area) while the bars are shown, and what they would cover
	/// while they are hidden, as in a full-screen video player.
	pub stable: Edges<Pixels>,
}

/// Which way the host lays a window out.
///
/// GPUI names the horizontal edges left and right. Here they are the edges that the window starts
/// and ends at: in a window that is laid out from right to left, the host shows the mirror image of
/// what the app lays out, so `left`, `pl` and `rounded_tl` are at the right, a row starts at the
/// right, each x that the app gives or is told, as of a mouse event, a scroll or a drag, grows to the
/// left, and a back gesture from the right edge of the screen is one from the left. Text is not
/// mirrored, nor are a rotation and a box shadow's offset, and an image, an SVG or a canvas's drawing
/// is only if it is [`auto_mirrored`](super::StyledExt::auto_mirrored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutDirection {
	#[default]
	LeftToRight,
	/// As for a user whose language is Arabic, Hebrew or Persian.
	RightToLeft,
}

/// What this engine adds to [`InteractiveElement`]: padding by the safe area.
pub trait SafeAreaElement: InteractiveElement {
	/// Pad the element by the safe area: at each edge, how far the system bars and the display
	/// cutout cover the host's view is added to the element's own padding. This is
	/// [`safe_area_padding_at`](Self::safe_area_padding_at)`(Sides::ALL)`.
	///
	/// The host pads it as soon as they move, without waiting for a render. It adds what covers
	/// the edges of its view, so the element is one that reaches those edges, such as the root.
	/// An edge padded by a fraction of the parent's width cannot be added to, and is padded by the
	/// safe area alone where that covers it.
	///
	/// See [`WindowExt::safe_area_insets`](super::WindowExt::safe_area_insets) for how far they reach.
	#[must_use]
	fn safe_area_padding(self) -> Self {
		self.safe_area_padding_at(Sides::ALL)
	}

	/// Pad the element by the safe area at `sides` alone, as
	/// [`safe_area_padding`](Self::safe_area_padding) pads it at all four. A bar at the bottom of
	/// the window is padded at its left, its right and its bottom, and not at its top. The sides
	/// replace any that an earlier call named, so `Sides::NONE` stops the padding.
	#[must_use]
	fn safe_area_padding_at(mut self, sides: Sides) -> Self {
		self.interactivity().extras_mut().safe_area_padding = sides;
		self
	}
}

impl<E: InteractiveElement> SafeAreaElement for E {}

#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone)]
pub(crate) struct CalendarNames {
	months: [SharedString; 12],
	standalone_months: [SharedString; 12],
	short_months: [SharedString; 12],
	weekdays: [SharedString; 7],
	standalone_weekdays: [SharedString; 7],
	narrow_weekdays: [SharedString; 7],
	short_date_pattern: SharedString,
	year_month_pattern: SharedString,
	year_abbr_month_day_pattern: SharedString,
	year_month_weekday_day_pattern: SharedString,
	zero_digit: char,
}

#[cfg(any(target_os = "android", test))]
impl CalendarNames {
	pub(crate) fn to_host_calendar(&self, first_day_of_week: u8, today: i64) -> Box<HostCalendar> {
		Box::new(HostCalendar {
			today,
			first_day_of_week,
			months: self.months.clone(),
			standalone_months: self.standalone_months.clone(),
			short_months: self.short_months.clone(),
			weekdays: self.weekdays.clone(),
			standalone_weekdays: self.standalone_weekdays.clone(),
			narrow_weekdays: self.narrow_weekdays.clone(),
			short_date_pattern: self.short_date_pattern.clone(),
			year_month_pattern: self.year_month_pattern.clone(),
			year_abbr_month_day_pattern: self.year_abbr_month_day_pattern.clone(),
			year_month_weekday_day_pattern: self.year_month_weekday_day_pattern.clone(),
			zero_digit: self.zero_digit,
		})
	}
}

/// Locale tags, localized host strings, and calendar names unpacked from a single JNI byte buffer
/// encoded by Kotlin's `LocaleStrings`.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone)]
pub(crate) struct PackedLocaleStrings {
	pub(crate) locales: Vec<SharedString>,
	pub(crate) host_strings: Box<HostStrings>,
	pub(crate) calendar_names: Box<CalendarNames>,
}

#[cfg(any(target_os = "android", test))]
impl PackedLocaleStrings {
	/// Decodes `bytes`, which holds little-endian `u32`-length-prefixed UTF-8 strings: first the
	/// comma-separated `locales` tag list, then a little-endian `u32` count of [`HostStrings`] and
	/// that many pairs of a string's key and the string, then the 62 [`CalendarNames`] fields.
	///
	/// # Panics
	///
	/// Panics if `bytes` is truncated, contains invalid UTF-8, has trailing bytes, gives a host
	/// string that [`HostStrings`] does not have or a number of them other than it has, or gives an
	/// empty zero-digit string.
	pub(crate) fn decode(mut bytes: &[u8]) -> Self {
		fn next_u32(bytes: &mut &[u8]) -> usize {
			let (len_bytes, rest) = bytes
				.split_first_chunk::<4>()
				.expect("packed locale strings hold a 4-byte length or count");
			*bytes = rest;
			usize::try_from(u32::from_le_bytes(*len_bytes)).expect("a `u32` fits in `usize`")
		}
		fn next_str<'a>(bytes: &mut &'a [u8]) -> &'a str {
			let len = next_u32(bytes);
			let (utf8, rest) = bytes
				.split_at_checked(len)
				.expect("packed locale strings hold the full UTF-8 bytes of each string");
			*bytes = rest;
			str::from_utf8(utf8).expect("the host encodes packed strings as UTF-8")
		}
		let locales = next_str(&mut bytes)
			.split(',')
			.map(|tag| tag.to_owned().into())
			.collect();
		let mut host_strings = Box::<HostStrings>::default();
		let given = next_u32(&mut bytes);
		for _ in 0..given {
			let key = next_str(&mut bytes);
			let value = next_str(&mut bytes);
			*host_strings.get_mut(key).unwrap_or_else(|| {
				panic!("the host gives a string `{key}` that `HostStrings` does not have")
			}) = value.to_owned().into();
		}
		assert_eq!(
			given,
			HostStrings::KEYS.len(),
			"the host gives as many strings as `HostStrings` has"
		);
		let mut next = || -> SharedString { next_str(&mut bytes).to_owned().into() };
		let calendar_names = Box::new(CalendarNames {
			months: array::from_fn(|_| next()),
			standalone_months: array::from_fn(|_| next()),
			short_months: array::from_fn(|_| next()),
			weekdays: array::from_fn(|_| next()),
			standalone_weekdays: array::from_fn(|_| next()),
			narrow_weekdays: array::from_fn(|_| next()),
			short_date_pattern: next(),
			year_month_pattern: next(),
			year_abbr_month_day_pattern: next(),
			year_month_weekday_day_pattern: next(),
			zero_digit: next()
				.chars()
				.next()
				.expect("the host gives the zero digit as a string of it"),
		});
		assert!(
			bytes.is_empty(),
			"packed locale strings had {} unexpected trailing bytes",
			bytes.len()
		);
		Self {
			locales,
			host_strings,
			calendar_names,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The bytes that the host packs `locales`, `host_strings` and the calendar names in.
	fn pack(locales: &str, host_strings: &[(&str, String)], calendar: &[String]) -> Vec<u8> {
		fn put(out: &mut Vec<u8>, text: &str) {
			let len = u32::try_from(text.len()).expect("test string fits in u32");
			out.extend_from_slice(&len.to_le_bytes());
			out.extend_from_slice(text.as_bytes());
		}
		let mut out = Vec::new();
		put(&mut out, locales);
		let count = u32::try_from(host_strings.len()).expect("test strings are few");
		out.extend_from_slice(&count.to_le_bytes());
		for (key, text) in host_strings {
			put(&mut out, key);
			put(&mut out, text);
		}
		for text in calendar {
			put(&mut out, text);
		}
		out
	}

	fn host_strings() -> Vec<(&'static str, String)> {
		HostStrings::KEYS
			.iter()
			.map(|&key| (key, format!("host {key}")))
			.collect()
	}

	fn calendar() -> Vec<String> {
		let mut strings: Vec<String> = (0..57).map(|index| format!("cal-{index}")).collect();
		strings.extend(["d/M/yy", "MMMM y", "d MMM y", "EEEE، d MMMM y", "٠"].map(String::from));
		strings
	}

	#[test]
	fn decodes_packed_locales_host_strings_by_key_and_calendar_names() {
		let mut host_strings = host_strings();
		host_strings.reverse();
		let decoded = PackedLocaleStrings::decode(&pack("ar-EG,en-US", &host_strings, &calendar()));

		assert_eq!(decoded.locales, [
			SharedString::from("ar-EG"),
			SharedString::from("en-US")
		]);
		assert_eq!(decoded.host_strings.bottom_sheet, "host bottom_sheet");
		assert_eq!(decoded.host_strings.minute_error, "host minute_error");

		let calendar = decoded.calendar_names.to_host_calendar(6, 20_000);
		assert_eq!(calendar.first_day_of_week, 6);
		assert_eq!(calendar.today, 20_000);
		assert_eq!(calendar.months[0], "cal-0");
		assert_eq!(calendar.narrow_weekdays[6], "cal-56");
		assert_eq!(calendar.year_month_weekday_day_pattern, "EEEE، d MMMM y");
		assert_eq!(calendar.zero_digit, '٠');
	}

	#[test]
	#[should_panic(expected = "a string `bottom_sheets` that `HostStrings` does not have")]
	fn rejects_a_host_string_that_host_strings_does_not_have() {
		let mut host_strings = host_strings();
		host_strings[0].0 = "bottom_sheets";
		let _ = PackedLocaleStrings::decode(&pack("en-US", &host_strings, &calendar()));
	}

	#[test]
	#[should_panic(expected = "as many strings as `HostStrings` has")]
	fn rejects_packed_locale_strings_without_every_host_string() {
		let mut host_strings = host_strings();
		host_strings.pop();
		let _ = PackedLocaleStrings::decode(&pack("en-US", &host_strings, &calendar()));
	}

	#[test]
	#[should_panic(expected = "unexpected trailing bytes")]
	fn rejects_trailing_bytes_in_packed_locale_strings() {
		let mut bytes = pack("en-US", &host_strings(), &calendar());
		bytes.push(0);
		let _ = PackedLocaleStrings::decode(&bytes);
	}

	#[test]
	fn a_host_string_is_found_by_its_key() {
		let strings = HostStrings::default();
		assert_eq!(
			strings.get("date_picker_title"),
			Some(&strings.date_picker_title)
		);
		assert_eq!(strings.get("gpui_date_picker_title"), None);
	}
}
