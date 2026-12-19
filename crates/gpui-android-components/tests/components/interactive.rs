//! What the app gives a control through `InteractiveElement`, and the traits that build on it,
//! joins the node that the control is clicked and read by accessibility services through.

use std::any;
use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{AccessibleElement, GestureElement, Role, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{App, px, svg};
use gpui_android_components::{
	AssistChip, Button, Card, Checkbox, ExtendedFloatingActionButton, FilterChip,
	FloatingActionButton, IconButton, InputChip, ListItem, RadioButton, RangeSlider, SearchBar,
	Slider, SuggestionChip, Switch, TextField,
};
use gpui_android_wire::{Length, Prop};

use crate::support;

/// Shows the control that `make` makes the builder of, which the app gives a test tag, a long
/// press label and a long press listener, and checks that they join one node, which `own` says
/// is the control's own, and that a long press on it reaches the app's listener.
fn joins<E: InteractiveElement + IntoElement + 'static>(
	make: impl FnOnce(&mut App) -> Box<dyn Fn() -> E>, own: impl FnOnce(&[Prop<'_>]) -> bool,
) {
	let name = any::type_name::<E>();
	let long_presses = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let build = app.update(make);
	let pressed = Rc::clone(&long_presses);
	support::open(&mut app, move || {
		let pressed = Rc::clone(&pressed);
		build()
			.test_tag("app")
			.accessibility(|a| a.long_press_label("Hold"))
			.on_long_press(move |_, _, _| pressed.set(pressed.get() + 1))
			.into_any_element()
	});
	let batches = app.take_batches();
	let node = support::tagged(&batches, "app");
	let props = &support::live_props(&batches)[&node];
	assert!(
		props.contains(&Prop::LongPressLabel("Hold")) && own(props),
		"{name} joins what the app gives it to its own node: {props:?}"
	);
	app.long_press(node, 0., 0.);
	assert_eq!(long_presses.get(), 1, "{name} runs the app's long press");
}

fn role(role: Role) -> impl FnOnce(&[Prop<'_>]) -> bool {
	move |props| props.contains(&Prop::AccessibilityRole(Some(role)))
}

fn ripples(props: &[Prop<'_>]) -> bool {
	props
		.iter()
		.any(|prop| matches!(prop, Prop::Ripple(Some(_))))
}

#[test]
fn what_the_app_gives_a_control_joins_the_node_that_services_read() {
	joins(
		|_| Box::new(|| Button::filled("save", "Save").on_click(|_, _, _| {})),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| IconButton::filled("add", "Add", svg()).on_click(|_, _, _| {})),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| FloatingActionButton::new("add", "Add", svg()).on_click(|_, _, _| {})),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| ExtendedFloatingActionButton::new("edit", "Edit", svg())),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| AssistChip::new("plan", "Plan").on_click(|_, _, _| {})),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| SuggestionChip::new("plan", "Plan").on_click(|_, _, _| {})),
		role(Role::Button),
	);
	joins(
		|_| Box::new(|| FilterChip::new("c", "C", true).on_click(|_, _, _| {})),
		role(Role::Checkbox),
	);
	joins(
		|_| Box::new(|| InputChip::new("c", "C", true).on_click(|_, _, _| {})),
		role(Role::Checkbox),
	);
	joins(
		|_| Box::new(|| Checkbox::new("agree", "Agree", true).on_change(|_, _, _| {})),
		role(Role::Checkbox),
	);
	joins(
		|_| Box::new(|| Switch::new("wifi", "Wi-Fi", true).on_change(|_, _, _| {})),
		role(Role::Switch),
	);
	joins(
		|_| Box::new(|| RadioButton::new("small", "Small", true).on_click(|_, _, _| {})),
		role(Role::RadioButton),
	);
	joins(
		|_| Box::new(|| Slider::new("volume", "Volume", 0.5).on_change(|_, _, _| {})),
		role(Role::Slider),
	);
	joins(
		|_| Box::new(|| RangeSlider::new("price", 0.2..=0.8).mt(px(7.))),
		|props| props.contains(&Prop::MarginTop(Length::Dp(7.))),
	);
	joins(
		|_| Box::new(|| Card::filled("card").on_click(|_, _, _| {})),
		ripples,
	);
	joins(
		|_| Box::new(|| ListItem::new("inbox", "Inbox").on_click(|_, _, _| {})),
		ripples,
	);
	joins(
		|cx| {
			let state = cx.new(TextInputState::new);
			Box::new(move || TextField::filled("name", &state).label("Name"))
		},
		|props| props.contains(&Prop::AccessibilityLabel("Name")),
	);
	joins(
		|cx| {
			let state = cx.new(TextInputState::new);
			Box::new(move || SearchBar::inline("search", &state))
		},
		|props| props.contains(&Prop::AccessibilityLabel("Search")),
	);
}

#[test]
fn a_click_runs_the_control_s_own_listener_and_the_app_s() {
	let clicks = Rc::new(Cell::new((0, 0)));
	let mut app = TestApp::new();
	let counted = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let (own, apps) = (Rc::clone(&counted), Rc::clone(&counted));
		let button = Button::filled("save", "Save")
			.on_click(move |_, _, _| own.set((own.get().0 + 1, own.get().1)));
		StatefulInteractiveElement::on_click(button, move |_, _, _| {
			apps.set((apps.get().0, apps.get().1 + 1));
		})
		.into_any_element()
	});
	let (node, _) = support::with_role(&support::batch(&mut app), Role::Button);
	app.click(node);
	assert_eq!(clicks.get(), (1, 1));
}

#[test]
fn what_the_app_tells_services_replaces_only_what_the_control_tells_of_the_same() {
	let bytes = support::shown(|| {
		IconButton::filled("add", "Add", svg())
			.on_click(|_, _, _| {})
			.accessibility(|a| a.label("Add item").click_label("Add"))
	});
	let (_, props) = support::with_role(&bytes, Role::Button);
	for prop in [
		Prop::AccessibilityLabel("Add item"),
		Prop::ClickLabel("Add"),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
}
