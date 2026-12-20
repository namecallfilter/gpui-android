//! A docked search bar asks the app to expand it when its field gains focus, hangs its results
//! under the field in an overlay while the app has it expanded, asks to collapse it on back and on
//! a touch outside it, and takes focus from its field once the app collapses it. A full-screen one
//! fills what it is in while it is expanded. An inline one is only its field, and an icon in any
//! takes the color of its slot unless it has its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::{AccessibleElement, Environment, NodeId, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{Entity, bounds, div, point, px, rgb, size, svg};
use gpui_android_components::SearchBar;
use gpui_android_wire::{AnchorSide, Length, PointerPhase, Prop, Rgba};

use crate::support::{self, Icons};

#[derive(Clone, Copy)]
enum Kind {
	Docked,
	FullScreen,
}

struct Shown {
	app: TestApp,
	asked: Rc<RefCell<Vec<bool>>>,
	bytes: Vec<u8>,
}

impl Shown {
	fn open(expanded: bool) -> Self {
		Self::with(Kind::Docked, expanded)
	}

	fn with(kind: Kind, expanded: bool) -> Self {
		let mut app = TestApp::new();
		app.window_active(true);
		let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
		let expanded = Rc::new(Cell::new(expanded));
		let asked = Rc::new(RefCell::new(Vec::new()));
		support::open(&mut app, {
			let asked = Rc::clone(&asked);
			move || {
				let shown = expanded.get();
				let (expanded, asked) = (Rc::clone(&expanded), Rc::clone(&asked));
				let change = move |wanted: &bool, _: &mut _, cx: &mut gpui::App| {
					asked.borrow_mut().push(*wanted);
					expanded.set(*wanted);
					cx.refresh_windows();
				};
				let bar = match kind {
					Kind::Docked => SearchBar::docked("search", &state, shown, change),
					Kind::FullScreen => SearchBar::full_screen("search", &state, shown, change),
				};
				bar.placeholder("Search fruit")
					.child(div().child("Apple"))
					.child(div().child("Banana"))
					.into_any_element()
			}
		});
		let bytes = support::batch(&mut app);
		Self { app, asked, bytes }
	}

	fn node(&self, has: impl Fn(&Prop<'_>) -> bool) -> NodeId {
		*support::props(&self.bytes)
			.iter()
			.find(|(_, props)| props.iter().any(&has))
			.expect("a node has the prop")
			.0
	}

	fn field(&self) -> NodeId {
		self.node(|prop| *prop == Prop::Hint("Search fruit"))
	}

	fn asked(&self) -> Vec<bool> {
		self.asked.borrow().clone()
	}
}

fn sends(bytes: &[u8], prop: &Prop<'_>) -> bool {
	support::props(bytes)
		.values()
		.any(|props| props.contains(prop))
}

#[test]
fn focus_on_the_field_asks_to_expand_the_search_bar_which_then_shows_its_results() {
	let mut shown = Shown::open(false);
	assert!(sends(&shown.bytes, &Prop::AccessibilityLabel("Search")));
	assert!(!sends(&shown.bytes, &Prop::Text("Apple")), "no results");
	assert!(
		!sends(&shown.bytes, &Prop::StateDescription("Suggestions below")),
		"no suggestions are announced"
	);

	let field = shown.field();
	shown.app.focus_changed(Some(field));
	assert_eq!(shown.asked(), [true]);
	let expanded = support::batch(&mut shown.app);
	assert!(sends(&expanded, &Prop::Text("Apple")), "the results show");
	assert!(sends(
		&expanded,
		&Prop::StateDescription("Suggestions below")
	));
}

#[test]
fn back_asks_to_collapse_the_search_bar_which_then_takes_focus_from_the_field() {
	let mut shown = Shown::open(true);
	assert!(sends(&shown.bytes, &Prop::Text("Apple")));
	let field = shown.field();
	shown.app.focus_changed(Some(field));
	assert!(shown.asked().is_empty(), "it is already expanded");
	shown.app.take_batches();

	let root = shown.node(|prop| matches!(prop, Prop::BackHandler(Some(_))));
	shown.app.back(root, false);
	assert_eq!(shown.asked(), [false]);
	let ops = support::ops(&mut shown.app);
	assert!(
		ops.iter().any(|op| op.starts_with("Blur")),
		"the field loses focus: {ops:?}"
	);
}

#[test]
fn a_docked_search_bar_s_results_hang_below_it_as_wide_as_it_and_above_the_keyboard() {
	let mut shown = Shown::open(true);
	let overlay = shown.node(|prop| *prop == Prop::AnchorSide(Some(AnchorSide::Bottom)));
	let hanging = &support::props(&shown.bytes)[&overlay];
	assert!(
		!hanging.contains(&Prop::OverlayModal(true)),
		"the field keeps focus: {hanging:?}"
	);

	let root = shown.node(|prop| *prop == Prop::ReportsLayoutInWindow(true));
	let mut environment = Environment::default();
	environment.viewport_size = size(px(400.), px(800.));
	environment.window_insets.ime.bottom = px(300.);
	shown.app.environment_changed(environment);
	let bar = bounds(point(px(20.), px(100.)), size(px(360.), px(56.)));
	shown.app.laid_out(root, bar);
	shown.app.laid_out_in_window(root, bar);
	let batches = shown.app.take_batches();
	let last = batches.last().expect("the results follow the bar");
	assert!(
		batches
			.iter()
			.any(|bytes| sends(bytes, &Prop::Width(Length::Dp(360.))))
	);
	// 800 dp less the 156 down to the bar's bottom, the keyboard's 300 and the divider's 1.
	assert!(sends(last, &Prop::MaxHeight(Length::Dp(343.))));
	assert!(
		batches
			.iter()
			.any(|bytes| sends(bytes, &Prop::MinHeight(Length::Dp(240.))))
	);
}

#[test]
fn a_touch_outside_a_docked_search_bar_and_its_results_asks_to_collapse_it_but_one_on_it_does_not()
{
	let mut shown = Shown::open(true);
	let overlay = shown.node(|prop| *prop == Prop::AnchorSide(Some(AnchorSide::Bottom)));
	let bar = shown.node(|prop| *prop == Prop::MinHeight(Length::Dp(56.)));
	shown.app.pointer(Some(bar), PointerPhase::Down, 24., 24.);
	shown.app.click_outside(overlay);
	assert!(shown.asked().is_empty(), "the touch is the field's");

	shown.app.click_outside(overlay);
	assert_eq!(shown.asked(), [false]);
}

#[test]
fn an_expanded_full_screen_search_bar_fills_what_it_is_in_with_its_results_under_its_field() {
	let collapsed = Shown::with(Kind::FullScreen, false);
	for prop in [
		Prop::MinHeight(Length::Dp(56.)),
		Prop::TopLeftRadius(28.),
		Prop::Width(Length::Dp(360.)),
	] {
		assert!(sends(&collapsed.bytes, &prop), "{prop:?}");
	}

	let expanded = Shown::with(Kind::FullScreen, true);
	assert!(sends(&expanded.bytes, &Prop::Text("Apple")));
	assert!(
		!support::props(&expanded.bytes)
			.values()
			.flatten()
			.any(|prop| matches!(prop, Prop::AnchorSide(_) | Prop::TopLeftRadius(_))),
		"the results are under a square field, in no overlay"
	);
	let root = expanded.node(|prop| matches!(prop, Prop::BackHandler(Some(_))));
	let root = &support::props(&expanded.bytes)[&root];
	for prop in [
		Prop::Width(Length::Fraction(1.)),
		Prop::Height(Length::Fraction(1.)),
	] {
		assert!(root.contains(&prop), "{prop:?} is not in {root:?}");
	}
}

#[test]
fn a_collapsed_search_bar_does_not_handle_back() {
	let shown = Shown::open(false);
	assert!(
		!support::props(&shown.bytes)
			.values()
			.flatten()
			.any(|prop| matches!(prop, Prop::BackHandler(Some(_)))),
		"back goes to what is under it"
	);
}

#[test]
fn an_inline_search_bar_never_expands_or_shows_its_children() {
	let mut app = TestApp::new();
	app.window_active(true);
	let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
	support::open(&mut app, move || {
		SearchBar::inline("search", &state)
			.placeholder("Filter")
			.child(div().child("Apple"))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let field = *support::props(&bytes)
		.iter()
		.find(|(_, props)| props.contains(&Prop::Hint("Filter")))
		.expect("the field is shown")
		.0;
	assert!(sends(&bytes, &Prop::AccessibilityLabel("Search")));

	assert!(!sends(&bytes, &Prop::Text("Apple")), "no results");
	assert!(!sends(&bytes, &Prop::StateDescription("Suggestions below")));
	assert!(
		!support::props(&bytes)
			.values()
			.flatten()
			.any(|prop| matches!(prop, Prop::BackHandler(Some(_)))),
		"back goes to what is under it"
	);

	app.focus_changed(Some(field));
	assert!(
		app.take_batches().is_empty(),
		"focus on the field changes nothing"
	);
}

#[test]
fn an_svg_icon_takes_the_color_of_its_slot_unless_it_has_its_own() {
	let mut app = TestApp::with_assets(Icons);
	let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
	support::open(&mut app, move || {
		SearchBar::inline("search", &state)
			.leading_icon(svg().path("add.svg").size_6())
			.trailing_icon(svg().path("add.svg").size_6().text_color(rgb(0xff_0000)))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let icons: Vec<Prop<'_>> = support::props(&bytes)
		.into_values()
		.filter(|props| {
			props
				.iter()
				.any(|prop| matches!(prop, Prop::SvgDocument(_)))
		})
		.filter_map(|props| {
			props
				.into_iter()
				.find(|prop| matches!(prop, Prop::TextColor(_)))
		})
		.collect();
	// The leading icon in `onSurface`, and the trailing one in its own red rather than its slot's
	// `onSurfaceVariant`.
	assert_eq!(icons.len(), 2, "{icons:#?}");
	for color in [Rgba(0x1d1b_20ff), Rgba(0xff00_00ff)] {
		assert!(
			icons.contains(&Prop::TextColor(color)),
			"{color:?} in {icons:#?}"
		);
	}
}

#[test]
fn a_disabled_field_takes_no_input_in_on_surface_at_38_percent_and_the_app_configures_it() {
	let mut app = TestApp::new();
	let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
	support::open(&mut app, move || {
		SearchBar::inline("search", &state)
			.placeholder("Filter")
			.disabled(true)
			.configure_input(|input| input.test_tag("filter"))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let field = support::props(&bytes)
		.into_values()
		.find(|props| props.contains(&Prop::Hint("Filter")))
		.expect("the field is shown");
	let dimmed = Rgba(0x1d1b_2061);
	for prop in [
		Prop::InputDisabled(true),
		Prop::TextColor(dimmed),
		Prop::HintColor(Some(dimmed)),
		Prop::TestTag("filter"),
		Prop::AccessibilityLabel("Search"),
	] {
		assert!(field.contains(&prop), "{prop:?} is not in {field:?}");
	}
}
