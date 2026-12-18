//! A connected button group lays its toggle buttons out in a row 2 dp apart, full at the row's ends
//! and rounded less where two buttons meet, and less again while one is pressed. A checked button is
//! full all round. A group tells its buttons checkboxes, radio buttons or tabs, as its role says.

use gpui::android::{NodeId, Role};
use gpui::prelude::*;
use gpui::px;
use gpui_android_components::{ButtonSize, ConnectedButtonGroup, ToggleButton};
use gpui_android_wire::Prop;

use crate::support;

fn group(labels: &'static [&'static str], checked: Option<usize>) -> ConnectedButtonGroup {
	ConnectedButtonGroup::new().buttons(labels.iter().enumerate().map(|(index, label)| {
		ToggleButton::outlined(*label, *label, checked == Some(index)).on_change(|_, _, _| {})
	}))
}

fn buttons(bytes: &[u8]) -> Vec<(NodeId, Vec<String>)> {
	let mut buttons: Vec<(NodeId, Vec<String>)> = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Checkbox))))
		.map(|(node, props)| (node, props.iter().map(|prop| format!("{prop:?}")).collect()))
		.collect();
	buttons.sort_by_key(|(node, _)| *node);
	buttons
}

fn corners(props: &[String]) -> Vec<&str> {
	props
		.iter()
		.filter(|prop| prop.contains("Radius(") && !prop.starts_with("Transitions("))
		.map(String::as_str)
		.collect()
}

#[test]
fn a_group_s_ends_are_full_and_its_buttons_round_less_where_they_meet_and_while_pressed() {
	let bytes = support::shown(|| group(&["Work", "Food", "Gym"], None));
	let buttons = buttons(&bytes);
	let corners: Vec<Vec<&str>> = buttons.iter().map(|(_, props)| corners(props)).collect();
	assert_eq!(corners, [
		vec![
			"TopLeftRadius(20.0)",
			"TopRightRadius(8.0)",
			"BottomRightRadius(8.0)",
			"BottomLeftRadius(20.0)",
			"Pressed([TopRightRadius(4.0), BottomRightRadius(4.0)])",
		],
		vec![
			"TopLeftRadius(8.0)",
			"TopRightRadius(8.0)",
			"BottomRightRadius(8.0)",
			"BottomLeftRadius(8.0)",
			"Pressed([TopLeftRadius(4.0), TopRightRadius(4.0), BottomRightRadius(4.0), \
			 BottomLeftRadius(4.0)])",
		],
		vec![
			"TopLeftRadius(8.0)",
			"TopRightRadius(20.0)",
			"BottomRightRadius(20.0)",
			"BottomLeftRadius(8.0)",
			"Pressed([TopLeftRadius(4.0), BottomLeftRadius(4.0)])",
		],
	]);
	let spring = "stiffness: 800.0, damping_ratio: 0.6";
	for (_, props) in &buttons {
		let transitions = props
			.iter()
			.find(|prop| prop.starts_with("Transitions("))
			.expect("a button's corners move");
		assert_eq!(
			transitions
				.split("Transition {")
				.filter(|transition| transition.contains("Radius,") && transition.contains(spring))
				.count(),
			4,
			"the corners move with the theme's fast spatial motion: {transitions}"
		);
	}
}

#[test]
fn a_checked_button_in_a_group_is_full_all_round_but_where_it_meets_another_while_pressed() {
	let bytes = support::shown(|| group(&["Work", "Food", "Gym"], Some(1)));
	let buttons = buttons(&bytes);
	assert_eq!(corners(&buttons[1].1), [
		"TopLeftRadius(20.0)",
		"TopRightRadius(20.0)",
		"BottomRightRadius(20.0)",
		"BottomLeftRadius(20.0)",
		"Pressed([TopLeftRadius(4.0), TopRightRadius(4.0), BottomRightRadius(4.0), \
		 BottomLeftRadius(4.0)])",
	]);
	assert!(
		buttons[1].1.contains(&"Checked(Some(True))".to_owned()),
		"{:?}",
		buttons[1].1
	);
	assert!(
		corners(&buttons[0].1).contains(&"TopRightRadius(8.0)"),
		"a neighbor of a checked button keeps its corners: {:?}",
		buttons[0].1
	);
}

#[test]
fn a_lone_button_in_a_group_is_full_all_round_even_while_pressed() {
	let bytes = support::shown(|| group(&["Work"], None));
	let buttons = buttons(&bytes);
	assert_eq!(corners(&buttons[0].1), [
		"TopLeftRadius(20.0)",
		"TopRightRadius(20.0)",
		"BottomRightRadius(20.0)",
		"BottomLeftRadius(20.0)",
	]);
}

#[test]
fn a_disabled_button_in_a_group_keeps_its_corners_and_is_not_pressed() {
	let bytes = support::shown(|| {
		ConnectedButtonGroup::new()
			.button(ToggleButton::filled("a", "A", false))
			.button(ToggleButton::filled("b", "B", false).disabled(true))
			.button(ToggleButton::filled("c", "C", false))
	});
	let buttons = buttons(&bytes);
	assert_eq!(corners(&buttons[1].1), [
		"TopLeftRadius(8.0)",
		"TopRightRadius(8.0)",
		"BottomRightRadius(8.0)",
		"BottomLeftRadius(8.0)",
	]);
}

#[test]
fn a_group_s_buttons_are_2_dp_apart_in_boxes_48_dp_tall() {
	let frames = support::frames(
		&support::shown(|| {
			ConnectedButtonGroup::new()
				.button(ToggleButton::filled("a", "A", false))
				.button(ToggleButton::filled("b", "B", true))
		}),
		40.,
	);
	// The row, then each button's box, container, label and the label's text.
	assert_eq!(frames, [
		[0., 0., 146., 48.],
		[0., 0., 72., 48.],
		[0., 4., 72., 40.],
		[16., 10., 40., 20.],
		[0., 0., 40., 20.],
		[74., 0., 72., 48.],
		[0., 4., 72., 40.],
		[16., 10., 40., 20.],
		[0., 0., 40., 20.],
	]);
}

#[test]
fn the_app_s_style_sizes_the_row_and_each_button_s_box() {
	let bytes = support::shown(|| {
		ConnectedButtonGroup::new()
			.w(px(304.))
			.mt(px(10.))
			.buttons(["a", "b", "c"].map(|id| ToggleButton::tonal(id, id, false).flex_1()))
	});
	let frames = support::frames(&bytes, 40.);
	assert_eq!(frames[0], [0., 10., 304., 48.]);
	assert_eq!(
		[frames[1], frames[5], frames[9]],
		[[0., 0., 100., 48.], [102., 0., 100., 48.], [
			204., 0., 100., 48.
		]],
		"boxes that share the row are as wide as each other"
	);
	assert_eq!(frames[2], [0., 4., 100., 40.]);
}

#[test]
fn a_taller_button_leaves_the_others_at_the_top_of_the_row() {
	let bytes = support::shown(|| {
		ConnectedButtonGroup::new()
			.button(ToggleButton::filled("a", "A", false).min_h(px(64.)))
			.button(ToggleButton::filled("b", "B", false))
	});
	let frames = support::frames(&bytes, 40.);
	assert_eq!([frames[1], frames[5]], [[0., 0., 72., 64.], [
		74., 0., 72., 48.
	]]);
}

#[test]
fn a_group_of_extra_large_buttons_is_full_at_its_ends_and_rounds_as_little_where_they_meet() {
	let bytes = support::shown(|| {
		ConnectedButtonGroup::new().buttons(["Work", "Food"].map(|label| {
			ToggleButton::outlined(label, label, false)
				.button_size(ButtonSize::ExtraLarge)
				.on_change(|_, _, _| {})
		}))
	});
	let buttons = buttons(&bytes);
	let corners: Vec<Vec<&str>> = buttons.iter().map(|(_, props)| corners(props)).collect();
	assert_eq!(corners, [
		vec![
			"TopLeftRadius(68.0)",
			"TopRightRadius(8.0)",
			"BottomRightRadius(8.0)",
			"BottomLeftRadius(68.0)",
			"Pressed([TopRightRadius(4.0), BottomRightRadius(4.0)])",
		],
		vec![
			"TopLeftRadius(8.0)",
			"TopRightRadius(68.0)",
			"BottomRightRadius(68.0)",
			"BottomLeftRadius(8.0)",
			"Pressed([TopLeftRadius(4.0), BottomLeftRadius(4.0)])",
		],
	]);
}

#[test]
fn a_group_tells_its_buttons_checkboxes_radio_buttons_or_tabs_as_its_role_says() {
	use gpui_android_components::ToggleRole;
	use gpui_android_wire::Toggled;

	let cases = [
		(ToggleRole::Checkbox, Role::Checkbox, false),
		(ToggleRole::RadioButton, Role::RadioButton, true),
		(ToggleRole::Tab, Role::Tab, true),
	];
	for (toggle_role, role, exclusive) in cases {
		let bytes =
			support::shown(move || group(&["Light", "Dark", "System"], Some(1)).role(toggle_role));
		let props = support::props(&bytes);
		let mut buttons: Vec<_> = props
			.iter()
			.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(role))))
			.collect();
		buttons.sort_by_key(|(node, _)| **node);
		assert_eq!(buttons.len(), 3, "{toggle_role:?}");
		for (index, (_, props)) in buttons.into_iter().enumerate() {
			let checked = index == 1;
			let (told, not_told) = if exclusive {
				(
					Prop::Selected(Some(checked)),
					Prop::Checked(Some(Toggled::from(checked))),
				)
			} else {
				(
					Prop::Checked(Some(Toggled::from(checked))),
					Prop::Selected(Some(checked)),
				)
			};
			assert!(
				props.contains(&told),
				"{toggle_role:?}: {told:?} in {props:?}"
			);
			assert!(
				!props.contains(&not_told),
				"{toggle_role:?}: {not_told:?} in {props:?}"
			);
		}
		let groups = props
			.values()
			.filter(|props| props.contains(&Prop::SelectableGroup(true)))
			.count();
		assert_eq!(groups, usize::from(exclusive), "{toggle_role:?}");
	}
}
