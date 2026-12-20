//! An icon button is drawn with Compose's tokens and the theme's colors, in a box 48 dp square that
//! the app's style places, squares while it is pressed, tells accessibility services its label, and
//! runs its handler when it is clicked unless it is disabled. An icon toggle button switches
//! between its kind's colors and squares its corners while it is checked, is told a checkbox, and
//! tells the app the state it is to have.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{AccessibleElement, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{Svg, div, px, svg};
use gpui_android_components::{
	ButtonSize, ColorScheme, IconButton, IconButtonColors, IconButtonWidthOption, IconSlot,
	IconToggleButton,
};
use gpui_android_wire::{Batch, Prop, Rgba, Toggled};

use crate::support::{self, ADD, Icons, frames};

fn container<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> (NodeId, &'nodes [Prop<'bytes>]) {
	let mut buttons = nodes.iter().filter(|(_, props)| {
		props.contains(&Prop::AccessibilityRole(Some(Role::Button)))
			|| props.contains(&Prop::AccessibilityRole(Some(Role::Checkbox)))
	});
	let (node, props) = buttons.next().expect("a node is a button");
	assert!(buttons.next().is_none(), "one node is a button");
	(*node, props)
}

fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || build().into_any_element());
	support::batch(&mut app)
}

fn add() -> Svg {
	svg().path("add.svg")
}

#[test]
fn a_filled_icon_button_is_drawn_with_compose_s_tokens_and_squares_while_pressed() {
	let bytes = shown(|| IconButton::filled("add", "Add", add()).on_click(|_, _, _| {}));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let set = format!("{props:?}");
	for prop in [
		"Width(Dp(40.0))",
		"Height(Dp(40.0))",
		"TopLeftRadius(20.0), TopRightRadius(20.0), BottomRightRadius(20.0), BottomLeftRadius(20.0)",
		"Pressed([TopLeftRadius(8.0), TopRightRadius(8.0), BottomRightRadius(8.0), \
		 BottomLeftRadius(8.0)])",
		"Transition { prop: TopLeftRadius, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, \
		 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 } }",
		"TouchTarget(48.0)",
		"AccessibilityLabel(\"Add\")",
	] {
		assert!(set.contains(prop), "{prop} in {set}");
	}
}

fn colors<E: IntoElement + 'static>(button: fn() -> E) -> [Option<Rgba>; 4] {
	let bytes = shown(button);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let find = |prop: fn(&Prop<'_>) -> Option<Rgba>| props.iter().find_map(prop);
	let icon = nodes
		.values()
		.find(|props| props.contains(&Prop::SvgDocument(ADD)))
		.expect("a node shows the icon");
	[
		find(|prop| match prop {
			Prop::Background(color) => Some(*color),
			_ => None,
		}),
		icon.iter().find_map(|prop| match prop {
			Prop::TextColor(color) => Some(*color),
			_ => None,
		}),
		find(|prop| match prop {
			Prop::BorderColor(color) => Some(*color),
			_ => None,
		}),
		find(|prop| match prop {
			Prop::Ripple(color) => *color,
			_ => None,
		}),
	]
}

#[test]
fn each_kind_of_icon_button_takes_its_colors_from_the_scheme() {
	let some = |color| Some(Rgba(color));
	assert_eq!(colors(|| IconButton::standard("b", "B", add())), [
		None,
		some(0x4945_4fff),
		None,
		some(0x4945_4f1a),
	]);
	assert_eq!(colors(|| IconButton::filled("b", "B", add())), [
		some(0x6750_a4ff),
		some(0xffff_ffff),
		None,
		some(0xffff_ff1a),
	]);
	assert_eq!(colors(|| IconButton::tonal("b", "B", add())), [
		some(0xe8de_f8ff),
		some(0x1d19_2bff),
		None,
		some(0x1d19_2b1a),
	]);
	assert_eq!(colors(|| IconButton::outlined("b", "B", add())), [
		None,
		some(0x4945_4fff),
		some(0xcac4_d0ff),
		some(0x4945_4f1a),
	]);
}

#[test]
fn a_disabled_icon_button_takes_the_disabled_colors_of_its_kind() {
	let some = |color| Some(Rgba(color));
	assert_eq!(
		colors(|| IconButton::standard("b", "B", add()).disabled(true)),
		[None, some(0x1d1b_2061), None, None]
	);
	for contained in [
		|| IconButton::filled("b", "B", add()).disabled(true),
		|| IconButton::tonal("b", "B", add()).disabled(true),
	] {
		assert_eq!(colors(contained), [
			some(0x1d1b_201a),
			some(0x1d1b_2061),
			None,
			None
		]);
	}
	assert_eq!(
		colors(|| IconButton::outlined("b", "B", add()).disabled(true)),
		[None, some(0x1d1b_2061), some(0xcac4_d061), None]
	);
}

#[test]
fn each_kind_of_icon_toggle_button_switches_colors_when_it_is_checked() {
	let some = |color| Some(Rgba(color));
	assert_eq!(
		colors(|| IconToggleButton::standard("b", "B", add(), true)),
		[None, some(0x6750_a4ff), None, some(0x6750_a41a)]
	);
	assert_eq!(
		colors(|| IconToggleButton::filled("b", "B", add(), false)),
		[
			some(0xf3ed_f7ff),
			some(0x4945_4fff),
			None,
			some(0x4945_4f1a)
		]
	);
	assert_eq!(
		colors(|| IconToggleButton::filled("b", "B", add(), true)),
		[
			some(0x6750_a4ff),
			some(0xffff_ffff),
			None,
			some(0xffff_ff1a)
		]
	);
	assert_eq!(colors(|| IconToggleButton::tonal("b", "B", add(), true)), [
		some(0x625b_71ff),
		some(0xffff_ffff),
		None,
		some(0xffff_ff1a)
	]);
	assert_eq!(
		colors(|| IconToggleButton::outlined("b", "B", add(), false)),
		colors(|| IconButton::outlined("b", "B", add()))
	);
	assert_eq!(
		colors(|| IconToggleButton::outlined("b", "B", add(), true)),
		[
			some(0x322f_35ff),
			some(0xf5ef_f7ff),
			None,
			some(0xf5ef_f71a)
		]
	);
}

#[test]
fn a_checked_icon_toggle_button_squares_its_corners_and_is_told_a_checked_checkbox() {
	let props = |checked: bool| {
		let bytes = shown(move || {
			IconToggleButton::filled("star", "Star", add(), checked).on_change(|_, _, _| {})
		});
		let nodes = support::props(&bytes);
		let (_, props) = container(&nodes);
		format!("{props:?}")
	};
	let unchecked = props(false);
	assert!(
		unchecked.contains("TopLeftRadius(20.0)"),
		"an unchecked icon toggle button is full: {unchecked}"
	);
	let checked = props(true);
	for prop in [
		"TopLeftRadius(12.0)",
		"Pressed([TopLeftRadius(8.0)",
		"AccessibilityRole(Some(Checkbox))",
		&format!("Checked(Some({:?}))", Toggled::True),
		"AccessibilityLabel(\"Star\")",
	] {
		assert!(checked.contains(prop), "{prop} in {checked}");
	}
}

#[test]
fn a_click_on_an_icon_toggle_button_tells_the_app_the_state_it_is_to_have() {
	for checked in [false, true] {
		let told = Rc::new(Cell::new(None));
		let mut app = TestApp::with_assets(Icons);
		let telling = Rc::clone(&told);
		support::open(&mut app, move || {
			let telling = Rc::clone(&telling);
			IconToggleButton::standard("star", "Star", add(), checked)
				.on_change(move |to, _, _| telling.set(Some(*to)))
				.into_any_element()
		});
		let bytes = support::batch(&mut app);
		let (button, _) = container(&support::props(&bytes));
		app.click(button);
		assert_eq!(told.get(), Some(!checked));
	}
}

#[test]
fn a_disabled_icon_button_takes_no_touches_and_is_told_disabled() {
	let bytes = shown(|| {
		IconButton::filled("add", "Add", add())
			.disabled(true)
			.on_click(|_, _, _| panic!("a disabled icon button is not clicked"))
	});
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	assert!(props.contains(&Prop::Disabled(true)), "{props:?}");
	assert!(props.contains(&Prop::TouchTarget(48.)), "{props:?}");
	assert!(
		!props.iter().any(|prop| matches!(
			prop,
			Prop::Clickable(_)
				| Prop::PointerEvents(_)
				| Prop::Ripple(_)
				| Prop::Pressed(_)
				| Prop::Transitions(_)
		)),
		"a disabled icon button is not pressed and takes no clicks: {props:?}"
	);
}

#[test]
fn a_click_on_an_icon_button_runs_its_handler() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::with_assets(Icons);
	let counted = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		IconButton::standard("add", "Add", add())
			.on_click(move |_, _, _| counted.set(counted.get() + 1))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (button, _) = container(&support::props(&bytes));
	app.click(button);
	assert_eq!(clicks.get(), 1);
}

#[test]
fn an_icon_button_s_container_is_40_dp_square_in_the_middle_of_its_box() {
	assert_eq!(
		frames(&shown(|| IconButton::tonal("add", "Add", add())), 0.),
		[[0., 0., 48., 48.], [4., 4., 40., 40.], [8., 8., 24., 24.],]
	);
	let placed = shown(|| {
		IconButton::tonal("add", "Add", add())
			.w(px(100.))
			.mt(px(8.))
	});
	assert_eq!(frames(&placed, 0.), [
		[0., 8., 100., 48.],
		[30., 4., 40., 40.],
		[8., 8., 24., 24.],
	]);
}

#[test]
fn an_icon_button_of_each_size_and_width_option_is_as_large_as_compose_s_tokens() {
	// The container's width at the narrow, uniform and wide options, its height and the icon's
	// size.
	for (size, widths, height, icon) in [
		(ButtonSize::ExtraSmall, [28., 32., 40.], 32., 20.),
		(ButtonSize::Small, [32., 40., 52.], 40., 24.),
		(ButtonSize::Medium, [48., 56., 72.], 56., 24.),
		(ButtonSize::Large, [64., 96., 128.], 96., 32.),
		(ButtonSize::ExtraLarge, [104., 136., 184.], 136., 40.),
	] {
		for (option, width) in [
			IconButtonWidthOption::Narrow,
			IconButtonWidthOption::Uniform,
			IconButtonWidthOption::Wide,
		]
		.into_iter()
		.zip(widths)
		{
			let laid_out = frames(
				&shown(move || {
					IconButton::tonal("add", "Add", add())
						.button_size(size)
						.width_option(option)
				}),
				0.,
			);
			let [_, container, shown_icon] = laid_out[..] else {
				panic!("an icon button is a box, a container and an icon: {laid_out:?}");
			};
			assert_eq!(
				[container[2], container[3], shown_icon[2], shown_icon[3]],
				[width, height, icon, icon],
				"{size:?}, {option:?}"
			);
		}
	}
}

#[test]
fn an_icon_button_of_each_size_is_full_and_squares_to_its_shape_while_pressed() {
	for (size, full, pressed) in [
		(ButtonSize::ExtraSmall, 16., 8.),
		(ButtonSize::Small, 20., 8.),
		(ButtonSize::Medium, 28., 12.),
		(ButtonSize::Large, 48., 16.),
		(ButtonSize::ExtraLarge, 68., 16.),
	] {
		let bytes = shown(move || {
			IconButton::filled("add", "Add", add())
				.button_size(size)
				.width_option(IconButtonWidthOption::Wide)
				.on_click(|_, _, _| {})
		});
		let nodes = support::props(&bytes);
		let (_, props) = container(&nodes);
		let set = format!("{props:?}");
		for prop in [
			format!(
				"TopLeftRadius({full:?}), TopRightRadius({full:?}), BottomRightRadius({full:?}), \
				 BottomLeftRadius({full:?})"
			),
			format!(
				"Pressed([TopLeftRadius({pressed:?}), TopRightRadius({pressed:?}), \
				 BottomRightRadius({pressed:?}), BottomLeftRadius({pressed:?})])"
			),
		] {
			assert!(set.contains(&prop), "{size:?}: {prop} in {set}");
		}
	}
}

#[test]
fn a_custom_icon_is_centered_in_a_box_of_the_icon_s_size_and_color() {
	let bytes = shown(|| {
		let custom = div()
			.test_tag("custom")
			.size(px(18.))
			.child(add().size_full());
		IconButton::filled("b", "B", IconSlot::custom(custom))
	});
	let nodes = support::props(&bytes);
	let (custom, _) = nodes
		.iter()
		.find(|(_, props)| props.contains(&Prop::TestTag("custom")))
		.expect("a node is the custom icon");
	let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
	let (slot, _) = support::children(batch.ops())
		.into_iter()
		.find(|(_, children)| children.contains(custom))
		.expect("a node holds the custom icon");
	support::assert_sized(&nodes[&slot], 24., 24.);
	let svg = nodes
		.values()
		.find(|props| props.contains(&Prop::SvgDocument(ADD)))
		.expect("a node shows the custom icon's svg");
	assert!(
		svg.contains(&Prop::TextColor(Rgba(0xffff_ffff))),
		"the svg takes the icon's color: {svg:?}"
	);
	let frames = support::node_frames(&[&bytes], 0., []);
	assert_eq!(frames[custom], [3., 3., 18., 18.]);
}

#[test]
fn the_app_s_colors_and_shape_replace_the_icon_button_s() {
	fn custom() -> IconButton {
		IconButton::filled("b", "B", add()).colors(IconButtonColors {
			container: support::red(),
			disabled_content: support::blue(),
			..IconButtonColors::filled(&ColorScheme::light())
		})
	}
	let some = |color| Some(Rgba(color));
	assert_eq!(colors(custom), [
		Some(support::RED),
		some(0xffff_ffff),
		None,
		some(0xffff_ff1a),
	]);
	assert_eq!(colors(|| custom().disabled(true)), [
		some(0x1d1b_201a),
		Some(support::BLUE),
		None,
		None
	]);
	let bytes = shown(|| IconButton::standard("b", "B", add()).shape(px(6.)));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let set = format!("{props:?}");
	assert!(
		set.contains(
			"TopLeftRadius(6.0), TopRightRadius(6.0), BottomRightRadius(6.0), BottomLeftRadius(6.0)"
		),
		"{set}"
	);
	assert!(
		!set.contains("Pressed("),
		"the shape holds while the icon button is pressed: {set}"
	);
}
