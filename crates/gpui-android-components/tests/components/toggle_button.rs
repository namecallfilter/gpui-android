//! A toggle button is drawn as a button of its kind in the colors for whether it is checked, is
//! told a checkbox and whether it is checked, squares while checked and further while pressed, and
//! tells the app the opposite of whether it is checked when it is clicked.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::svg;
use gpui_android_components::{ButtonSize, ToggleButton};
use gpui_android_wire::{Prop, Rgba};

use crate::support::{self, ADD, Icons};

fn container(bytes: &[u8]) -> (NodeId, Vec<String>) {
	let (node, props) = support::with_role(bytes, Role::Checkbox);
	(node, props.iter().map(|prop| format!("{prop:?}")).collect())
}

fn assert_has(props: &[String], expected: &[&str]) {
	for prop in expected {
		assert!(props.iter().any(|set| set == prop), "{prop} in {props:?}");
	}
}

type Kind = fn(bool) -> ToggleButton;

type Colors = [Option<Rgba>; 3];

fn colors(toggle: impl Fn() -> ToggleButton + 'static) -> Colors {
	let bytes = support::shown(toggle);
	let (_, props) = support::with_role(&bytes, Role::Checkbox);
	let content = support::props(&bytes)
		.into_values()
		.flatten()
		.find_map(|prop| match prop {
			Prop::TextColor(color) => Some(color),
			_ => None,
		});
	[
		props.iter().find_map(|prop| match prop {
			Prop::Background(color) => Some(*color),
			_ => None,
		}),
		content,
		props.iter().find_map(|prop| match prop {
			Prop::BorderColor(color) => Some(*color),
			_ => None,
		}),
	]
}

#[test]
fn each_kind_of_toggle_button_takes_its_colors_for_checked_or_not_from_the_scheme() {
	let some = |color| Some(Rgba(color));
	let kinds: [(Kind, [Colors; 2]); 4] = [
		(|checked| ToggleButton::elevated("t", "T", checked), [
			[some(0xf7f2_faff), some(0x6750_a4ff), None],
			[some(0x6750_a4ff), some(0xffff_ffff), None],
		]),
		(|checked| ToggleButton::filled("t", "T", checked), [
			[some(0xf3ed_f7ff), some(0x4945_4fff), None],
			[some(0x6750_a4ff), some(0xffff_ffff), None],
		]),
		(|checked| ToggleButton::tonal("t", "T", checked), [
			[some(0xe8de_f8ff), some(0x1d19_2bff), None],
			[some(0x625b_71ff), some(0xffff_ffff), None],
		]),
		(|checked| ToggleButton::outlined("t", "T", checked), [
			[None, some(0x4945_4fff), some(0xcac4_d0ff)],
			[some(0x322f_35ff), some(0xf5ef_f7ff), None],
		]),
	];
	for (kind, [unchecked, checked]) in kinds {
		assert_eq!(colors(move || kind(false)), unchecked);
		assert_eq!(colors(move || kind(true)), checked);
	}
}

#[test]
fn a_disabled_toggle_button_takes_its_kind_s_disabled_colors() {
	let some = |color| Some(Rgba(color));
	let disabled = |kind: Kind, checked| move || kind(checked).disabled(true);
	let filled = |checked| ToggleButton::filled("t", "T", checked);
	let tonal = |checked| ToggleButton::tonal("t", "T", checked);
	let elevated = |checked| ToggleButton::elevated("t", "T", checked);
	let outlined = |checked| ToggleButton::outlined("t", "T", checked);
	for checked in [false, true] {
		for kind in [filled, tonal, elevated] {
			assert_eq!(colors(disabled(kind, checked)), [
				some(0x1d1b_201a),
				some(0x4945_4f61),
				None,
			]);
		}
	}
	assert_eq!(colors(disabled(outlined, false)), [
		some(0xcac4_d01a),
		some(0x4945_4f61),
		some(0xcac4_d01a),
	]);
	assert_eq!(colors(disabled(outlined, true)), [
		some(0xcac4_d01a),
		some(0x4945_4f61),
		None,
	]);
}

#[test]
fn a_toggle_button_is_told_a_checkbox_and_squares_while_checked_and_further_while_pressed() {
	let spring = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
	              stiffness: 800.0, damping_ratio: 0.6, delay: 0.0 }";
	for (checked, radius) in [(false, 20.), (true, 12.)] {
		let (_, props) = container(&support::shown(move || {
			ToggleButton::filled("t", "Bold", checked).on_change(|_, _, _| {})
		}));
		let told = if checked { "True" } else { "False" };
		assert_has(&props, &[
			&format!("Checked(Some({told}))"),
			&format!("TopLeftRadius({radius:?})"),
			&format!("TopRightRadius({radius:?})"),
			&format!("BottomRightRadius({radius:?})"),
			&format!("BottomLeftRadius({radius:?})"),
			"Pressed([TopLeftRadius(8.0), TopRightRadius(8.0), BottomRightRadius(8.0), \
			 BottomLeftRadius(8.0)])",
			&format!(
				"Transitions([Transition {{ prop: TopLeftRadius, timing: {spring} }}, \
				 Transition {{ prop: TopRightRadius, timing: {spring} }}, \
				 Transition {{ prop: BottomRightRadius, timing: {spring} }}, \
				 Transition {{ prop: BottomLeftRadius, timing: {spring} }}])"
			),
		]);
	}
}

#[test]
fn a_click_tells_the_app_the_opposite_of_whether_the_toggle_button_is_checked() {
	let checked = Rc::new(Cell::new(false));
	let changed = Rc::new(Cell::new(None));
	let mut app = TestApp::new();
	support::open(&mut app, {
		let (checked, changed) = (Rc::clone(&checked), Rc::clone(&changed));
		move || {
			let changed = Rc::clone(&changed);
			ToggleButton::tonal("bold", "Bold", checked.get())
				.on_change(move |checked, _, _| changed.set(Some(*checked)))
				.into_any_element()
		}
	});
	let (node, _) = container(&support::batch(&mut app));
	app.click(node);
	assert_eq!(changed.take(), Some(true));
	checked.set(true);
	app.update(gpui::App::refresh_windows);
	app.click(node);
	assert_eq!(changed.take(), Some(false));
}

#[test]
fn a_disabled_toggle_button_is_told_disabled_and_is_not_pressed_but_moves_to_and_from_checked() {
	let (_, props) = container(&support::shown(|| {
		ToggleButton::filled("t", "Bold", true)
			.disabled(true)
			.on_change(|_, _, _| {})
	}));
	assert_has(&props, &["Disabled(true)", "Checked(Some(True))"]);
	assert!(
		!props.iter().any(|prop| ["Clickable", "Ripple", "Pressed"]
			.iter()
			.any(|name| prop.starts_with(&format!("{name}(")))),
		"a disabled toggle button is not pressed and takes no clicks: {props:?}"
	);
	assert!(
		props
			.iter()
			.any(|prop| prop.starts_with("Transitions(") && prop.contains("prop: TopLeftRadius,")),
		"a disabled toggle button's corners still move as the app checks it: {props:?}"
	);
}

#[test]
fn an_outlined_toggle_button_s_outline_fades_with_default_effects_and_narrows_with_fast_spatial() {
	let spring = |stiffness: f32, damping_ratio: f32| {
		format!(
			"Timing {{ kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
			 stiffness: {stiffness:?}, damping_ratio: {damping_ratio:?}, delay: 0.0 }}"
		)
	};
	let fast_spatial = spring(800., 0.6);
	let expected = [
		format!(
			"Transition {{ prop: BorderColor, timing: {} }}",
			spring(1600., 1.)
		),
		format!("Transition {{ prop: BorderTopWidth, timing: {fast_spatial} }}"),
		format!("Transition {{ prop: BorderRightWidth, timing: {fast_spatial} }}"),
		format!("Transition {{ prop: BorderBottomWidth, timing: {fast_spatial} }}"),
		format!("Transition {{ prop: BorderLeftWidth, timing: {fast_spatial} }}"),
	];
	for checked in [false, true] {
		for disabled in [false, true] {
			let (_, props) = container(&support::shown(move || {
				ToggleButton::outlined("t", "Bold", checked).disabled(disabled)
			}));
			for transition in &expected {
				assert!(
					props
						.iter()
						.any(|prop| prop.starts_with("Transitions(") && prop.contains(transition)),
					"{transition} in {props:?}, checked: {checked}, disabled: {disabled}"
				);
			}
		}
	}
}

#[test]
fn an_outlined_toggle_button_s_outline_is_1_dp_wide_and_of_no_width_while_it_is_checked() {
	// The widths the container is set, where one of no width is not set, as that is the default.
	let widths = |checked, disabled| -> Vec<f32> {
		let bytes =
			support::shown(move || ToggleButton::outlined("t", "Bold", checked).disabled(disabled));
		let (_, props) = support::with_role(&bytes, Role::Checkbox);
		props
			.iter()
			.filter_map(|prop| match prop {
				Prop::BorderTopWidth(width)
				| Prop::BorderRightWidth(width)
				| Prop::BorderBottomWidth(width)
				| Prop::BorderLeftWidth(width) => Some(*width),
				_ => None,
			})
			.collect()
	};
	for disabled in [false, true] {
		assert_eq!(widths(false, disabled), [1.; 4], "disabled: {disabled}");
		assert_eq!(
			widths(true, disabled),
			Vec::<f32>::new(),
			"disabled: {disabled}"
		);
	}
}

#[test]
fn a_toggle_button_is_as_wide_as_its_label_in_a_box_at_least_48_dp_wide() {
	let filled = |checked| move || ToggleButton::filled("t", "Bold", checked);
	// The box, the container, the label and the label's text.
	assert_eq!(support::frames(&support::shown(filled(false)), 40.), [
		[0., 0., 72., 48.],
		[0., 4., 72., 40.],
		[16., 10., 40., 20.],
		[0., 0., 40., 20.],
	]);
	assert_eq!(
		support::frames(&support::shown(filled(false)), 10.)[0],
		[0., 0., 48., 48.],
		"a toggle button has no least width of its own"
	);
	let outlined = |checked| move || ToggleButton::outlined("t", "Bold", checked);
	assert_eq!(
		support::frames(&support::shown(outlined(true)), 40.),
		support::frames(&support::shown(outlined(false)), 40.),
		"an outlined toggle button keeps its size when it is checked"
	);
}

fn elevation(toggle: impl Fn() -> ToggleButton + 'static) -> f32 {
	let bytes = support::shown(toggle);
	let (_, props) = support::with_role(&bytes, Role::Checkbox);
	props
		.iter()
		.find_map(|prop| match prop {
			Prop::Elevation(elevation) => Some(*elevation),
			_ => None,
		})
		.unwrap_or(0.)
}

#[test]
fn an_elevated_toggle_button_is_1_dp_up_checked_or_not_unless_it_is_disabled() {
	for checked in [false, true] {
		assert_eq!(
			elevation(move || ToggleButton::elevated("t", "T", checked)),
			1.
		);
		assert_eq!(
			elevation(move || ToggleButton::elevated("t", "T", checked).disabled(true)),
			0.
		);
		assert_eq!(
			elevation(move || ToggleButton::filled("t", "T", checked)),
			0.
		);
	}
}

#[test]
fn a_toggle_button_s_icon_is_before_its_label_in_the_color_of_its_content() {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, || {
		ToggleButton::tonal("add", "Add", true)
			.icon(svg().path("add.svg"))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	assert_eq!(support::frames(&bytes, 30.), [
		[0., 0., 90., 48.],
		[0., 4., 90., 40.],
		[16., 10., 20., 20.],
		[44., 10., 30., 20.],
		[0., 0., 30., 20.],
	]);
	let icon = support::props(&bytes)
		.into_values()
		.find(|props| props.contains(&Prop::SvgDocument(ADD)))
		.expect("a node shows the icon");
	assert!(
		icon.contains(&Prop::TextColor(Rgba(0xffff_ffff))),
		"the icon is in a checked tonal toggle button's on_secondary: {icon:?}"
	);
}

#[test]
fn a_checked_toggle_button_of_each_size_squares_to_its_shape_and_further_while_pressed() {
	for (size, checked, pressed) in [
		(ButtonSize::ExtraSmall, 12., 8.),
		(ButtonSize::Small, 12., 8.),
		(ButtonSize::Medium, 16., 12.),
		(ButtonSize::Large, 28., 16.),
		(ButtonSize::ExtraLarge, 28., 16.),
	] {
		let (_, props) = container(&support::shown(move || {
			ToggleButton::filled("t", "Bold", true)
				.button_size(size)
				.on_change(|_, _, _| {})
		}));
		assert_has(&props, &[
			&format!("TopLeftRadius({checked:?})"),
			&format!("TopRightRadius({checked:?})"),
			&format!("BottomRightRadius({checked:?})"),
			&format!("BottomLeftRadius({checked:?})"),
			&format!(
				"Pressed([TopLeftRadius({pressed:?}), TopRightRadius({pressed:?}), \
				 BottomRightRadius({pressed:?}), BottomLeftRadius({pressed:?})])"
			),
		]);
	}
}
