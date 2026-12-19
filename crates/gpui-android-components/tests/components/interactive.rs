//! What the app gives a component through `InteractiveElement`, and the traits that build on it,
//! joins the node that the component is clicked and read by accessibility services through, or,
//! for a component that is neither, the box that takes its style.

use std::any;
use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{AccessibleElement, GestureElement, Role, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{App, div, px, svg};
use gpui_android_components::{
	AlertDialog, AssistChip, Badge, BadgedBox, BasicAlertDialog, Button, ButtonGroup, Card,
	Carousel, Checkbox, CircularProgressIndicator, CircularWavyProgressIndicator,
	ConnectedButtonGroup, DismissibleNavigationDrawer, Divider, DrawerSheet, DrawerState,
	DrawerValue, DropdownMenu, DropdownMenuItem, ExposedDropdownMenu, ExtendedFloatingActionButton,
	FilterChip, FlexibleBottomAppBar, FloatingActionButton, FloatingActionButtonMenu,
	FloatingToolbar, IconButton, InputChip, LinearProgressIndicator, LinearWavyProgressIndicator,
	ListDetailPaneScaffold, ListItem, LoadingIndicator, ModalBottomSheet, ModalNavigationDrawer,
	ModalSideSheet, ModalWideNavigationRail, NavigationDrawerItem, PagerState,
	PermanentNavigationDrawer, PlainTooltip, RadioButton, RangeSlider, RichTooltip, Scaffold,
	SearchBar, SheetState, ShortNavigationBar, Slider, SnackbarHost, SnackbarHostState,
	SplitButton, StandardSideSheet, SuggestionChip, SwipeToDismissBox, SwipeToDismissBoxState,
	SwipeToDismissBoxValue, Switch, Tab, TabPager, TabRow, TextField, TimeInput, TimePicker,
	TimePickerState, ToggleButton, ToggleFloatingActionButton, TooltipBox, TooltipState, TopAppBar,
	WideNavigationRail,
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

/// Like [`joins`], for a component whose own node is the box that takes its style.
fn joins_its_box<E: Styled + InteractiveElement + IntoElement + 'static>(
	make: impl FnOnce(&mut App) -> Box<dyn Fn() -> E>,
) {
	joins(
		|cx| {
			let build = make(cx);
			Box::new(move || build().mt(px(7.)))
		},
		|props| props.contains(&Prop::MarginTop(Length::Dp(7.))),
	);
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
		|_| Box::new(|| ExtendedFloatingActionButton::new("edit", "Edit").icon(svg())),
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
	joins_its_box(|_| Box::new(|| RangeSlider::new("price", 0.2..=0.8)));
	joins(
		|_| Box::new(|| ToggleButton::filled("bold", "Bold", false)),
		role(Role::Checkbox),
	);
	joins(
		|_| Box::new(|| NavigationDrawerItem::new("inbox", "Inbox", true).on_click(|_, _, _| {})),
		role(Role::Tab),
	);
	joins(
		|_| Box::new(|| ToggleFloatingActionButton::new("fab", "Menu", false, svg(), svg())),
		|props| props.contains(&Prop::AccessibilityLabel("Menu")),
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
fn what_the_app_gives_any_other_component_joins_the_box_that_takes_its_style() {
	joins_its_box(|_| Box::new(Badge::new));
	joins_its_box(|_| Box::new(|| BadgedBox::new(Badge::new(), svg())));
	joins_its_box(|cx| {
		let state = cx.new(SheetState::new);
		Box::new(move || ModalBottomSheet::new(&state, |_, _, _| {}))
	});
	joins_its_box(|_| Box::new(|| ButtonGroup::new("group").button(Button::filled("a", "A"))));
	joins_its_box(|_| {
		Box::new(|| ConnectedButtonGroup::new().button(ToggleButton::filled("a", "A", true)))
	});
	joins_its_box(|_| Box::new(|| Carousel::multi_browse("carousel", px(186.)).child(div())));
	joins_its_box(|_| Box::new(|| CircularProgressIndicator::determinate("p", "Upload", 0.5)));
	joins_its_box(|_| Box::new(|| CircularWavyProgressIndicator::indeterminate("p", "Upload")));
	joins_its_box(|_| Box::new(|| LinearProgressIndicator::determinate("p", "Upload", 0.5)));
	joins_its_box(|_| Box::new(|| LinearWavyProgressIndicator::indeterminate("p", "Upload")));
	joins_its_box(|_| Box::new(|| LoadingIndicator::indeterminate("p", "Loading")));
	joins_its_box(|_| Box::new(|| AlertDialog::new(|_, _, _| {}, div().child("OK"))));
	joins_its_box(|_| Box::new(|| BasicAlertDialog::new("Pane", |_, _, _| {})));
	joins_its_box(|_| Box::new(Divider::horizontal));
	joins_its_box(|_| {
		Box::new(|| FloatingActionButtonMenu::new("menu", false, div().size(px(56.))))
	});
	joins_its_box(|_| Box::new(|| ListDetailPaneScaffold::new(div())));
	joins_its_box(|cx| {
		let state = cx.new(TextInputState::new);
		Box::new(move || {
			let field = TextField::filled("flavor", &state).label("Flavor");
			ExposedDropdownMenu::new("flavors", field, false, |_, _, _| {})
		})
	});
	joins_its_box(|_| Box::new(|| DropdownMenu::new("menu", |_, _, _| {})));
	joins_its_box(|_| Box::new(|| DropdownMenuItem::new("item", "Item")));
	joins_its_box(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || ModalNavigationDrawer::new(&state, DrawerSheet::new()))
	});
	joins_its_box(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || DismissibleNavigationDrawer::new(&state, DrawerSheet::new()))
	});
	joins_its_box(|_| Box::new(|| PermanentNavigationDrawer::new(DrawerSheet::new())));
	joins_its_box(|_| Box::new(Scaffold::new));
	joins_its_box(|_| Box::new(ShortNavigationBar::new));
	joins_its_box(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || ModalSideSheet::new(&state))
	});
	joins_its_box(|cx| {
		let state = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		Box::new(move || StandardSideSheet::new(&state))
	});
	joins_its_box(|cx| {
		let state = cx.new(|_| SnackbarHostState::default());
		Box::new(move || SnackbarHost::new("snackbars", state.clone()).dismiss_icon(svg()))
	});
	joins_its_box(|_| {
		Box::new(|| SplitButton::new(Button::filled("save", "Save"), "More", svg(), false))
	});
	joins_its_box(|cx| {
		let state = cx.new(|cx| SwipeToDismissBoxState::new(SwipeToDismissBoxValue::Settled, cx));
		Box::new(move || SwipeToDismissBox::new("row", &state).child(div()))
	});
	joins_its_box(|cx| {
		let state = cx.new(|cx| PagerState::new(0, cx));
		Box::new(move || TabPager::primary("pager", &state).tab(Tab::new("one", "One")))
	});
	joins_its_box(|_| Box::new(|| TabRow::primary("row", 0).tab(Tab::new("one", "One"))));
	joins_its_box(|cx| {
		let state = cx.new(|_| TimePickerState::new(14, 30, false));
		Box::new(move || TimeInput::new("input", &state))
	});
	joins_its_box(|cx| {
		let state = cx.new(|_| TimePickerState::new(14, 30, false));
		Box::new(move || TimePicker::new("picker", &state))
	});
	joins_its_box(|_| Box::new(FlexibleBottomAppBar::new));
	joins_its_box(|_| Box::new(|| FloatingToolbar::horizontal("toolbar")));
	joins_its_box(|cx| {
		let state = cx.new(|_| TooltipState::new(false));
		Box::new(move || TooltipBox::new(&state, PlainTooltip::new().child("Tip")).child("Add"))
	});
	joins_its_box(|_| Box::new(|| PlainTooltip::new().child("Tip")));
	joins_its_box(|_| Box::new(|| RichTooltip::new().child("Tip")));
	joins_its_box(|_| Box::new(|| TopAppBar::small("Inbox")));
	joins_its_box(|_| Box::new(|| WideNavigationRail::new("rail")));
	joins_its_box(|_| Box::new(|| ModalWideNavigationRail::new("rail", |_, _, _| {})));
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
