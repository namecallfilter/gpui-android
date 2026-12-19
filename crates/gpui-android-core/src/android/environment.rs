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
	/// How far the system bars and the display cutout cover the host's view at each edge while the
	/// bars are shown, as Android's `WindowInsets.getInsetsIgnoringVisibility` has it: the
	/// [`safe_area`](Self::safe_area) while the bars are shown, and what they would cover while
	/// they are hidden, as in a full-screen video player.
	pub stable_safe_area: Edges<Pixels>,
	/// The radius of the display's rounded corner at each corner of the host's window, as
	/// Android's `WindowInsets.getRoundedCorner` has it from Android 12 on: 0 where the window does
	/// not reach a rounded corner of the display, and before Android 12.
	pub display_corner_radii: Corners<Pixels>,
	/// How far up from the bottom of the host's view the keyboard covers it.
	pub keyboard_inset: Pixels,
	/// The width that Android first measures a dialog window that wraps its content at, the
	/// platform's `config_prefDialogWidth` for the screen: 320 dp on a phone, and on a device that
	/// has no resource by that name, which is not a public one.
	pub preferred_dialog_width: Pixels,
	/// Dark while the system is in dark mode, and light otherwise.
	pub appearance: WindowAppearance,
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
	/// phone, light, with no system palette, from left to right, with no locales, with strings in English
	/// and with the calendar of the United States on 1 January 1970.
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
			stable_safe_area: Edges::default(),
			display_corner_radii: Corners::default(),
			keyboard_inset: px(0.),
			preferred_dialog_width: px(320.),
			appearance: WindowAppearance::Light,
			system_palette: None,
			layout_direction: LayoutDirection::LeftToRight,
			locales: Vec::new(),
			host_strings: Box::default(),
			host_calendar: Box::default(),
		}
	}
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
	/// comma-separated `locales` tag list, then the 53 [`HostStrings`] fields, then the 62
	/// [`CalendarNames`] fields.
	///
	/// # Panics
	///
	/// Panics if `bytes` is truncated, contains invalid UTF-8, has trailing bytes, or gives an
	/// empty zero-digit string.
	pub(crate) fn decode(mut bytes: &[u8]) -> Self {
		fn next_str<'a>(bytes: &mut &'a [u8]) -> &'a str {
			let (len_bytes, rest) = bytes
				.split_first_chunk::<4>()
				.expect("packed locale strings hold a 4-byte length for each string");
			let len = usize::try_from(u32::from_le_bytes(*len_bytes))
				.expect("a packed string length fits in `usize`");
			let (utf8, rest) = rest
				.split_at_checked(len)
				.expect("packed locale strings hold the full UTF-8 bytes of each string");
			*bytes = rest;
			str::from_utf8(utf8).expect("the host encodes packed strings as UTF-8")
		}
		let locales = next_str(&mut bytes)
			.split(',')
			.map(|tag| tag.to_owned().into())
			.collect();
		let mut next = || -> SharedString { next_str(&mut bytes).to_owned().into() };
		let host_strings = Box::new(HostStrings {
			bottom_sheet: next(),
			drag_handle: next(),
			dialog: next(),
			alert: next(),
			dismiss: next(),
			navigation_rail: next(),
			navigation_menu: next(),
			tooltip: next(),
			show_tooltip: next(),
			range_start: next(),
			range_end: next(),
			side_sheet: next(),
			menu_expanded: next(),
			menu_collapsed: next(),
			toggle_dropdown_menu: next(),
			search: next(),
			suggestions_available: next(),
			date_picker_title: next(),
			date_picker_headline: next(),
			date_picker_switch_to_year_selection: next(),
			date_picker_switch_to_day_selection: next(),
			date_picker_switch_to_next_month: next(),
			date_picker_switch_to_previous_month: next(),
			date_picker_navigate_to_year_description: next(),
			date_picker_headline_description: next(),
			date_picker_no_selection_description: next(),
			date_picker_today_description: next(),
			date_picker_year_picker_pane_title: next(),
			date_input_title: next(),
			date_input_headline: next(),
			date_input_label: next(),
			date_input_headline_description: next(),
			date_input_no_input_description: next(),
			date_input_invalid_not_allowed: next(),
			date_input_invalid_for_pattern: next(),
			date_input_invalid_year_range: next(),
			date_picker_switch_to_calendar_mode: next(),
			date_picker_switch_to_input_mode: next(),
			am: next(),
			pm: next(),
			select_am_or_pm: next(),
			select_hour: next(),
			select_minutes: next(),
			hour_suffix: next(),
			hour_24h_suffix: next(),
			minute_suffix: next(),
			hour: next(),
			minute: next(),
			hour_text_field: next(),
			minute_text_field: next(),
			hour_error: next(),
			hour_error_24h: next(),
			minute_error: next(),
		});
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

	fn pack(strings: &[&str]) -> Vec<u8> {
		let mut out = Vec::new();
		for text in strings {
			let len = u32::try_from(text.len()).expect("test string fits in u32");
			out.extend_from_slice(&len.to_le_bytes());
			out.extend_from_slice(text.as_bytes());
		}
		out
	}

	#[test]
	fn decodes_packed_locales_host_strings_and_calendar_names() {
		let mut strings: Vec<String> = Vec::with_capacity(1 + 53 + 62);
		strings.push("ar-EG,en-US".to_owned());
		for index in 0..53 {
			strings.push(format!("host-{index}"));
		}
		for index in 0..57 {
			strings.push(format!("cal-{index}"));
		}
		strings.push("d/M/yy".to_owned());
		strings.push("MMMM y".to_owned());
		strings.push("d MMM y".to_owned());
		strings.push("EEEE، d MMMM y".to_owned());
		strings.push("٠".to_owned());

		let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
		let decoded = PackedLocaleStrings::decode(&pack(&refs));

		assert_eq!(decoded.locales, [
			SharedString::from("ar-EG"),
			SharedString::from("en-US")
		]);
		assert_eq!(decoded.host_strings.bottom_sheet, "host-0");
		assert_eq!(decoded.host_strings.minute_error, "host-52");

		let calendar = decoded.calendar_names.to_host_calendar(6, 20_000);
		assert_eq!(calendar.first_day_of_week, 6);
		assert_eq!(calendar.today, 20_000);
		assert_eq!(calendar.months[0], "cal-0");
		assert_eq!(calendar.narrow_weekdays[6], "cal-56");
		assert_eq!(calendar.year_month_weekday_day_pattern, "EEEE، d MMMM y");
		assert_eq!(calendar.zero_digit, '٠');
	}

	#[test]
	#[should_panic(expected = "unexpected trailing bytes")]
	fn rejects_trailing_bytes_in_packed_locale_strings() {
		let mut strings: Vec<String> = vec!["0".to_owned(); 1 + 53 + 62];
		strings[0] = "en-US".to_owned();
		let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
		let mut bytes = pack(&refs);
		bytes.push(0);
		let _ = PackedLocaleStrings::decode(&bytes);
	}
}
