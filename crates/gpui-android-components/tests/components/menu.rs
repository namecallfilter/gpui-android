//! A dropdown menu is shown in a modal overlay anchored below the element it is declared in, drawn
//! with Compose's tokens and the theme's colors, and a touch outside it or back asks the app to
//! dismiss it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::android::{AnchorAlign, Environment, Role, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, App, Edges, div, px, size, svg};
use gpui_android_components::{DismissRequest, DropdownMenu, DropdownMenuItem};
use gpui_android_wire::{AnchorSide, DefiniteLength, Length, Prop, Rgba};

use crate::support::{self, Icons, frames_in};

fn window() -> Environment {
	let mut environment = Environment::default();
	environment.viewport_size = size(px(400.), px(800.));
	environment
}

fn shown_in(environment: &Environment, build: impl Fn() -> AnyElement + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed(environment.clone());
	support::open(&mut app, build);
	support::batch(&mut app)
}

fn nodes_with<'bytes>(bytes: &'bytes [u8], prop: &Prop<'_>) -> Vec<Vec<Prop<'bytes>>> {
	support::props(bytes)
		.into_values()
		.filter(|props| props.contains(prop))
		.collect()
}

fn node_with<'bytes>(bytes: &'bytes [u8], prop: &Prop<'_>) -> Vec<Prop<'bytes>> {
	let mut nodes = nodes_with(bytes, prop);
	assert_eq!(nodes.len(), 1, "one node has {prop:?}");
	nodes.remove(0)
}

fn assert_has(props: &[Prop<'_>], wanted: &[Prop<'_>]) {
	for prop in wanted {
		assert!(props.contains(prop), "{prop:?} is not in {props:#?}");
	}
}

fn menu(items: impl IntoIterator<Item = DropdownMenuItem>) -> AnyElement {
	div()
		.child(DropdownMenu::new("menu", |_, _, _| {}).children(items))
		.into_any_element()
}

#[test]
fn a_menu_is_drawn_with_compose_s_tokens_below_the_start_of_its_anchor() {
	let bytes = shown_in(&window(), || {
		menu([
			DropdownMenuItem::new("edit", "Edit")
				.leading_icon(svg().path("add.svg"))
				.on_click(|_, _, _| {}),
			DropdownMenuItem::new("share", "Share")
				.trailing_icon(svg().path("add.svg"))
				.on_click(|_, _, _| {}),
		])
	});

	let overlay = node_with(&bytes, &Prop::OverlayModal(true));
	assert_has(&overlay, &[
		Prop::AnchorSide(Some(AnchorSide::Bottom)),
		Prop::OverlayEdgeMarginY(48.),
	]);
	assert!(
		!overlay
			.iter()
			.any(|prop| matches!(prop, Prop::AnchorAlign(_) | Prop::OverlayEdgeMarginX(_))),
		"lined up by its start and kept no way inside the sides, the defaults: {overlay:#?}"
	);
	// `surfaceContainer`, `CornerExtraSmall`, `Level2` and 8 dp above and below the items.
	let container = node_with(&bytes, &Prop::Background(Rgba(0xf3ed_f7ff)));
	assert_has(&container, &[
		Prop::TopLeftRadius(4.),
		Prop::TopRightRadius(4.),
		Prop::BottomRightRadius(4.),
		Prop::BottomLeftRadius(4.),
		Prop::Elevation(3.),
		Prop::PaddingTop(DefiniteLength::Dp(8.)),
		Prop::PaddingBottom(DefiniteLength::Dp(8.)),
	]);
	// `onSurface` in `LabelLarge`, and icons in `onSurfaceVariant`, 24 dp square.
	for text in ["Edit", "Share"] {
		let text = node_with(&bytes, &Prop::Text(text));
		assert_has(&text, &[
			Prop::TextColor(Rgba(0x1d1b_20ff)),
			Prop::TextSize(14.),
			Prop::FontWeight(500.),
		]);
	}
	let icons = nodes_with(&bytes, &Prop::TextColor(Rgba(0x4945_4fff)));
	assert_eq!(icons.len(), 2, "{icons:#?}");
	for icon in icons {
		assert_has(&icon, &[
			Prop::Width(Length::Dp(24.)),
			Prop::Height(Length::Dp(24.)),
		]);
	}
	// The items ripple in `onSurface`.
	let items = nodes_with(&bytes, &Prop::Ripple(Some(Rgba(0x1d1b_201a))));
	assert_eq!(items.len(), 2, "{items:#?}");
}

#[test]
fn a_menu_aligned_by_its_end_lines_its_end_up_with_its_anchor() {
	let bytes = shown_in(&window(), || {
		div()
			.child(
				DropdownMenu::new("menu", |_, _, _| {})
					.align(AnchorAlign::End)
					.child(DropdownMenuItem::new("edit", "Edit")),
			)
			.into_any_element()
	});

	let overlay = node_with(&bytes, &Prop::OverlayModal(true));
	assert_has(&overlay, &[
		Prop::AnchorSide(Some(AnchorSide::Bottom)),
		Prop::AnchorAlign(AnchorAlign::End),
	]);
}

#[test]
fn a_selected_item_is_on_the_tertiary_container_and_told_as_a_selected_radio_button() {
	let bytes = shown_in(&window(), || {
		menu([
			DropdownMenuItem::new("newest", "Newest")
				.leading_icon(svg().path("add.svg"))
				.on_click(|_, _, _| {})
				.selected(true),
			DropdownMenuItem::new("oldest", "Oldest")
				.on_click(|_, _, _| {})
				.selected(false),
			DropdownMenuItem::new("pinned", "Pinned")
				.selected(true)
				.disabled(true),
			DropdownMenuItem::new("refresh", "Refresh").on_click(|_, _, _| {}),
		])
	});
	let radio = Prop::AccessibilityRole(Some(Role::RadioButton));

	// `ItemSelectedContainerColor`, and `onTertiaryContainer` for its text, icon and ripple.
	let selected = node_with(&bytes, &Prop::Background(Rgba(0xffd8_e4ff)));
	assert_has(&selected, &[
		radio,
		Prop::Selected(Some(true)),
		Prop::Ripple(Some(Rgba(0x3111_1d1a))),
	]);
	assert_has(&node_with(&bytes, &Prop::Text("Newest")), &[
		Prop::TextColor(Rgba(0x3111_1dff)),
	]);
	assert_eq!(
		nodes_with(&bytes, &Prop::TextColor(Rgba(0x3111_1dff))).len(),
		2,
		"its text and its icon"
	);

	let unselected = node_with(&bytes, &Prop::Selected(Some(false)));
	assert_has(&unselected, &[radio, Prop::Ripple(Some(Rgba(0x1d1b_201a)))]);
	assert!(
		!unselected
			.iter()
			.any(|prop| matches!(prop, Prop::Background(_))),
		"{unselected:#?}"
	);
	assert_has(&node_with(&bytes, &Prop::Text("Oldest")), &[
		Prop::TextColor(Rgba(0x1d1b_20ff)),
	]);

	// The disabled selected item's container and content at 38%.
	let disabled = node_with(&bytes, &Prop::Background(Rgba(0xffd8_e461)));
	assert_has(&disabled, &[
		radio,
		Prop::Selected(Some(true)),
		Prop::Disabled(true),
	]);
	assert_has(&node_with(&bytes, &Prop::Text("Pinned")), &[
		Prop::TextColor(Rgba(0x3111_1d61)),
	]);

	assert_eq!(
		nodes_with(&bytes, &radio).len(),
		3,
		"an item not given `selected` is told as no radio button"
	);
}

#[test]
fn a_menu_is_as_wide_as_its_widest_item_between_112_and_280_dp() {
	let frames = frames_in(
		&shown_in(&window(), || {
			menu([
				DropdownMenuItem::new("plain", "Plain"),
				DropdownMenuItem::new("icons", "Icons")
					.leading_icon(svg().path("add.svg"))
					.trailing_icon(svg().path("add.svg")),
			])
		}),
		50.,
		&window(),
	);
	// The anchor, the overlay, the container and its column, the plain item, its text's box and
	// its text, and the item with icons, its leading icon, its text's box and text, and its
	// trailing icon. Each item is 12 dp in from its sides, its text 12 dp from each icon.
	assert_eq!(frames[2..], [
		[0., 0., 146., 112.],
		[0., 8., 146., 96.],
		[0., 0., 146., 48.],
		[12., 14., 122., 20.],
		[0., 0., 122., 20.],
		[0., 48., 146., 48.],
		[12., 12., 24., 24.],
		[36., 14., 74., 20.],
		[12., 0., 50., 20.],
		[110., 12., 24., 24.],
	]);

	let narrow = frames_in(
		&shown_in(&window(), || {
			menu([DropdownMenuItem::new("plain", "Plain")])
		}),
		50.,
		&window(),
	);
	assert_eq!(narrow[2], [0., 0., 112., 64.], "{narrow:?}");
	let wide = frames_in(
		&shown_in(&window(), || {
			menu([DropdownMenuItem::new("plain", "Plain")])
		}),
		500.,
		&window(),
	);
	assert_eq!(wide[2][2], 280., "{wide:?}");
}

#[test]
fn a_menu_is_no_taller_than_the_safe_area_above_the_keyboard() {
	let items = || menu((0..30).map(|item| DropdownMenuItem::new(item, format!("Item {item}"))));
	let barred = {
		let mut environment = window();
		environment.safe_area = Edges {
			top: px(24.),
			bottom: px(48.),
			..Edges::default()
		};
		environment
	};
	let tall = shown_in(&barred, items);
	let container = node_with(&tall, &Prop::Background(Rgba(0xf3ed_f7ff)));
	assert_has(&container, &[Prop::MaxHeight(Length::Dp(728.))]);
	assert_eq!(frames_in(&tall, 50., &barred)[2][3], 728.);

	let typing = {
		let mut environment = barred;
		environment.window_insets.ime.bottom = px(300.);
		environment
	};
	let typed = shown_in(&typing, items);
	let container = node_with(&typed, &Prop::Background(Rgba(0xf3ed_f7ff)));
	assert_has(&container, &[Prop::MaxHeight(Length::Dp(476.))]);
}

#[test]
fn a_touch_outside_the_menu_or_back_asks_the_app_to_dismiss_it_and_its_items_do_not() {
	let requests: Rc<RefCell<Vec<DismissRequest>>> = Rc::default();
	let picked = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let (asked, clicked) = (Rc::clone(&requests), Rc::clone(&picked));
	support::open(&mut app, move || {
		let asked = Rc::clone(&asked);
		let clicked = Rc::clone(&clicked);
		div()
			.child(
				DropdownMenu::new("menu", move |request, _, _| {
					asked.borrow_mut().push(*request);
				})
				.child(
					DropdownMenuItem::new("edit", "Edit")
						.on_click(move |_, _, _| clicked.set(clicked.get() + 1)),
				),
			)
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let overlay = support::props(&bytes)
		.into_iter()
		.find(|(_, props)| props.contains(&Prop::OverlayModal(true)))
		.expect("the menu is shown")
		.0;
	let item = support::props(&bytes)
		.into_iter()
		.find(|(_, props)| props.contains(&Prop::Clickable(true)))
		.expect("the item is clicked")
		.0;

	app.click(item);
	assert_eq!(picked.get(), 1);
	assert_eq!(*requests.borrow(), []);
	app.click_outside(overlay);
	app.back(overlay, false);
	assert_eq!(*requests.borrow(), [
		DismissRequest::ClickOutside,
		DismissRequest::Back
	]);
}

#[test]
fn a_disabled_item_or_one_with_no_listener_takes_no_click_and_does_not_ripple() {
	let bytes = shown_in(&window(), || {
		menu([
			DropdownMenuItem::new("edit", "Edit")
				.leading_icon(svg().path("add.svg"))
				.on_click(|_, _, _| {})
				.disabled(true),
			DropdownMenuItem::new("share", "Share"),
		])
	});
	let pressed = support::props(&bytes)
		.into_values()
		.filter(|props| {
			props
				.iter()
				.any(|prop| matches!(prop, Prop::Clickable(true) | Prop::Ripple(Some(_))))
		})
		.count();
	assert_eq!(pressed, 0);
	node_with(&bytes, &Prop::Disabled(true));
	let text = node_with(&bytes, &Prop::Text("Edit"));
	assert_has(&text, &[Prop::TextColor(Rgba(0x1d1b_2061))]);
	assert_eq!(
		nodes_with(&bytes, &Prop::TextColor(Rgba(0x1d1b_2061))).len(),
		2
	);
}

#[test]
fn a_menu_grows_from_80_percent_as_it_fades_in_and_shrinks_as_it_fades_out() {
	let shown = Rc::new(Cell::new(false));
	let mut app = TestApp::new();
	let showing = Rc::clone(&shown);
	support::open(&mut app, move || {
		div()
			.when(showing.get(), |page| {
				page.child(menu([DropdownMenuItem::new("edit", "Edit")]))
			})
			.into_any_element()
	});
	app.take_batches();
	shown.set(true);
	app.update(App::refresh_windows);
	let ops = support::ops(&mut app);
	let enters: Vec<&String> = ops.iter().filter(|op| op.starts_with("Enter")).collect();
	assert_eq!(enters.len(), 1, "{ops:#?}");
	let overlay = ops
		.iter()
		.find(|op| op.contains("OverlayModal(true)"))
		.expect("the menu is shown");
	let node = overlay
		.split(", props")
		.next()
		.expect("an op names its node first")
		.trim_start_matches("SetProps { ");
	assert!(
		enters[0].contains(node) && enters[0].contains("[Opacity(0.0), ScaleX(0.8), ScaleY(0.8)]"),
		"the overlay, {node}, enters: {enters:#?}"
	);
	// The theme's `fast_spatial` and `fast_effects`, expressive.
	let spring = |stiffness: &str, damping_ratio: &str| {
		format!(
			"timing: Timing {{ kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
			 stiffness: {stiffness}, damping_ratio: {damping_ratio}, delay: 0.0 }}"
		)
	};
	for wanted in [
		"Exit([Opacity(0.0), ScaleX(0.8), ScaleY(0.8)])".to_owned(),
		format!("prop: ScaleX, {}", spring("800.0", "0.6")),
		format!("prop: ScaleY, {}", spring("800.0", "0.6")),
		format!("prop: Opacity, {}", spring("3800.0", "1.0")),
	] {
		assert!(overlay.contains(&wanted), "{wanted} is not in {overlay}");
	}
}
