//! A list item is drawn with Compose's tokens and the theme's colors, as wide as its parent and at
//! least as tall as its lines, with its slots around its main content. Its corners round while it
//! is pressed or selected, and a click on it calls the app unless it is disabled.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{App, ClickEvent, Window, div, px};
use gpui_android_components::ListItem;
use gpui_android_wire::{DefiniteLength, Prop, Rgba, Toggled};

use crate::support::{self, frames, shown};

fn container<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> (NodeId, &'nodes [Prop<'bytes>]) {
	let mut containers = nodes
		.iter()
		.filter(|(_, props)| props.iter().any(|prop| matches!(prop, Prop::Background(_))));
	let (node, props) = containers.next().expect("a node has a background");
	assert!(containers.next().is_none(), "one node has a background");
	(*node, props)
}

fn text<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>, text: &str,
) -> &'nodes [Prop<'bytes>] {
	nodes
		.values()
		.find(|props| props.contains(&Prop::Text(text)))
		.unwrap_or_else(|| panic!("no node shows {text}"))
}

fn text_color(nodes: &HashMap<NodeId, Vec<Prop<'_>>>, shown: &str) -> Rgba {
	text(nodes, shown)
		.iter()
		.find_map(|prop| match prop {
			Prop::TextColor(color) => Some(*color),
			_ => None,
		})
		.unwrap_or_else(|| panic!("{shown} has a color"))
}

fn filled(item: ListItem) -> ListItem {
	item.leading("Leading")
		.trailing("Trailing")
		.overline("Overline")
		.supporting("Supporting")
}

fn radii(props: &[Prop<'_>]) -> Vec<f32> {
	props
		.iter()
		.filter_map(|prop| match prop {
			Prop::TopLeftRadius(radius)
			| Prop::TopRightRadius(radius)
			| Prop::BottomRightRadius(radius)
			| Prop::BottomLeftRadius(radius) => Some(*radius),
			_ => None,
		})
		.collect()
}

#[test]
fn a_list_item_is_drawn_with_compose_s_tokens() {
	let bytes = shown(|| ListItem::new("inbox", "Inbox").on_click(|_, _, _| {}));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	for prop in [
		Prop::Background(Rgba(0xfef7_ffff)),
		Prop::PaddingTop(DefiniteLength::Dp(10.)),
		Prop::PaddingRight(DefiniteLength::Dp(16.)),
		Prop::PaddingBottom(DefiniteLength::Dp(10.)),
		Prop::PaddingLeft(DefiniteLength::Dp(16.)),
		Prop::Ripple(Some(Rgba(0x1d1b_201a))),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
	assert_eq!(radii(props), [4.; 4]);
	let effects = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
	               stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 }";
	let spatial = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
	               stiffness: 800.0, damping_ratio: 0.6, delay: 0.0 }";
	let set = format!("{props:?}");
	assert!(
		set.contains(&format!(
			"Transition {{ prop: Background, timing: {effects} }}"
		)),
		"the color moves with the default effects: {set}"
	);
	for corner in [
		"TopLeftRadius",
		"TopRightRadius",
		"BottomRightRadius",
		"BottomLeftRadius",
	] {
		assert!(
			set.contains(&format!(
				"Transition {{ prop: {corner}, timing: {spatial} }}"
			)),
			"the corners move with the fast spatial motion: {set}"
		);
	}
	assert!(
		set.contains(
			"Pressed([TopLeftRadius(16.0), TopRightRadius(16.0), BottomRightRadius(16.0), \
			 BottomLeftRadius(16.0)])"
		),
		"the corners are large while it is pressed: {set}"
	);
	let headline = text(&nodes, "Inbox");
	for prop in [
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::LineHeight(1.5),
		Prop::LetterSpacing(0.031_25),
	] {
		assert!(headline.contains(&prop), "{prop:?} is not in {headline:?}");
	}
}

#[test]
fn each_slot_takes_its_type_style() {
	let bytes = shown(|| filled(ListItem::new("item", "Headline")));
	let nodes = support::props(&bytes);
	for (slot, size, weight) in [
		("Leading", 16., 500.),
		("Trailing", 11., 500.),
		("Overline", 11., 500.),
		("Supporting", 14., 400.),
	] {
		let props = text(&nodes, slot);
		let size_of = props.iter().find_map(|prop| match prop {
			Prop::TextSize(size) => Some(*size),
			_ => None,
		});
		let weight_of = props.iter().find_map(|prop| match prop {
			Prop::FontWeight(weight) => Some(*weight),
			_ => None,
		});
		assert_eq!(
			(size_of.unwrap_or(16.), weight_of.unwrap_or(400.)),
			(size, weight),
			"{slot}: {props:?}"
		);
	}
}

fn colors(item: fn() -> ListItem) -> (Rgba, Rgba, [Rgba; 4]) {
	let bytes = shown(move || filled(item()));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let background = props
		.iter()
		.find_map(|prop| match prop {
			Prop::Background(color) => Some(*color),
			_ => None,
		})
		.expect("the container has a background");
	let others =
		["Leading", "Trailing", "Overline", "Supporting"].map(|slot| text_color(&nodes, slot));
	(background, text_color(&nodes, "Headline"), others)
}

#[test]
fn a_list_item_takes_its_colors_from_the_scheme_selected_or_not_and_disabled_or_not() {
	let surface = Rgba(0xfef7_ffff);
	let variant = Rgba(0x4945_4fff);
	assert_eq!(
		colors(|| ListItem::new("item", "Headline")),
		(surface, Rgba(0x1d1b_20ff), [variant; 4])
	);
	assert_eq!(
		colors(|| ListItem::selectable("item", "Headline", false)),
		colors(|| ListItem::new("item", "Headline"))
	);
	let on_container = Rgba(0x1d19_2bff);
	let selected = (Rgba(0xe8de_f8ff), on_container, [on_container; 4]);
	assert_eq!(
		colors(|| ListItem::selectable("item", "Headline", true)),
		selected
	);
	assert_eq!(
		colors(|| ListItem::toggleable("item", "Headline", true)),
		selected
	);
	let disabled = Rgba(0x1d1b_2061);
	for item in [
		|| ListItem::new("item", "Headline").disabled(true),
		|| ListItem::selectable("item", "Headline", true).disabled(true),
		|| ListItem::toggleable("item", "Headline", true).disabled(true),
	] {
		assert_eq!(colors(item), (surface, disabled, [disabled; 4]));
	}
}

fn laid_out(build: impl Fn() -> ListItem + 'static) -> Vec<[f32; 4]> {
	let bytes = shown(move || {
		div()
			.w(px(400.))
			.flex()
			.flex_col()
			.items_start()
			.child(build())
	});
	let mut frames = frames(&bytes, 50.);
	frames.remove(0);
	frames
}

#[test]
fn a_list_item_is_as_wide_as_its_parent_and_as_tall_as_its_lines() {
	assert_eq!(laid_out(|| ListItem::new("item", "Headline")), [
		[0., 0., 400., 56.],
		[0., 0., 400., 56.],
		[16., 18., 368., 20.],
		[0., 0., 368., 20.],
	]);
	// Two lines are centered down the container.
	let two = laid_out(|| ListItem::new("item", "Headline").supporting("Supporting"));
	assert_eq!(two[1..4], [[0., 0., 400., 72.], [16., 16., 368., 40.], [
		0., 0., 368., 20.
	],]);
	let overline = laid_out(|| ListItem::new("item", "Headline").overline("Overline"));
	assert_eq!(
		overline[1..3],
		[[0., 0., 400., 72.], [16., 16., 368., 40.],]
	);
	// Three lines are at the top of it.
	let three = laid_out(|| {
		ListItem::new("item", "Headline")
			.overline("Overline")
			.supporting("Supporting")
	});
	assert_eq!(three[1..], [
		[0., 0., 400., 88.],
		[16., 10., 368., 60.],
		[0., 0., 368., 20.],
		[0., 0., 368., 20.],
		[0., 20., 368., 20.],
		[0., 40., 368., 20.],
		[0., 0., 368., 20.],
	]);
}

#[test]
fn the_leading_and_trailing_content_are_beside_the_main_content_and_aligned_as_it_is() {
	let one = laid_out(|| {
		ListItem::new("item", "Headline")
			.leading("Leading")
			.trailing("Trailing")
	});
	assert_eq!(one[1..], [
		[0., 0., 400., 56.],
		[16., 18., 62., 20.],
		[0., 0., 50., 20.],
		[78., 18., 244., 20.],
		[0., 0., 244., 20.],
		[322., 18., 62., 20.],
		[12., 0., 50., 20.],
	]);
	let three = laid_out(|| filled(ListItem::new("item", "Headline")));
	assert_eq!([three[2], three[4], three[10]], [
		[16., 10., 62., 20.],
		[78., 10., 244., 60.],
		[322., 10., 62., 20.]
	]);
}

fn beside(width: f32) -> [[f32; 4]; 3] {
	let boxes = || {
		div()
			.flex()
			.flex_wrap()
			.child(div().w(px(30.)).h(px(10.)))
			.child(div().w(px(30.)).h(px(10.)))
	};
	let bytes = shown(move || {
		div().w(px(width)).child(
			ListItem::new("item", "Headline")
				.leading(boxes())
				.trailing(boxes()),
		)
	});
	let frames = frames(&bytes, 400.);
	[frames[3], frames[7], frames[9]]
}

#[test]
fn the_leading_and_trailing_content_keep_their_width_and_the_main_content_takes_the_rest() {
	// The main content is narrower than its text, which wraps in it.
	assert_eq!(beside(400.), [
		[16., 23., 72., 10.],
		[88., 18., 224., 20.],
		[312., 23., 72., 10.]
	]);
	// The leading and trailing content are wider than the container leaves them.
	assert_eq!(beside(150.), [[16., 23., 72., 10.], [88., 18., 0., 20.], [
		88., 23., 72., 10.
	]]);
}

#[test]
fn the_app_s_style_places_and_sizes_the_box_and_the_container_fills_its_width() {
	let set = laid_out(|| ListItem::new("item", "Headline").w(px(200.)).mt(px(8.)));
	assert_eq!(set[..2], [[0., 8., 200., 56.], [0., 0., 200., 56.]]);
	let margins = laid_out(|| ListItem::new("item", "Headline").mx(px(8.)));
	assert_eq!(margins[..2], [[8., 0., 384., 56.], [0., 0., 384., 56.]]);
	// A parent places a list item whose width the app sets as it places its other children.
	let centered = shown(|| {
		div()
			.w(px(400.))
			.flex()
			.flex_col()
			.items_center()
			.child(ListItem::new("item", "Headline").w(px(200.)))
	});
	assert_eq!(frames(&centered, 50.)[1], [100., 0., 200., 56.]);
}

#[test]
fn a_list_item_s_corners_round_while_it_is_pressed_or_selected() {
	// The corners, the ripple, and whether the corners are other ones while pressed.
	let pressed = |item: fn() -> ListItem| {
		let bytes = shown(item);
		let nodes = support::props(&bytes);
		let (_, props) = container(&nodes);
		let ripple = props.iter().find_map(|prop| match prop {
			Prop::Ripple(color) => *color,
			_ => None,
		});
		let pressed = props.iter().any(|prop| matches!(prop, Prop::Pressed(_)));
		(radii(props), ripple, pressed)
	};
	assert_eq!(
		pressed(|| ListItem::new("item", "Headline")),
		(vec![4.; 4], None, false),
		"a list item that is not clicked is not pressed"
	);
	let on_surface = Some(Rgba(0x1d1b_201a));
	assert_eq!(
		pressed(|| ListItem::new("item", "Headline").on_click(|_, _, _| {})),
		(vec![4.; 4], on_surface, true)
	);
	assert_eq!(
		pressed(|| ListItem::selectable("item", "Headline", false)),
		(vec![4.; 4], on_surface, true)
	);
	// A selected list item's corners are already those of a pressed one.
	let on_secondary_container = Some(Rgba(0x1d19_2b1a));
	assert_eq!(
		pressed(|| ListItem::selectable("item", "Headline", true)),
		(vec![16.; 4], on_secondary_container, false)
	);
	assert_eq!(
		pressed(|| ListItem::toggleable("item", "Headline", true)),
		(vec![16.; 4], on_secondary_container, false)
	);
	assert_eq!(
		pressed(|| ListItem::toggleable("item", "Headline", true).disabled(true)),
		(vec![16.; 4], None, false)
	);
}

fn clicked(calls: Rc<RefCell<Vec<String>>>) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
	move |_, _, _| calls.borrow_mut().push("click".to_owned())
}

fn changed(calls: Rc<RefCell<Vec<String>>>) -> impl Fn(&bool, &mut Window, &mut App) {
	move |checked, _, _| calls.borrow_mut().push(checked.to_string())
}

fn calls(item: fn(Rc<RefCell<Vec<String>>>) -> ListItem) -> Vec<String> {
	let calls = Rc::new(RefCell::new(Vec::new()));
	let mut app = TestApp::new();
	let recorded = Rc::clone(&calls);
	support::open(&mut app, move || {
		item(Rc::clone(&recorded)).into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (node, _) = container(&support::props(&bytes));
	app.click(node);
	calls.take()
}

#[test]
fn a_click_calls_the_app_with_the_state_a_toggleable_list_item_is_to_have() {
	assert_eq!(
		calls(|calls| ListItem::new("item", "Headline").on_click(clicked(calls))),
		["click"]
	);
	assert_eq!(
		calls(|calls| {
			ListItem::selectable("item", "Headline", true)
				.on_click(clicked(Rc::clone(&calls)))
				.on_change(changed(calls))
		}),
		["click"],
		"a selectable list item has no state of its own to change"
	);
	assert_eq!(
		calls(|calls| ListItem::toggleable("item", "Headline", false).on_change(changed(calls))),
		["true"]
	);
	assert_eq!(
		calls(|calls| {
			ListItem::toggleable("item", "Headline", true)
				.on_click(clicked(Rc::clone(&calls)))
				.on_change(changed(calls))
		}),
		["click", "false"]
	);
}

#[test]
fn a_disabled_list_item_takes_no_clicks_and_is_told_disabled() {
	let bytes = shown(|| {
		ListItem::toggleable("item", "Headline", false)
			.disabled(true)
			.on_click(|_, _, _| panic!("a disabled list item is not clicked"))
			.on_change(|_, _, _| panic!("a disabled list item is not changed"))
	});
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	assert!(props.contains(&Prop::Disabled(true)), "{props:?}");
	assert!(
		!props.iter().any(|prop| matches!(
			prop,
			Prop::Clickable(_) | Prop::Ripple(_) | Prop::Pressed(_)
		)),
		"a disabled list item is not pressed and takes no clicks: {props:?}"
	);
}

fn told(item: fn() -> ListItem) -> (Option<Role>, Option<Toggled>, Option<bool>) {
	let bytes = shown(item);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let role = props.iter().find_map(|prop| match prop {
		Prop::AccessibilityRole(role) => *role,
		_ => None,
	});
	let checked = props.iter().find_map(|prop| match prop {
		Prop::Checked(checked) => *checked,
		_ => None,
	});
	let selected = props.iter().find_map(|prop| match prop {
		Prop::Selected(selected) => *selected,
		_ => None,
	});
	(role, checked, selected)
}

#[test]
fn a_selectable_list_item_is_told_a_radio_button_and_a_toggleable_one_a_checkbox() {
	assert_eq!(
		told(|| ListItem::new("item", "Headline")),
		(None, None, None)
	);
	assert_eq!(
		told(|| ListItem::new("item", "Headline").on_click(|_, _, _| {})),
		(None, None, None)
	);
	assert_eq!(
		told(|| ListItem::selectable("item", "Headline", true)),
		(Some(Role::RadioButton), None, Some(true))
	);
	assert_eq!(
		told(|| ListItem::selectable("item", "Headline", false)),
		(Some(Role::RadioButton), None, Some(false))
	);
	assert_eq!(
		told(|| ListItem::toggleable("item", "Headline", true)),
		(Some(Role::Checkbox), Some(Toggled::True), None)
	);
	assert_eq!(
		told(|| ListItem::toggleable("item", "Headline", false)),
		(Some(Role::Checkbox), Some(Toggled::False), None)
	);
}
