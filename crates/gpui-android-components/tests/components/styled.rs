//! The style that the app gives a sheet, a dialog, a menu, a tooltip, a snackbar host, a modal
//! rail, a drawer or a toggleable FAB reaches the host.

use std::any;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{App, div, px, svg};
use gpui_android_components::{
	AlertDialog, BasicAlertDialog, DismissibleNavigationDrawer, DrawerSheet, DrawerState,
	DrawerValue, DropdownMenu, DropdownMenuItem, ModalBottomSheet, ModalNavigationDrawer,
	ModalSideSheet, ModalWideNavigationRail, PermanentNavigationDrawer, PlainTooltip, RichTooltip,
	SheetState, SnackbarHost, SnackbarHostState, StandardSideSheet, ToggleFloatingActionButton,
};
use gpui_android_wire::{Length, Prop};

use crate::support;

/// Shows the component that `make` makes the builder of with a 7 dp top margin, and checks that
/// the host is sent it.
fn sends_style<E: Styled + IntoElement + 'static>(
	make: impl FnOnce(&mut App) -> Box<dyn Fn() -> E>,
) {
	let mut app = TestApp::new();
	let build = app.update(make);
	support::open(&mut app, move || build().mt(px(7.)).into_any_element());
	let bytes = support::batch(&mut app);
	assert!(
		support::props(&bytes)
			.values()
			.flatten()
			.any(|prop| *prop == Prop::MarginTop(Length::Dp(7.))),
		"{} sends its style",
		any::type_name::<E>()
	);
}

#[test]
fn each_component_sends_the_style_that_the_app_gives_it() {
	sends_style(|cx| {
		let state = cx.new(SheetState::new);
		Box::new(move || ModalBottomSheet::new(&state, |_, _, _| {}))
	});
	sends_style(|_| Box::new(|| AlertDialog::new(|_, _, _| {}, div().child("OK"))));
	sends_style(|_| Box::new(|| BasicAlertDialog::new("Pane", |_, _, _| {})));
	sends_style(|_| Box::new(|| DropdownMenu::new("menu", |_, _, _| {})));
	sends_style(|_| Box::new(|| DropdownMenuItem::new("item", "Item")));
	sends_style(|_| Box::new(|| PlainTooltip::new().child("Tip")));
	sends_style(|_| Box::new(|| RichTooltip::new().child("Tip")));
	sends_style(|cx| {
		let state = cx.new(|_| SnackbarHostState::default());
		Box::new(move || SnackbarHost::new("snackbars", state.clone()).dismiss_icon(svg()))
	});
	sends_style(|_| Box::new(|| ModalWideNavigationRail::new("rail", |_, _, _| {})));
	sends_style(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || ModalNavigationDrawer::new(&state, DrawerSheet::new()))
	});
	sends_style(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || DismissibleNavigationDrawer::new(&state, DrawerSheet::new()))
	});
	sends_style(|_| Box::new(|| PermanentNavigationDrawer::new(DrawerSheet::new())));
	sends_style(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || ModalSideSheet::new(&state))
	});
	sends_style(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || StandardSideSheet::new(&state))
	});
	sends_style(|_| {
		Box::new(|| ToggleFloatingActionButton::new("fab", "Menu", false, svg(), svg()))
	});
}
