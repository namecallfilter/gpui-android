//! A button is drawn with Compose's tokens and the theme's colors, in a box 48 dp tall that the
//! app's style places, squares while it is pressed, and runs its handler when it is clicked unless
//! it is disabled.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{WindowAppearance, div, px, relative, rems, svg};
use gpui_android_components::{Button, ButtonColors, ButtonSize, ColorScheme};
use gpui_android_wire::{Prop, Rgba};

use crate::support::{self, ADD, Icons, frames};

fn container<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> (NodeId, &'nodes [Prop<'bytes>]) {
	let mut buttons = nodes
		.iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Button))));
	let (node, props) = buttons.next().expect("a node is a button");
	assert!(buttons.next().is_none(), "one node is a button");
	(*node, props)
}

#[test]
fn a_filled_button_is_drawn_with_compose_s_tokens_in_a_box_48_dp_tall_and_squares_while_pressed() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		Button::filled("save", "Save")
			.on_click(|_, _, _| {})
			.into_any_element()
	});
	let spring = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
	              stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 }";
	let corners = [
		"TopLeftRadius",
		"TopRightRadius",
		"BottomRightRadius",
		"BottomLeftRadius",
	];
	let transitions = corners
		.map(|corner| format!("Transition {{ prop: {corner}, timing: {spring} }}"))
		.join(", ");
	assert_eq!(support::ops(&mut app)[2..13], [
		"Create { node: NodeId(1), kind: Container }".to_owned(),
		"SetProps { node: NodeId(1), props: [Set(Display(Flex)), Set(AlignItems(Some(Center))), \
		 Set(MinWidth(Dp(58.0))), Set(MinHeight(Dp(48.0)))] }"
			.to_owned(),
		"Create { node: NodeId(2), kind: Container }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(2), props: [Set(Display(Flex)), Set(FlexGrow(1.0)), \
			 Set(PaddingTop(Dp(10.0))), Set(PaddingRight(Dp(16.0))), \
			 Set(PaddingBottom(Dp(10.0))), Set(PaddingLeft(Dp(16.0))), \
			 Set(Background(Rgba(0x6750a4ff))), Set(Clickable(true)), Set(ColumnGap(Dp(8.0))), \
			 Set(AlignItems(Some(Center))), Set(JustifyContent(Some(Center))), \
			 Set(MinWidth(Dp(0.0))), Set(MinHeight(Dp(40.0))), Set(TopLeftRadius(20.0)), \
			 Set(TopRightRadius(20.0)), \
			 Set(BottomRightRadius(20.0)), \
			 Set(BottomLeftRadius(20.0)), Set(Transitions([{transitions}])), \
			 Set(Pressed([TopLeftRadius(8.0), TopRightRadius(8.0), BottomRightRadius(8.0), \
			 BottomLeftRadius(8.0)])), Set(TouchTarget(48.0)), \
			 Set(Ripple(Some(Rgba(0xffffff1a)))), Set(AccessibilityRole(Some(Button)))] }}"
		),
		"Create { node: NodeId(3), kind: Container }".to_owned(),
		"SetProps { node: NodeId(3), props: [Set(MinWidth(Dp(0.0)))] }".to_owned(),
		"Create { node: NodeId(4), kind: Text }".to_owned(),
		"SetProps { node: NodeId(4), props: [Set(Text(\"Save\")), \
		 Set(TextColor(Rgba(0xffffffff))), Set(TextSize(14.0)), Set(FontWeight(500.0)), \
		 Set(LineHeight(1.4285715)), Set(LetterSpacing(0.007142857))] }"
			.to_owned(),
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }".to_owned(),
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }".to_owned(),
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }".to_owned(),
	]);
}

fn colors(button: fn() -> Button) -> [Option<Rgba>; 4] {
	let mut app = TestApp::new();
	support::open(&mut app, move || button().into_any_element());
	let bytes = support::batch(&mut app);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let find = |prop: fn(&Prop<'_>) -> Option<Rgba>| props.iter().find_map(prop);
	let content = nodes.values().flatten().find_map(|prop| match prop {
		Prop::TextColor(color) => Some(*color),
		_ => None,
	});
	[
		find(|prop| match prop {
			Prop::Background(color) => Some(*color),
			_ => None,
		}),
		content,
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
fn each_kind_of_button_takes_its_colors_from_the_scheme() {
	let some = |color| Some(Rgba(color));
	assert_eq!(colors(|| Button::elevated("b", "B")), [
		some(0xf7f2_faff),
		some(0x6750_a4ff),
		None,
		some(0x6750_a41a),
	]);
	assert_eq!(colors(|| Button::filled("b", "B")), [
		some(0x6750_a4ff),
		some(0xffff_ffff),
		None,
		some(0xffff_ff1a),
	]);
	assert_eq!(colors(|| Button::tonal("b", "B")), [
		some(0xe8de_f8ff),
		some(0x1d19_2bff),
		None,
		some(0x1d19_2b1a),
	]);
	assert_eq!(colors(|| Button::outlined("b", "B")), [
		None,
		some(0x4945_4fff),
		some(0xcac4_d0ff),
		some(0x4945_4f1a),
	]);
	assert_eq!(colors(|| Button::text("b", "B")), [
		None,
		some(0x6750_a4ff),
		None,
		some(0x6750_a41a),
	]);
}

#[test]
fn a_disabled_button_takes_the_disabled_colors_of_its_kind() {
	let some = |color| Some(Rgba(color));
	assert_eq!(colors(|| Button::elevated("b", "B").disabled(true)), [
		some(0x1d1b_201a),
		some(0x4945_4f61),
		None,
		None,
	]);
	assert_eq!(colors(|| Button::filled("b", "B").disabled(true)), [
		some(0x1d1b_201a),
		some(0x4945_4f61),
		None,
		None,
	]);
	assert_eq!(colors(|| Button::tonal("b", "B").disabled(true)), [
		some(0x1d1b_201f),
		some(0x1d1b_2061),
		None,
		None,
	]);
	assert_eq!(colors(|| Button::outlined("b", "B").disabled(true)), [
		None,
		some(0x4945_4f61),
		some(0xcac4_d01a),
		None,
	]);
	assert_eq!(colors(|| Button::text("b", "B").disabled(true)), [
		None,
		some(0x4945_4f61),
		None,
		None,
	]);
}

fn elevation(button: fn() -> Button) -> f32 {
	let mut app = TestApp::new();
	support::open(&mut app, move || button().into_any_element());
	let bytes = support::batch(&mut app);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	props
		.iter()
		.find_map(|prop| match prop {
			Prop::Elevation(elevation) => Some(*elevation),
			_ => None,
		})
		.unwrap_or(0.)
}

#[test]
fn an_elevated_button_is_1_dp_up_unless_it_is_disabled_and_the_others_are_not_up() {
	assert_eq!(elevation(|| Button::elevated("b", "B")), 1.);
	assert_eq!(elevation(|| Button::elevated("b", "B").disabled(true)), 0.);
	for button in [
		|| Button::filled("b", "B"),
		|| Button::tonal("b", "B"),
		|| Button::outlined("b", "B"),
		|| Button::text("b", "B"),
	] {
		assert_eq!(elevation(button), 0.);
	}
}

#[test]
fn a_disabled_button_takes_no_touches_and_is_told_disabled() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		Button::filled("save", "Save")
			.disabled(true)
			.on_click(|_, _, _| panic!("a disabled button is not clicked"))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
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
		"a disabled button is not pressed and takes no clicks: {props:?}"
	);
}

#[test]
fn a_click_on_a_button_runs_its_handler() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let counted = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		Button::outlined("save", "Save")
			.on_click(move |_, _, _| counted.set(counted.get() + 1))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (button, _) = container(&support::props(&bytes));
	app.click(button);
	assert_eq!(clicks.get(), 1);
}

#[test]
fn a_button_takes_its_colors_from_the_theme_each_time_it_renders() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		Button::filled("save", "Save").into_any_element()
	});
	app.take_batches();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.appearance = WindowAppearance::Dark;
		environment
	});
	let bytes = support::batch(&mut app);
	let nodes = support::props(&bytes);
	let set: Vec<&Prop<'_>> = nodes.values().flatten().collect();
	assert!(
		set.contains(&&Prop::Background(Rgba(0xd0bc_ffff))),
		"the dark scheme's primary: {set:?}"
	);
	assert!(
		set.contains(&&Prop::TextColor(Rgba(0x381e_72ff))),
		"the dark scheme's on_primary: {set:?}"
	);
}

#[test]
fn a_button_s_box_is_48_dp_tall_and_its_container_is_centered_in_it_around_its_content() {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, || {
		Button::tonal("add", "Add")
			.icon(svg().path("add.svg"))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	assert_eq!(frames(&bytes, 30.), [
		[0., 0., 90., 48.],
		[0., 4., 90., 40.],
		[16., 10., 20., 20.],
		[44., 10., 30., 20.],
		[0., 0., 30., 20.],
	]);
	let nodes = support::props(&bytes);
	let icon = nodes
		.values()
		.find(|props| props.contains(&Prop::SvgDocument(ADD)))
		.expect("a node shows the icon");
	assert!(
		icon.contains(&Prop::TextColor(Rgba(0x1d19_2bff))),
		"the icon is in the content color: {icon:?}"
	);
}

#[test]
fn an_outlined_button_is_as_large_as_a_filled_one_as_its_outline_takes_no_room() {
	assert_eq!(
		frames(&support::shown(|| Button::outlined("b", "Bold")), 40.),
		frames(&support::shown(|| Button::filled("b", "Bold")), 40.)
	);
}

#[test]
fn the_app_s_style_places_and_sizes_the_box_and_the_container_fills_its_width() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		Button::filled("wide", "Wide")
			.w(px(200.))
			.mt(px(8.))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	assert_eq!(frames(&bytes, 30.), [
		[0., 8., 200., 48.],
		[0., 4., 200., 40.],
		[85., 10., 30., 20.],
		[0., 0., 30., 20.],
	]);
}

#[test]
fn the_box_lays_out_its_container_itself_and_is_never_smaller_than_a_button() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		Button::text("ok", "OK")
			.w(px(40.))
			.min_h(px(0.))
			.flex_col()
			.items_start()
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	assert_eq!(frames(&bytes, 20.), [
		[0., 0., 58., 48.],
		[0., 4., 58., 40.],
		[19., 10., 20., 20.],
		[0., 0., 20., 20.],
	]);
}

#[test]
fn a_button_s_label_takes_the_room_its_parent_leaves_it() {
	// The box, the container and the label's room, with a label 150 dp wide in a parent 100 dp
	// wide, where the label's room is 68 dp wide.
	let laid_out = |parent: fn() -> gpui::Div| {
		let mut app = TestApp::new();
		support::open(&mut app, move || {
			parent()
				.w(px(100.))
				.child(Button::filled("long", "Long"))
				.into_any_element()
		});
		frames(&support::batch(&mut app), 150.)[1..4].to_vec()
	};
	let room = [[0., 0., 100., 48.], [0., 4., 100., 40.], [
		16., 10., 68., 20.,
	]];
	assert_eq!(laid_out(div), room, "in a block");
	assert_eq!(laid_out(|| div().flex()), room, "in a flex row");
}

#[test]
fn the_box_is_at_least_the_least_size_that_the_app_s_style_gives_where_it_is_larger() {
	let laid_out = |build: fn() -> Button| {
		let mut app = TestApp::new();
		support::open(&mut app, move || {
			div().flex().w(px(300.)).child(build()).into_any_element()
		});
		frames(&support::batch(&mut app), 30.)
	};
	assert_eq!(
		laid_out(|| Button::text("ok", "OK").min_w(px(100.)).min_h(rems(4.)))[1..3],
		[[0., 0., 100., 64.], [0., 12., 100., 40.]]
	);
	assert_eq!(
		laid_out(|| Button::text("ok", "OK").min_h(relative(1.)))[1],
		[0., 0., 62., 48.],
		"the least size holds over all of the height of a row of no set height"
	);
}

#[test]
fn a_button_s_corners_are_half_its_height_where_the_font_scale_makes_its_label_taller() {
	// A small button's line is 40 dp tall with 20 dp of padding, and an extra large one's 80 dp
	// with 96 dp.
	for (size, full) in [(ButtonSize::Small, 30.), (ButtonSize::ExtraLarge, 88.)] {
		let mut app = TestApp::new();
		support::open(&mut app, move || {
			Button::filled("save", "Save")
				.button_size(size)
				.into_any_element()
		});
		app.take_batches();
		app.environment_changed({
			let mut environment = Environment::default();
			environment.font_scale = 2.;
			environment
		});
		let bytes = support::batch(&mut app);
		let set: Vec<Prop<'_>> = support::props(&bytes).into_values().flatten().collect();
		assert!(
			set.contains(&Prop::TopLeftRadius(full)),
			"{size:?}: {set:?}"
		);
	}
}

#[test]
fn a_button_of_each_size_is_as_tall_and_padded_as_compose_s_defaults_with_its_icon_and_spacing() {
	// The box, the container, the icon and the label, 30 dp wide, of a tonal button with an icon.
	for (size, laid_out) in [
		(ButtonSize::ExtraSmall, [
			[0., 0., 78., 48.],
			[0., 8., 78., 32.],
			[12., 6., 20., 20.],
			[36., 6., 30., 20.],
		]),
		(ButtonSize::Small, [
			[0., 0., 90., 48.],
			[0., 4., 90., 40.],
			[16., 10., 20., 20.],
			[44., 10., 30., 20.],
		]),
		(ButtonSize::Medium, [
			[0., 0., 110., 56.],
			[0., 0., 110., 56.],
			[24., 16., 24., 24.],
			[56., 18., 30., 20.],
		]),
		(ButtonSize::Large, [
			[0., 0., 170., 96.],
			[0., 0., 170., 96.],
			[48., 32., 32., 32.],
			[92., 38., 30., 20.],
		]),
		(ButtonSize::ExtraLarge, [
			[0., 0., 214., 136.],
			[0., 0., 214., 136.],
			[64., 48., 40., 40.],
			[120., 58., 30., 20.],
		]),
	] {
		let mut app = TestApp::with_assets(Icons);
		support::open(&mut app, move || {
			Button::tonal("add", "Add")
				.icon(svg().path("add.svg"))
				.button_size(size)
				.into_any_element()
		});
		let bytes = support::batch(&mut app);
		assert_eq!(frames(&bytes, 30.)[..4], laid_out, "{size:?}");
	}
}

#[test]
fn a_button_of_each_size_has_its_type_style_and_is_full_but_while_pressed_to_its_shape() {
	// Each type style's line height over its size: label large, title medium, headline small and
	// headline large.
	for (size, line_height, full, pressed) in [
		(ButtonSize::ExtraSmall, 20. / 14., 16., 8.),
		(ButtonSize::Small, 20. / 14., 20., 8.),
		(ButtonSize::Medium, 24. / 16., 28., 12.),
		(ButtonSize::Large, 32. / 24., 48., 16.),
		(ButtonSize::ExtraLarge, 40. / 32., 68., 16.),
	] {
		let bytes = support::shown(move || {
			Button::filled("save", "Save")
				.button_size(size)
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
		let label = nodes
			.values()
			.find(|props| props.contains(&Prop::Text("Save")))
			.expect("a node shows the label");
		assert!(
			label.contains(&Prop::LineHeight(line_height)),
			"{size:?}: {label:?}"
		);
	}
}

#[test]
fn content_takes_the_label_s_place_in_its_style_and_services_read_the_label() {
	let bytes = support::shown(|| Button::filled("send", "Send").content("Custom"));
	let props = support::props(&bytes);
	let custom = props
		.values()
		.find(|props| props.contains(&Prop::Text("Custom")))
		.expect("the content is drawn");
	assert!(
		custom.contains(&Prop::TextColor(Rgba(0xffff_ffff))),
		"{custom:?}"
	);
	assert!(custom.contains(&Prop::TextSize(14.)), "{custom:?}");
	assert!(
		!props
			.values()
			.any(|props| props.contains(&Prop::Text("Send")))
	);
	let (_, button) = support::with_role(&bytes, Role::Button);
	assert!(
		button.contains(&Prop::AccessibilityLabel("Send")),
		"{button:?}"
	);

	let bytes = support::shown(|| Button::filled("send", "Send"));
	let (_, button) = support::with_role(&bytes, Role::Button);
	assert!(
		!button
			.iter()
			.any(|prop| matches!(prop, Prop::AccessibilityLabel(_))),
		"services read a label's text: {button:?}"
	);
}

#[test]
fn the_app_s_colors_replace_the_button_s_and_keep_its_outline() {
	fn custom() -> Button {
		Button::outlined("b", "B").colors(ButtonColors {
			container: support::red(),
			content: support::blue(),
			disabled_container: support::blue(),
			..ButtonColors::outlined(&ColorScheme::light())
		})
	}
	let some = |color| Some(Rgba(color));
	assert_eq!(colors(custom), [
		Some(support::RED),
		Some(support::BLUE),
		some(0xcac4_d0ff),
		some(0x0000_ff1a),
	]);
	assert_eq!(
		colors(|| custom().disabled(true)),
		[
			Some(support::BLUE),
			some(0x4945_4f61),
			some(0xcac4_d01a),
			None
		],
		"a disabled button takes the colors' disabled ones"
	);
}

#[test]
fn the_app_s_shape_and_content_padding_replace_the_button_s() {
	let bytes = support::shown(|| {
		Button::filled("save", "Save")
			.shape(px(4.))
			.content_padding(px(24.), px(16.))
	});
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let set = format!("{props:?}");
	for prop in [
		"PaddingTop(Dp(16.0)), PaddingRight(Dp(24.0)), PaddingBottom(Dp(16.0)), \
		 PaddingLeft(Dp(24.0))",
		"TopLeftRadius(4.0), TopRightRadius(4.0), BottomRightRadius(4.0), BottomLeftRadius(4.0)",
	] {
		assert!(set.contains(prop), "{prop} in {set}");
	}
	assert!(
		!set.contains("Pressed("),
		"the shape holds while the button is pressed: {set}"
	);
	assert_eq!(frames(&bytes, 30.)[..2], [[0., 0., 78., 52.], [
		0., 0., 78., 52.
	]]);
}
