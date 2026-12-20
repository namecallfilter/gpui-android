use crate::SharedString;

macro_rules! host_strings {
	($($(#[doc = $doc:literal])* $key:ident: $english:literal,)*) => {
		/// What Material's components say where the app gives them no words of their own, in the
		/// user's language: what UI that comes and goes says of itself to accessibility services,
		/// and the words of a time picker. The host has each as an Android string resource with
		/// Compose's or Material Components for Android's translations, which it gives the app by
		/// the resource's name without its `gpui_` prefix: the name of the field here.
		///
		/// See [`WindowExt::host_strings`](super::WindowExt::host_strings).
		#[derive(Debug, Clone, PartialEq, Eq)]
		#[non_exhaustive]
		pub struct HostStrings {
			$($(#[doc = $doc])* pub $key: SharedString,)*
		}

		impl Default for HostStrings {
			/// The strings in English, which a window has until a host gives it others.
			fn default() -> Self {
				Self {
					$($key: $english.into(),)*
				}
			}
		}

		impl HostStrings {
			/// The key of each string.
			#[cfg(any(target_os = "android", test))]
			pub(crate) const KEYS: &[&str] = &[$(stringify!($key)),*];

			/// The string that the host gives by `key`, the name of its field, if it has one by
			/// that name.
			#[must_use]
			pub fn get(&self, key: &str) -> Option<&SharedString> {
				match key {
					$(stringify!($key) => Some(&self.$key),)*
					_ => None,
				}
			}

			#[cfg(any(target_os = "android", test))]
			pub(crate) fn get_mut(&mut self, key: &str) -> Option<&mut SharedString> {
				match key {
					$(stringify!($key) => Some(&mut self.$key),)*
					_ => None,
				}
			}
		}
	};
}

host_strings! {
	/// The title of a bottom sheet's pane, "Bottom Sheet" in English.
	bottom_sheet: "Bottom Sheet",
	/// The label of a bottom sheet's drag handle, "Drag handle" in English.
	drag_handle: "Drag handle",
	/// The title of a dialog's pane, "Dialog" in English.
	dialog: "Dialog",
	/// The title of a snackbar's pane, "Alert" in English.
	alert: "Alert",
	/// The label of the button that dismisses a snackbar, "Dismiss" in English.
	dismiss: "Dismiss",
	/// The title of an expanded navigation rail's pane, "Navigation rail" in English.
	navigation_rail: "Navigation rail",
	/// The title of a navigation drawer's pane, "Navigation menu" in English.
	navigation_menu: "Navigation menu",
	/// The title of a tooltip's pane, "Tooltip" in English.
	tooltip: "Tooltip",
	/// The label of the long press that shows a tooltip, "Show tooltip" in English.
	show_tooltip: "Show tooltip",
	/// The label of the thumb at the start of a range slider, "Range start" in English.
	range_start: "Range start",
	/// The label of the thumb at the end of a range slider, "Range end" in English.
	range_end: "Range end",
	/// The title of a side sheet's pane, "Side Sheet" in English.
	side_sheet: "Side Sheet",
	/// What an exposed dropdown menu's toggle says while its menu is shown, "Expanded" in
	/// English.
	menu_expanded: "Expanded",
	/// What an exposed dropdown menu's toggle says while its menu is hidden, "Collapsed" in
	/// English.
	menu_collapsed: "Collapsed",
	/// The label of an exposed dropdown menu's toggle, "Toggle dropdown menu" in English.
	toggle_dropdown_menu: "Toggle dropdown menu",
	/// The label of a search bar's field, "Search" in English.
	search: "Search",
	/// What a search bar's field says while its suggestions are shown, "Suggestions below" in
	/// English.
	suggestions_available: "Suggestions below",
	/// The title of a date picker, "Select date" in English.
	date_picker_title: "Select date",
	/// A date picker's headline while no date is selected, "Selected date" in English.
	date_picker_headline: "Selected date",
	/// What a date picker's year menu button says while the days are shown, "Activate to change the
	/// year" in English.
	date_picker_switch_to_year_selection: "Activate to change the year",
	/// What a date picker's year menu button says while the years are shown, "Activate to change
	/// month and date" in English.
	date_picker_switch_to_day_selection: "Activate to change month and date",
	/// The label of a date picker's button to the next month, "Change to next month" in English.
	date_picker_switch_to_next_month: "Change to next month",
	/// The label of a date picker's button to the previous month, "Change to previous month" in
	/// English.
	date_picker_switch_to_previous_month: "Change to previous month",
	/// The label of a year in a date picker's years, "Navigate to year %1$s" in English, where
	/// `%1$s` is the year.
	date_picker_navigate_to_year_description: "Navigate to year %1$s",
	/// What a date picker's headline says, "Current selection: %1$s" in English, where `%1$s` is
	/// the selected date.
	date_picker_headline_description: "Current selection: %1$s",
	/// What a date picker's headline says is selected while no date is, "None" in English.
	date_picker_no_selection_description: "None",
	/// What a date picker says before today's date, "Today" in English.
	date_picker_today_description: "Today",
	/// The title of a date picker's pane of years, "Year picker visible" in English.
	date_picker_year_picker_pane_title: "Year picker visible",
	/// The title of a date input, "Select date" in English.
	date_input_title: "Select date",
	/// A date input's headline while no date is entered, "Entered date" in English.
	date_input_headline: "Entered date",
	/// The label of a date input's field, "Date" in English.
	date_input_label: "Date",
	/// What a date input's headline says, "Entered date: %1$s" in English, where `%1$s` is the
	/// entered date.
	date_input_headline_description: "Entered date: %1$s",
	/// What a date input's headline says is entered while no date is, "None" in English.
	date_input_no_input_description: "None",
	/// The error of a date that cannot be selected, "Date not allowed: %1$s" in English, where
	/// `%1$s` is the date.
	date_input_invalid_not_allowed: "Date not allowed: %1$s",
	/// The error of a date that does not parse, "Date does not match expected pattern: %1$s" in
	/// English, where `%1$s` is the pattern.
	date_input_invalid_for_pattern: "Date does not match expected pattern: %1$s",
	/// The error of a date out of the years that can be selected, "Date out of expected year range
	/// %1$s - %2$s" in English, where `%1$s` and `%2$s` are the first year and the last.
	date_input_invalid_year_range: "Date out of expected year range %1$s - %2$s",
	/// The label of a date input's button to a date picker, "Switch to calendar input mode" in
	/// English.
	date_picker_switch_to_calendar_mode: "Switch to calendar input mode",
	/// The label of a date picker's button to a date input, "Switch to text input mode" in English.
	date_picker_switch_to_input_mode: "Switch to text input mode",
	/// The label of a time picker's button that picks the hours before noon, "AM" in English.
	am: "AM",
	/// The label of a time picker's button that picks the hours after noon, "PM" in English.
	pm: "PM",
	/// The label of a time picker's AM and PM buttons together, "Select AM or PM" in English.
	select_am_or_pm: "Select AM or PM",
	/// The label of a time picker's hour, which has the dial pick it, "Select hour" in English.
	select_hour: "Select hour",
	/// The label of a time picker's minute, which has the dial pick it, "Select minutes" in
	/// English.
	select_minutes: "Select minutes",
	/// What a time picker says of an hour of the 12-hour clock, "%1$d o'clock" in English, with the
	/// hour in place of `%1$d`, or of `%d` in a language that has that.
	hour_suffix: "%1$d o'clock",
	/// What a time picker says of an hour of the 24-hour clock, "%1$d hours" in English, with the
	/// hour in place of `%1$d`, or of `%d` in a language that has that.
	hour_24h_suffix: "%1$d hours",
	/// What a time picker says of a minute, "%1$d minutes" in English, with the minute in place of
	/// `%1$d`, or of `%d` in a language that has that.
	minute_suffix: "%1$d minutes",
	/// What a time input shows under its hour, "Hour" in English.
	hour: "Hour",
	/// What a time input shows under its minute, "Minute" in English.
	minute: "Minute",
	/// The label of a time input's field of the hour, "for hour" in English.
	hour_text_field: "for hour",
	/// The label of a time input's field of the minute, "for minutes" in English.
	minute_text_field: "for minutes",
	/// What a time input shows under an hour of the 12-hour clock that it cannot take, "Hour must
	/// be 1–12" in English.
	hour_error: "Hour must be 1–12",
	/// What a time input shows under an hour of the 24-hour clock that it cannot take, "Hour must
	/// be 0–23" in English.
	hour_error_24h: "Hour must be 0–23",
	/// What a time input shows under a minute that it cannot take, "Minute must be 0–59" in
	/// English.
	minute_error: "Minute must be 0–59",
}
