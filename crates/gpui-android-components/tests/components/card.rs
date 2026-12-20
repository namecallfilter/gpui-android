//! A card is drawn with Compose's tokens and the theme's colors, or the app's, with its children in
//! a column in it. A card with a listener fills a box at least 48 dp square that the app's style
//! places and sizes, and one with none takes the app's style itself. A click on a card calls the
//! app if it is given a listener and is not disabled.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{NodeId, TestApp};
use gpui::prelude::*;
use gpui::{Div, div, px};
use gpui_android_components::{Card, CardColors};
use gpui_android_wire::{DefiniteLength, Prop, Rgba};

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

fn drawn(card: fn() -> Card) -> Vec<String> {
	let bytes = shown(move || card().child("Text"));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let text = nodes
		.values()
		.find(|props| props.contains(&Prop::Text("Text")))
		.expect("the card shows its text");
	props
		.iter()
		.chain(text)
		.map(|prop| format!("{prop:?}"))
		.collect()
}

fn block(width: f32, height: f32) -> Div {
	div().w(px(width)).h(px(height))
}

#[test]
fn a_filled_card_is_drawn_with_compose_s_tokens() {
	let props = drawn(|| Card::filled("card"));
	for prop in [
		Prop::Background(Rgba(0xe6e0_e9ff)),
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::TopLeftRadius(12.),
		Prop::TopRightRadius(12.),
		Prop::BottomRightRadius(12.),
		Prop::BottomLeftRadius(12.),
	] {
		assert!(
			props.contains(&format!("{prop:?}")),
			"{prop:?} in {props:#?}"
		);
	}
	assert!(
		!props.iter().any(|prop| {
			["Border", "Elevation", "AccessibilityRole", "Disabled"]
				.iter()
				.any(|name| prop.starts_with(name))
		}),
		"a filled card has no outline, no shadow and no role, and is not disabled: {props:#?}"
	);
}

#[test]
fn an_outlined_card_is_drawn_with_compose_s_tokens() {
	let props = drawn(|| Card::outlined("card"));
	for prop in [
		Prop::Background(Rgba(0xfef7_ffff)),
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::BorderColor(Rgba(0xcac4_d0ff)),
		Prop::BorderTopWidth(1.),
		Prop::BorderRightWidth(1.),
		Prop::BorderBottomWidth(1.),
		Prop::BorderLeftWidth(1.),
		Prop::TopLeftRadius(12.),
	] {
		assert!(
			props.contains(&format!("{prop:?}")),
			"{prop:?} in {props:#?}"
		);
	}
	assert!(
		!props.iter().any(|prop| prop.starts_with("Elevation")),
		"an outlined card has no shadow: {props:#?}"
	);
}

#[test]
fn an_elevated_card_is_drawn_with_compose_s_tokens_and_is_1_dp_up_even_disabled() {
	let props = drawn(|| Card::elevated("card"));
	for prop in [
		Prop::Background(Rgba(0xf7f2_faff)),
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::Elevation(1.),
		Prop::TopLeftRadius(12.),
		Prop::TopRightRadius(12.),
		Prop::BottomRightRadius(12.),
		Prop::BottomLeftRadius(12.),
	] {
		assert!(
			props.contains(&format!("{prop:?}")),
			"{prop:?} in {props:#?}"
		);
	}
	assert!(
		!props.iter().any(|prop| prop.starts_with("Border")),
		"an elevated card has no outline: {props:#?}"
	);
	let disabled = drawn(|| Card::elevated("card").disabled(true));
	// `surface`, as upstream's `surface` at 0.38 over `surface` is, and `onSurface` at 0.38.
	for prop in [
		Prop::Background(Rgba(0xfef7_ffff)),
		Prop::TextColor(Rgba(0x1d1b_2061)),
		Prop::Elevation(1.),
		Prop::Disabled(true),
	] {
		assert!(
			disabled.contains(&format!("{prop:?}")),
			"{prop:?} in {disabled:#?}"
		);
	}
}

#[test]
fn a_disabled_card_is_drawn_in_compose_s_disabled_colors() {
	let filled = drawn(|| Card::filled("card").disabled(true));
	// `surfaceVariant` at 0.38 over `surfaceContainerHighest`, and `onSurface` at 0.38.
	for prop in [
		Prop::Background(Rgba(0xe6e0_eaff)),
		Prop::TextColor(Rgba(0x1d1b_2061)),
		Prop::Disabled(true),
	] {
		assert!(
			filled.contains(&format!("{prop:?}")),
			"{prop:?} in {filled:#?}"
		);
	}
	let outlined = drawn(|| Card::outlined("card").disabled(true));
	// `outline` at 0.12 over `surfaceContainerLow`, as upstream's is, on a container of `surface`.
	for prop in [
		Prop::Background(Rgba(0xfef7_ffff)),
		Prop::BorderColor(Rgba(0xe8e3_ebff)),
		Prop::TextColor(Rgba(0x1d1b_2061)),
		Prop::Disabled(true),
	] {
		assert!(
			outlined.contains(&format!("{prop:?}")),
			"{prop:?} in {outlined:#?}"
		);
	}
	assert!(
		!filled
			.iter()
			.chain(&outlined)
			.any(|prop| prop.starts_with("Elevation")),
		"a disabled filled or outlined card has no shadow: {filled:#?} {outlined:#?}"
	);
}

fn laid_out(card: impl Fn() -> Card + 'static) -> Vec<[f32; 4]> {
	let bytes = shown(move || {
		div()
			.w(px(400.))
			.flex()
			.flex_col()
			.items_start()
			.child(card())
	});
	let mut frames = frames(&bytes, 50.);
	frames.remove(0);
	frames
}

#[test]
fn a_card_lays_its_children_out_in_a_column_from_its_top_and_start() {
	assert_eq!(
		laid_out(|| Card::filled("card")
			.child(block(100., 30.))
			.child(block(60., 40.))),
		[[0., 0., 100., 70.], [0., 0., 100., 30.], [
			0., 30., 60., 40.
		],]
	);
	assert_eq!(
		laid_out(|| Card::outlined("card").child(block(100., 60.))),
		[[0., 0., 100., 60.], [0., 0., 100., 60.]],
		"an outlined card's outline takes no room, as upstream's is drawn over its content"
	);
}

#[test]
fn a_clicked_card_fills_its_box_which_is_at_least_48_dp_square_and_one_with_no_listener_has_none() {
	assert_eq!(
		laid_out(|| Card::filled("card")
			.on_click(|_, _, _| {})
			.child(block(20., 10.))),
		[[0., 0., 48., 48.], [0., 0., 48., 48.], [0., 0., 20., 10.]]
	);
	assert_eq!(
		laid_out(|| Card::filled("card").child(block(20., 10.))),
		[[0., 0., 20., 10.], [0., 0., 20., 10.]],
		"a card with no listener is as large as its content, as upstream's has no least size"
	);
	for clicked in [false, true] {
		let stretched = shown(move || {
			let card = Card::filled("card").child(block(100., 60.));
			div()
				.w(px(400.))
				.flex()
				.flex_col()
				.child(card.when(clicked, |card| card.on_click(|_, _, _| {})))
		});
		let frames = frames(&stretched, 50.);
		assert_eq!(
			(frames[1], frames.last()),
			([0., 0., 400., 60.], Some(&[0., 0., 100., 60.])),
			"a column that stretches its children stretches a card, whose children keep their width"
		);
	}
}

#[test]
fn the_app_s_style_sizes_a_clicked_card_and_its_margin_and_padding_are_outside_it() {
	let set = laid_out(|| {
		Card::filled("card")
			.on_click(|_, _, _| {})
			.w(px(180.))
			.h(px(100.))
			.mt(px(4.))
			.p(px(8.))
	});
	assert_eq!(set, [[0., 4., 180., 100.], [8., 8., 164., 84.]]);
	let narrow = laid_out(|| {
		Card::filled("card")
			.on_click(|_, _, _| {})
			.w(px(60.))
			.child(block(100., 30.))
	});
	assert_eq!(
		narrow[1],
		[0., 0., 60., 48.],
		"a card narrower than its content keeps the width the app gives it"
	);
}

#[test]
fn the_app_s_style_is_a_card_s_own_where_it_has_no_listener() {
	let bytes = shown(|| {
		Card::filled("card")
			.w(px(180.))
			.mt(px(4.))
			.p(px(8.))
			.child(block(100., 30.))
	});
	assert_eq!(frames(&bytes, 50.), [[0., 4., 180., 46.], [
		8., 8., 100., 30.
	]]);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	assert!(
		props.contains(&Prop::PaddingLeft(DefiniteLength::Dp(8.))),
		"the padding is inside the container: {props:?}"
	);
}

#[test]
fn the_app_s_colors_and_shape_replace_the_card_s() {
	fn red() -> CardColors {
		CardColors {
			container: support::red(),
			content: support::blue(),
			disabled_container: support::blue(),
			disabled_content: support::red(),
		}
	}
	let props = drawn(|| Card::outlined("card").colors(red()).shape(px(4.)));
	for prop in [
		Prop::Background(support::RED),
		Prop::TextColor(support::BLUE),
		Prop::BorderColor(Rgba(0xcac4_d0ff)),
		Prop::TopLeftRadius(4.),
		Prop::BottomRightRadius(4.),
	] {
		assert!(
			props.contains(&format!("{prop:?}")),
			"{prop:?} in {props:#?}"
		);
	}
	let disabled = drawn(|| Card::outlined("card").colors(red()).disabled(true));
	for prop in [
		Prop::Background(support::BLUE),
		Prop::TextColor(support::RED),
	] {
		assert!(
			disabled.contains(&format!("{prop:?}")),
			"{prop:?} in {disabled:#?}"
		);
	}
}

fn clicks(card: fn(Box<dyn Fn()>) -> Card) -> (u32, Vec<String>) {
	let count = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let counted = Rc::clone(&count);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		card(Box::new(move || counted.set(counted.get() + 1))).into_any_element()
	});
	let bytes = support::batch(&mut app);
	let nodes = support::props(&bytes);
	let (node, props) = container(&nodes);
	let props = props.iter().map(|prop| format!("{prop:?}")).collect();
	app.click(node);
	(count.get(), props)
}

#[test]
fn a_click_on_a_card_calls_the_app_and_shows_a_ripple_in_its_content_color() {
	let (count, props) = clicks(|count| Card::outlined("card").on_click(move |_, _, _| count()));
	assert_eq!(count, 1);
	assert!(
		props.contains(&format!("{:?}", Prop::Ripple(Some(Rgba(0x1d1b_201a))))),
		"{props:#?}"
	);
}

#[test]
fn a_card_with_no_listener_or_disabled_takes_no_clicks() {
	for props in [
		drawn(|| Card::filled("card")),
		drawn(|| Card::filled("card").disabled(true).on_click(|_, _, _| {})),
		drawn(|| Card::outlined("card").disabled(true)),
	] {
		assert!(
			!props.iter().any(|prop| prop.starts_with("Clickable")
				|| prop.starts_with("Ripple")
				|| prop.starts_with("Pressed")),
			"the card is not pressed and takes no clicks: {props:#?}"
		);
	}
}
