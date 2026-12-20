//! A split button is a button and a trailing button 2 dp apart in a box 48 dp tall, rounded where
//! they meet and further while pressed. The trailing button is of the leading button's kind and is
//! disabled with it. While checked it is round, under the pressed state layer, and told checked, and
//! a click on it tells the app whether it is to be checked.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{px, svg};
use gpui_android_components::{Button, ButtonColors, ButtonSize, ColorScheme, SplitButton};
use gpui_android_wire::Prop;

use crate::support::{self, Icons};

fn split(leading: Button, checked: bool) -> SplitButton {
	SplitButton::new(leading, "More", svg().path("add.svg"), checked).on_change(|_, _, _| {})
}

fn save(checked: bool) -> SplitButton {
	split(
		Button::filled("save", "Save").on_click(|_, _, _| {}),
		checked,
	)
}

fn shown(build: impl Fn() -> SplitButton + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || build().into_any_element());
	support::batch(&mut app)
}

fn buttons(bytes: &[u8]) -> [(NodeId, Vec<String>); 2] {
	let mut buttons: Vec<(NodeId, Vec<String>)> = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Button))))
		.map(|(node, props)| (node, props.iter().map(|prop| format!("{prop:?}")).collect()))
		.collect();
	buttons.sort_by_key(|(node, _)| *node);
	buttons.try_into().expect("a split button is two buttons")
}

fn assert_has(props: &[String], expected: &[&str]) {
	for prop in expected {
		assert!(props.iter().any(|set| set == prop), "{prop} in {props:?}");
	}
}

fn prop<'props>(props: &'props [String], name: &str) -> &'props str {
	let start = format!("{name}(");
	props
		.iter()
		.find(|prop| prop.starts_with(&start))
		.unwrap_or_else(|| panic!("a {name} in {props:?}"))
}

#[test]
fn a_split_button_s_buttons_round_where_they_meet_and_further_while_pressed() {
	let bytes = shown(|| save(false));
	let [(_, leading), (_, trailing)] = buttons(&bytes);
	assert_has(&leading, &[
		"PaddingLeft(Dp(16.0))",
		"PaddingRight(Dp(12.0))",
		"MinWidth(Dp(48.0))",
		"MinHeight(Dp(40.0))",
		"TopLeftRadius(20.0)",
		"TopRightRadius(4.0)",
		"BottomRightRadius(4.0)",
		"BottomLeftRadius(20.0)",
		"Pressed([TopRightRadius(12.0), BottomRightRadius(12.0)])",
	]);
	// The icon is moved toward the smaller corners by 0.11 of how much larger the others are.
	assert_has(&trailing, &[
		"PaddingLeft(Dp(11.24))",
		"PaddingRight(Dp(14.76))",
		"MinWidth(Dp(48.0))",
		"MinHeight(Dp(40.0))",
		"TopLeftRadius(4.0)",
		"TopRightRadius(20.0)",
		"BottomRightRadius(20.0)",
		"BottomLeftRadius(4.0)",
		"Pressed([PaddingRight(Dp(13.88)), PaddingLeft(Dp(12.12)), TopLeftRadius(12.0), \
		 BottomLeftRadius(12.0)])",
	]);
	let spring = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
	              stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 }";
	for animated in [
		"TopLeftRadius",
		"BottomLeftRadius",
		"PaddingLeft",
		"PaddingRight",
	] {
		let transition = format!("Transition {{ prop: {animated}, timing: {spring} }}");
		assert!(
			prop(&trailing, "Transitions").contains(&transition),
			"{animated} moves with the theme's default effects: {trailing:?}"
		);
	}
}

#[test]
fn a_split_button_s_buttons_are_2_dp_apart_and_as_tall_as_each_other_in_a_box_48_dp_tall() {
	let frames = support::frames(&shown(|| save(false)), 40.);
	// The box, its row of buttons, the leading button, its label and the label's text, the trailing
	// button and its icon, 22 dp square.
	assert_eq!(frames, [
		[0., 0., 118., 48.],
		[0., 4., 118., 40.],
		[0., 0., 68., 40.],
		[16., 10., 40., 20.],
		[0., 0., 40., 20.],
		[70., 0., 48., 40.],
		[11., 9., 22., 22.],
	]);
	let [(_, leading), (_, trailing)] = buttons(&shown(|| save(false)));
	for props in [leading, trailing] {
		assert!(
			!props.iter().any(|prop| {
				(prop.starts_with("PaddingTop(") || prop.starts_with("PaddingBottom("))
					&& !prop.ends_with("(Dp(0.0))")
			}),
			"a button is as tall as its line where that is over 40 dp: {props:?}"
		);
	}
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, || save(false).into_any_element());
	app.take_batches();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.font_scale = 3.;
		environment
	});
	let bytes = support::batch(&mut app);
	let set: Vec<String> = support::props(&bytes)
		.into_values()
		.flatten()
		.map(|prop| format!("{prop:?}"))
		.collect();
	assert!(
		set.contains(&"TopRightRadius(30.0)".to_owned())
			&& set.contains(&"TopLeftRadius(30.0)".to_owned()),
		"a line 60 dp tall rounds both buttons' outer corners: {set:?}"
	);
	assert!(
		set.contains(&"PaddingLeft(Dp(10.14))".to_owned()),
		"the icon moves further from corners that are larger: {set:?}"
	);
}

#[test]
fn an_outlined_split_button_is_as_large_as_a_filled_one_as_its_outlines_take_no_room() {
	let laid_out =
		|leading: fn() -> Button| support::frames(&shown(move || split(leading(), false)), 40.);
	assert_eq!(
		laid_out(|| Button::outlined("save", "Save")),
		laid_out(|| Button::filled("save", "Save"))
	);
}

#[test]
fn a_checked_trailing_button_is_round_under_the_pressed_state_layer_and_told_checked() {
	let [(..), (_, unchecked)] = buttons(&shown(|| save(false)));
	assert_has(&unchecked, &[
		"Background(Rgba(0x6750a4ff))",
		"Checked(Some(False))",
		"AccessibilityLabel(\"More\")",
	]);
	let [(..), (_, checked)] = buttons(&shown(|| save(true)));
	// The primary color under a tenth of on primary, and the icon centered between corners that
	// are alike.
	assert_has(&checked, &[
		"Background(Rgba(0x7662adff))",
		"Checked(Some(True))",
		"TopLeftRadius(20.0)",
		"TopRightRadius(20.0)",
		"BottomRightRadius(20.0)",
		"BottomLeftRadius(20.0)",
		"PaddingLeft(Dp(13.0))",
		"PaddingRight(Dp(13.0))",
		"Pressed([PaddingRight(Dp(13.88)), PaddingLeft(Dp(12.12)), TopLeftRadius(12.0), \
		 BottomLeftRadius(12.0)])",
	]);
	// An outlined button's container shows what is under it, so the layer is over that, and its
	// outline is under the layer too.
	let [(..), (_, outlined)] = buttons(&shown(|| split(Button::outlined("s", "S"), true)));
	assert_has(&outlined, &[
		"Background(Rgba(0x49454f1a))",
		"BorderColor(Rgba(0xbdb7c3ff))",
	]);
}

#[test]
fn a_split_button_s_trailing_button_takes_the_leading_button_s_kind() {
	type Kind = fn() -> Button;
	// Each kind with the props that set it apart.
	let kinds: [(Kind, &[&str]); 4] = [
		(|| Button::filled("s", "S"), &["Background"]),
		(|| Button::tonal("s", "S"), &["Background"]),
		(|| Button::elevated("s", "S"), &["Background", "Elevation"]),
		(|| Button::outlined("s", "S"), &["BorderColor"]),
	];
	for (kind, own) in kinds {
		let [(_, leading), (_, trailing)] = buttons(&shown(move || split(kind(), false)));
		let of = |props: &[String], drawn: &str| {
			let start = format!("{drawn}(");
			props.iter().find(|prop| prop.starts_with(&start)).cloned()
		};
		for drawn in ["Background", "BorderColor", "Elevation", "Ripple"] {
			assert_eq!(
				of(&leading, drawn),
				of(&trailing, drawn),
				"{drawn} of {leading:?}"
			);
		}
		for drawn in own.iter().chain(&["Ripple"]) {
			assert!(of(&trailing, drawn).is_some(), "{drawn} in {trailing:?}");
		}
	}
}

#[test]
fn a_click_on_the_trailing_button_tells_the_app_it_is_to_be_checked_or_not() {
	let checked = Rc::new(Cell::new(false));
	let changed = Rc::new(Cell::new(None));
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, {
		let (checked, changed, clicks) =
			(Rc::clone(&checked), Rc::clone(&changed), Rc::clone(&clicks));
		move || {
			let (changed, clicks) = (Rc::clone(&changed), Rc::clone(&clicks));
			let leading = Button::filled("save", "Save")
				.on_click(move |_, _, _| clicks.set(clicks.get() + 1));
			SplitButton::new(leading, "More", svg().path("add.svg"), checked.get())
				.on_change(move |checked, _, _| changed.set(Some(*checked)))
				.into_any_element()
		}
	});
	let [(leading, _), (trailing, _)] = buttons(&support::batch(&mut app));
	app.click(trailing);
	assert_eq!(changed.take(), Some(true));
	checked.set(true);
	app.update(gpui::App::refresh_windows);
	app.click(trailing);
	assert_eq!(changed.take(), Some(false));
	assert_eq!(
		clicks.get(),
		0,
		"a click on the trailing button is not the leading button's"
	);
	app.click(leading);
	assert_eq!((clicks.get(), changed.get()), (1, None));
}

fn disabled(checked: bool) -> SplitButton {
	let leading = Button::filled("save", "Save")
		.disabled(true)
		.on_click(|_, _, _| {});
	split(leading, checked)
}

#[test]
fn a_disabled_leading_button_disables_the_trailing_button_too() {
	let [(_, leading), (_, trailing)] = buttons(&shown(|| disabled(false)));
	for props in [&leading, &trailing] {
		assert_has(props, &["Disabled(true)", "Background(Rgba(0x1d1b201a))"]);
		assert!(
			!props.iter().any(|prop| ["Clickable", "Ripple", "Pressed"]
				.iter()
				.any(|name| prop.starts_with(&format!("{name}(")))),
			"a disabled button is not pressed and takes no clicks: {props:?}"
		);
	}
	// The layer is a tenth of the disabled content's color, which is itself translucent.
	let [(..), (_, checked)] = buttons(&shown(|| disabled(true)));
	assert_has(&checked, &[
		"Background(Rgba(0x29272d22))",
		"TopLeftRadius(20.0)",
	]);
	let transitions = prop(&checked, "Transitions");
	assert!(
		["TopLeftRadius", "PaddingLeft"]
			.iter()
			.all(|animated| transitions.contains(&format!("prop: {animated},"))),
		"a disabled trailing button still moves to and from checked: {transitions}"
	);
}

#[test]
fn the_app_s_style_places_and_sizes_the_box_and_a_width_widens_the_leading_button() {
	let bytes = shown(|| save(false).mt(px(10.)).w(px(200.)));
	let frames = support::frames(&bytes, 40.);
	assert_eq!(frames[0], [0., 10., 200., 48.]);
	assert_eq!(frames[2], [0., 0., 150., 40.]);
	assert_eq!(frames[5], [152., 0., 48., 40.]);
	let styled = shown(|| {
		let leading = Button::filled("save", "Save")
			.on_click(|_, _, _| {})
			.mt(px(30.))
			.w(px(300.));
		split(leading, false)
	});
	assert_eq!(
		support::frames(&styled, 40.),
		support::frames(&shown(|| save(false)), 40.),
		"the leading button's own style is not used"
	);
}

struct Sized {
	size: ButtonSize,
	height: f32,
	leading_start: f32,
	leading_end: f32,
	trailing: f32,
	icon: f32,
	inner: f32,
	inner_pressed: f32,
}

#[test]
fn a_split_button_of_each_size_takes_its_spaces_icon_and_inner_corners_from_compose_s_tokens() {
	for sized in [
		Sized {
			size: ButtonSize::ExtraSmall,
			height: 32.,
			leading_start: 12.,
			leading_end: 10.,
			trailing: 13.,
			icon: 22.,
			inner: 4.,
			inner_pressed: 8.,
		},
		Sized {
			size: ButtonSize::Small,
			height: 40.,
			leading_start: 16.,
			leading_end: 12.,
			trailing: 13.,
			icon: 22.,
			inner: 4.,
			inner_pressed: 12.,
		},
		Sized {
			size: ButtonSize::Medium,
			height: 56.,
			leading_start: 24.,
			leading_end: 24.,
			trailing: 15.,
			icon: 26.,
			inner: 4.,
			inner_pressed: 12.,
		},
		Sized {
			size: ButtonSize::Large,
			height: 96.,
			leading_start: 48.,
			leading_end: 48.,
			trailing: 29.,
			icon: 38.,
			inner: 8.,
			inner_pressed: 20.,
		},
		Sized {
			size: ButtonSize::ExtraLarge,
			height: 136.,
			leading_start: 64.,
			leading_end: 64.,
			trailing: 43.,
			icon: 50.,
			inner: 12.,
			inner_pressed: 20.,
		},
	] {
		let Sized {
			size,
			height,
			leading_start,
			leading_end,
			trailing,
			icon,
			inner,
			inner_pressed,
		} = sized;
		let full = height / 2.;
		// A checked trailing button's corners are alike, so its icon is centered in its space.
		let build = move || {
			split(
				Button::filled("save", "Save")
					.button_size(size)
					.on_click(|_, _, _| {}),
				true,
			)
		};
		let bytes = shown(build);
		let [(_, leading_props), (_, trailing_props)] = buttons(&bytes);
		assert_has(&leading_props, &[
			&format!("PaddingLeft(Dp({leading_start:?}))"),
			&format!("PaddingRight(Dp({leading_end:?}))"),
			&format!("MinHeight(Dp({height:?}))"),
			&format!("TopLeftRadius({full:?})"),
			&format!("TopRightRadius({inner:?})"),
			&format!("BottomRightRadius({inner:?})"),
			&format!("BottomLeftRadius({full:?})"),
			&format!(
				"Pressed([TopRightRadius({inner_pressed:?}), BottomRightRadius({inner_pressed:?})])"
			),
		]);
		assert_has(&trailing_props, &[
			&format!("PaddingLeft(Dp({trailing:?}))"),
			&format!("PaddingRight(Dp({trailing:?}))"),
			&format!("MinHeight(Dp({height:?}))"),
			&format!("TopLeftRadius({full:?})"),
		]);
		let frames = support::frames(&bytes, 40.);
		let shown_icon = frames.last().expect("the trailing button shows its icon");
		assert_eq!([shown_icon[2], shown_icon[3]], [icon, icon], "{size:?}");
	}
}

#[test]
fn the_leading_button_s_colors_are_both_buttons_and_its_shape_and_padding_are_not_used() {
	let custom = || {
		Button::filled("save", "Save")
			.colors(ButtonColors {
				container: support::red(),
				content: support::blue(),
				..ButtonColors::filled(&ColorScheme::light())
			})
			.shape(px(4.))
			.content_padding(px(40.), px(20.))
	};
	let [(_, leading), (_, trailing)] = buttons(&shown(move || split(custom(), false)));
	for props in [&leading, &trailing] {
		assert_has(props, &[
			"Background(Rgba(0xff0000ff))",
			"Ripple(Some(Rgba(0x0000ff1a)))",
		]);
	}
	let [(_, plain), _] = buttons(&shown(|| save(false)));
	let of = |props: &[String], drawn: &str| {
		let start = format!("{drawn}(");
		props.iter().find(|prop| prop.starts_with(&start)).cloned()
	};
	for drawn in ["PaddingLeft", "PaddingTop", "TopLeftRadius", "Pressed"] {
		assert_eq!(of(&leading, drawn), of(&plain, drawn), "{drawn}");
	}
}
