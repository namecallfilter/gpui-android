//! An exposed dropdown menu shows its items under its field while the app has it expanded, as
//! wide as the field. A tap on a field that is not editable, or on the trailing icon of one that
//! is, asks the app to expand or collapse the menu, and a touch outside the menu or back asks the
//! app to collapse it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::{NodeId, Role, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{App, Entity, bounds, point, px, size, svg};
use gpui_android_components::{DropdownMenuItem, ExposedDropdownMenu, TextField};
use gpui_android_wire::{AnchorSide, Batch, Length, PointerPhase, Prop, Rgba};

use crate::support::{self, Icons};

const SURFACE_CONTAINER: Prop<'static> = Prop::Background(Rgba(0xf3ed_f7ff));

struct Shown {
	app: TestApp,
	asked: Rc<RefCell<Vec<bool>>>,
	bytes: Vec<u8>,
}

impl Shown {
	fn open(
		expanded: bool, menu: impl Fn(ExposedDropdownMenu) -> ExposedDropdownMenu + 'static,
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
		let expanded = Rc::new(Cell::new(expanded));
		let asked = Rc::new(RefCell::new(Vec::new()));
		support::open(&mut app, {
			let asked = Rc::clone(&asked);
			move || {
				let (expanded, asked) = (Rc::clone(&expanded), Rc::clone(&asked));
				let field = TextField::filled("flavor", &state).label("Flavor");
				let shown = expanded.get();
				menu(
					ExposedDropdownMenu::new("flavors", field, shown, move |wanted, _, cx| {
						asked.borrow_mut().push(*wanted);
						expanded.set(*wanted);
						cx.refresh_windows();
					})
					.trailing_icon(svg().path("add.svg")),
				)
				.into_any_element()
			}
		});
		let bytes = support::batch(&mut app);
		Self { app, asked, bytes }
	}

	fn node(&self, prop: &Prop<'_>) -> NodeId {
		*support::props(&self.bytes)
			.iter()
			.find(|(_, props)| props.contains(prop))
			.unwrap_or_else(|| panic!("nothing has {prop:?}"))
			.0
	}

	fn toggle(&self) -> Vec<Prop<'_>> {
		support::props(&self.bytes)
			.remove(&self.node(&Prop::AccessibilityLabel("Toggle dropdown menu")))
			.expect("the toggle has props")
	}

	fn sent(&self, prop: &Prop<'_>) -> bool {
		support::props(&self.bytes)
			.values()
			.any(|props| props.contains(prop))
	}

	fn asked(&self) -> Vec<bool> {
		self.asked.borrow().clone()
	}
}

fn flavors() -> [DropdownMenuItem; 2] {
	["Vanilla", "Chocolate"]
		.map(|flavor| DropdownMenuItem::new(flavor, flavor).on_click(|_, _, _| {}))
}

fn with_flavors(menu: ExposedDropdownMenu) -> ExposedDropdownMenu {
	menu.items(flavors())
}

fn editable(menu: ExposedDropdownMenu) -> ExposedDropdownMenu {
	menu.editable(true).items(flavors())
}

#[test]
fn a_tap_on_a_field_that_is_not_editable_asks_to_expand_its_menu_and_it_is_read_only() {
	let mut shown = Shown::open(false, with_flavors);
	assert!(shown.sent(&Prop::ReadOnly(true)), "the field is read-only");
	let toggle = shown.toggle();
	for prop in [
		Prop::AccessibilityRole(Some(Role::Button)),
		Prop::StateDescription("Collapsed"),
		Prop::Clickable(true),
	] {
		assert!(toggle.contains(&prop), "{prop:?} is not in {toggle:?}");
	}
	assert!(
		!shown.sent(&Prop::AnchorSide(Some(AnchorSide::Bottom))),
		"a collapsed menu is not shown"
	);

	let node = shown.node(&Prop::AccessibilityLabel("Toggle dropdown menu"));
	shown.app.click(node);
	assert_eq!(shown.asked(), [true]);
	let expanded = support::batch(&mut shown.app);
	assert!(
		support::props(&expanded)
			.values()
			.any(|props| props.contains(&Prop::StateDescription("Expanded"))),
		"the toggle is told expanded"
	);
}

#[test]
fn an_expanded_menu_shows_its_items_under_the_field_as_wide_as_it() {
	let mut shown = Shown::open(true, with_flavors);
	let overlay = support::props(&shown.bytes)
		.remove(&shown.node(&Prop::AnchorSide(Some(AnchorSide::Bottom))))
		.expect("the menu is shown");
	assert!(overlay.contains(&Prop::OverlayModal(true)), "{overlay:?}");
	assert!(
		!shown.sent(&Prop::MaxWidth(Length::Dp(280.))),
		"the items are not kept 280 dp wide"
	);

	let anchor = shown.node(&Prop::ReportsLayout(true));
	let surface = shown.node(&SURFACE_CONTAINER);
	shown.app.laid_out(
		anchor,
		bounds(point(px(0.), px(0.)), size(px(360.), px(56.))),
	);
	let laid_out = support::batch(&mut shown.app);
	let surface = support::props(&laid_out)
		.remove(&surface)
		.expect("the menu's surface follows the field");
	assert!(
		surface.contains(&Prop::Width(Length::Dp(360.))),
		"{surface:?}"
	);

	let empty = Shown::open(true, |menu| menu);
	assert!(
		!empty.sent(&Prop::AnchorSide(Some(AnchorSide::Bottom))),
		"a menu with no items is not shown"
	);
}

#[test]
fn a_touch_outside_the_menu_of_a_field_that_is_not_editable_or_back_asks_to_collapse_it() {
	let mut outside = Shown::open(true, with_flavors);
	let overlay = outside.node(&Prop::OverlayModal(true));
	outside.app.click_outside(overlay);
	assert_eq!(outside.asked(), [false]);

	let mut back = Shown::open(true, with_flavors);
	let overlay = back.node(&Prop::OverlayModal(true));
	back.app.back(overlay, false);
	assert_eq!(back.asked(), [false]);
}

#[test]
fn the_menu_of_an_editable_field_is_not_modal_and_a_touch_outside_it_or_back_asks_to_collapse_it() {
	let mut outside = Shown::open(true, editable);
	assert!(
		!outside.sent(&Prop::ReadOnly(true)),
		"the field is typed in"
	);
	assert!(
		!outside.sent(&Prop::OverlayModal(true)),
		"the menu is not modal"
	);
	let overlay = outside.node(&Prop::AnchorSide(Some(AnchorSide::Bottom)));
	outside.app.click_outside(overlay);
	assert_eq!(outside.asked(), [false]);

	let mut back = Shown::open(true, editable);
	let anchor = back.node(&Prop::ReportsLayout(true));
	back.app.back(anchor, false);
	assert_eq!(back.asked(), [false]);
}

#[test]
fn a_tap_on_the_trailing_icon_of_an_editable_field_expands_or_collapses_its_menu_once() {
	let mut collapsed = Shown::open(false, editable);
	let toggle = collapsed.toggle();
	assert!(
		toggle.contains(&Prop::AccessibilityRole(Some(Role::Button))),
		"{toggle:?}"
	);
	let node = collapsed.node(&Prop::AccessibilityLabel("Toggle dropdown menu"));
	collapsed.app.click(node);
	assert_eq!(collapsed.asked(), [true]);

	// The finger that goes down on the icon goes down outside the menu too.
	let mut expanded = Shown::open(true, editable);
	let node = expanded.node(&Prop::AccessibilityLabel("Toggle dropdown menu"));
	let overlay = expanded.node(&Prop::AnchorSide(Some(AnchorSide::Bottom)));
	expanded
		.app
		.pointer(Some(node), PointerPhase::Down, 24., 24.);
	expanded.app.click_outside(overlay);
	expanded.app.pointer(Some(node), PointerPhase::Up, 24., 24.);
	expanded.app.click(node);
	assert_eq!(expanded.asked(), [false]);
}

#[test]
fn a_touch_on_the_trailing_icon_while_no_menu_is_shown_keeps_none_shown_later_from_closing() {
	let items = Rc::new(Cell::new(false));
	let mut shown = Shown::open(true, {
		let items = Rc::clone(&items);
		move |menu| {
			let items = items.get().then(flavors).into_iter().flatten();
			menu.editable(true).items(items)
		}
	});
	let node = shown.node(&Prop::AccessibilityLabel("Toggle dropdown menu"));
	// The touch is taken from the icon, as by a scroll, so it makes no click.
	shown.app.pointer(Some(node), PointerPhase::Down, 24., 24.);
	items.set(true);
	shown.app.update(App::refresh_windows);
	shown.bytes = support::batch(&mut shown.app);
	let overlay = shown.node(&Prop::AnchorSide(Some(AnchorSide::Bottom)));
	shown.app.click_outside(overlay);
	assert_eq!(shown.asked(), [false]);
}

#[test]
fn the_trailing_icon_is_upside_down_while_the_menu_is_expanded() {
	assert!(!Shown::open(false, with_flavors).sent(&Prop::Rotation(180.)));
	assert!(Shown::open(true, with_flavors).sent(&Prop::Rotation(180.)));
}

#[test]
fn a_disabled_exposed_dropdown_menu_takes_no_taps_and_is_told_disabled() {
	let shown = Shown::open(false, |menu| menu.disabled(true).items(flavors()));
	let toggle = shown.toggle();
	assert!(toggle.contains(&Prop::Disabled(true)), "{toggle:?}");
	assert!(!toggle.contains(&Prop::Clickable(true)), "{toggle:?}");
	assert!(
		shown.sent(&Prop::InputDisabled(true)),
		"the field is disabled"
	);
}

#[test]
fn an_expanded_menu_shows_its_children_after_its_items_and_with_children_alone() {
	let shown = Shown::open(true, |menu| with_flavors(menu).child("Custom"));
	let custom = shown.node(&Prop::Text("Custom"));
	let batch = Batch::parse(&shown.bytes).expect("the engine writes well-formed batches");
	let column = support::children(batch.ops())
		.into_values()
		.find(|children| children.contains(&custom))
		.expect("the child is in the menu's column");
	assert_eq!(column.len(), 3, "both items and the child");
	assert_eq!(column.last(), Some(&custom));

	let alone = Shown::open(true, |menu| menu.child("Custom"));
	assert!(alone.sent(&Prop::AnchorSide(Some(AnchorSide::Bottom))));
	assert!(alone.sent(&Prop::Text("Custom")));
}
