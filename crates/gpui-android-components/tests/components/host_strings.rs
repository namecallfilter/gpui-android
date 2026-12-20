//! A component that the app gives no name tells accessibility services the host's, which is in the
//! user's language.

use gpui::android::{Environment, HostStrings, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{div, px, size, svg};
use gpui_android_components::{
	AlertDialog, DrawerSheet, ModalBottomSheet, ModalWideNavigationRail, PermanentNavigationDrawer,
	PlainTooltip, SearchBar, SheetState, SnackbarHost, SnackbarHostState, SnackbarVisuals,
	TooltipBox, TooltipState,
};
use gpui_android_wire::Prop;

use crate::support::{self, Icons};

fn swedish() -> HostStrings {
	let mut strings = HostStrings::default();
	strings.bottom_sheet = "Bottensida".into();
	strings.drag_handle = "Handtag".into();
	strings.dialog = "Dialogruta".into();
	strings.alert = "Varning".into();
	strings.dismiss = "Stäng".into();
	strings.navigation_rail = "Navigeringsskena".into();
	strings.navigation_menu = "Navigeringsmeny".into();
	strings.tooltip = "Beskrivning".into();
	strings.show_tooltip = "Visa beskrivning".into();
	strings.range_start = "Intervallets början".into();
	strings.range_end = "Intervallets slut".into();
	strings.side_sheet = "Ark på sidan av skärmen".into();
	strings.menu_expanded = "Utökad".into();
	strings.menu_collapsed = "Komprimerad".into();
	strings.toggle_dropdown_menu = "Utöka/komprimera rullgardinsmeny".into();
	strings.search = "Sök".into();
	strings.suggestions_available = "Se förslag nedan".into();
	strings.date_picker_title = "Välj datum".into();
	strings.date_picker_headline = "Valt datum".into();
	strings.date_picker_switch_to_year_selection = "Aktivera för att ändra år".into();
	strings.date_picker_switch_to_day_selection = "Aktivera för att ändra månad och datum".into();
	strings.date_picker_switch_to_next_month = "Ändra till nästa månad".into();
	strings.date_picker_switch_to_previous_month = "Ändra till föregående månad".into();
	strings.date_picker_navigate_to_year_description = "Navigera till %1$s".into();
	strings.date_picker_headline_description = "Aktuellt val: %1$s".into();
	strings.date_picker_no_selection_description = "Inga".into();
	strings.date_picker_today_description = "I dag".into();
	strings.date_picker_year_picker_pane_title = "Årväljaren är synlig".into();
	strings.date_input_title = "Välj datum".into();
	strings.date_input_headline = "Angivet datum".into();
	strings.date_input_label = "Datum".into();
	strings.date_input_headline_description = "Angivet datum: %1$s".into();
	strings.date_input_no_input_description = "Inga".into();
	strings.date_input_invalid_not_allowed = "Datumet är inte tillåtet: %1$s".into();
	strings.date_input_invalid_for_pattern =
		"Datumet matchar inte det förväntade formatet: %1$s".into();
	strings.date_input_invalid_year_range =
		"Datumet faller utanför det förväntade årsintervallet %1$s–%2$s".into();
	strings.date_picker_switch_to_calendar_mode = "Byt till kalender som inmatningsläge".into();
	strings.date_picker_switch_to_input_mode = "Byt till text som inmatningsläge".into();
	strings
}

#[test]
fn what_the_app_does_not_name_has_the_hosts_name() {
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(800.));
		environment.host_strings = Box::new(swedish());
		environment
	});
	let (sheet, snackbars, query, tooltip) = app.update(|cx| {
		let snackbars = cx.new(|_| SnackbarHostState::default());
		let visuals = SnackbarVisuals::new("Meddelande").with_dismiss_action(true);
		snackbars
			.update(cx, |snackbars, cx| snackbars.show(visuals, cx))
			.detach();
		(
			cx.new(SheetState::new),
			snackbars,
			cx.new(TextInputState::new),
			cx.new(|_| TooltipState::new(false)),
		)
	});
	support::open(&mut app, move || {
		div()
			.child(ModalBottomSheet::new(&sheet, |_, _, _| {}))
			.child(AlertDialog::new(|_, _, _| {}, "OK"))
			.child(
				SnackbarHost::new("snackbars", snackbars.clone())
					.dismiss_icon(svg().path("add.svg")),
			)
			.child(ModalWideNavigationRail::new("rail", |_, _, _| {}).expanded(true))
			.child(PermanentNavigationDrawer::new(DrawerSheet::new()))
			.child(SearchBar::docked("search", &query, false, |_, _, _| {}))
			.child(TooltipBox::new(
				&tooltip,
				PlainTooltip::new().child("Lägg till"),
			))
			.into_any_element()
	});
	let batches = app.take_batches();
	let mut names: Vec<&str> = batches
		.iter()
		.flat_map(|bytes| support::props(bytes).into_values().flatten())
		.filter_map(|prop| match prop {
			Prop::PaneTitle(name) | Prop::AccessibilityLabel(name) | Prop::LongPressLabel(name) => {
				Some(name)
			}
			_ => None,
		})
		.collect();
	names.sort_unstable();
	assert_eq!(names, [
		"Bottensida",
		"Dialogruta",
		"Handtag",
		"Navigeringsmeny",
		"Navigeringsskena",
		"Stäng",
		"Sök",
		"Varning",
		"Visa beskrivning",
	]);
}
