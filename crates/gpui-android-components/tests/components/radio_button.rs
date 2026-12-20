//! A radio button draws its ring and dot with Compose's geometry in the theme's colors for its
//! state, moving its drawing to a new state with the theme's motion, in a box 48 dp square that the
//! app's style places. It tells accessibility services it is a radio button, its label and whether
//! it is selected, and tells the app when it is clicked, unless it is disabled. One that the app
//! does not listen to is only drawn.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{Role, TestApp};
use gpui::prelude::*;
use gpui::px;
use gpui_android_components::RadioButton;
use gpui_android_wire::{Command, Prop, Rgba};

use crate::support::{self, frames, shown};

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const ON_SURFACE_VARIANT: Rgba = Rgba(0x4945_4fff);
/// `OnSurface` at the 38% of a disabled radio button.
const DISABLED: Rgba = Rgba(0x1d1b_2061);

fn listened(selected: bool) -> RadioButton {
	RadioButton::new("small", "Small", selected).on_click(|_, _, _| {})
}

fn drawing(bytes: &[u8]) -> Vec<Command<'_>> {
	let nodes = support::props(bytes);
	let mut lists = nodes.values().flatten().filter_map(|prop| match prop {
		Prop::DisplayList(list) => Some(*list),
		_ => None,
	});
	let list = lists.next().expect("a node is a canvas");
	assert!(lists.next().is_none(), "one node is a canvas");
	list.commands().collect()
}

fn drawn(radio_button: fn() -> RadioButton) -> (Rgba, Rgba, f32) {
	let bytes = shown(radio_button);
	let commands = drawing(&bytes);
	let [Command::Quad(ring), Command::Quad(dot)] = commands[..] else {
		panic!("a radio button draws two quads: {commands:?}");
	};
	(ring.border_color, dot.background, dot.width)
}

#[test]
fn a_radio_button_draws_a_ring_20_dp_across_and_2_dp_wide_around_a_dot_10_dp_across() {
	let bytes = shown(|| listened(true));
	let commands: Vec<String> = drawing(&bytes)
		.iter()
		.map(|command| format!("{command:?}"))
		.collect();
	assert_eq!(commands, [
		"Quad(Quad { x: 0.0, y: 0.0, width: 20.0, height: 20.0, top_left_radius: 10.0, \
		 top_right_radius: 10.0, bottom_right_radius: 10.0, bottom_left_radius: 10.0, background: \
		 Rgba(0x00000000), border_top_width: 2.0, border_right_width: 2.0, border_bottom_width: \
		 2.0, border_left_width: 2.0, border_color: Rgba(0x6750a4ff) })",
		"Quad(Quad { x: 5.0, y: 5.0, width: 10.0, height: 10.0, top_left_radius: 5.0, \
		 top_right_radius: 5.0, bottom_right_radius: 5.0, bottom_left_radius: 5.0, background: \
		 Rgba(0x6750a4ff), border_top_width: 0.0, border_right_width: 0.0, border_bottom_width: \
		 0.0, border_left_width: 0.0, border_color: Rgba(0x00000000) })",
	]);
}

#[test]
fn a_radio_button_is_drawn_in_the_scheme_s_color_for_its_state_with_its_dot_if_selected() {
	assert_eq!(drawn(|| listened(true)), (PRIMARY, PRIMARY, 10.));
	assert_eq!(
		drawn(|| listened(false)),
		(ON_SURFACE_VARIANT, ON_SURFACE_VARIANT, 0.)
	);
	assert_eq!(
		drawn(|| listened(true).disabled(true)),
		(DISABLED, DISABLED, 10.)
	);
	assert_eq!(
		drawn(|| listened(false).disabled(true)),
		(DISABLED, DISABLED, 0.)
	);
}

#[test]
fn a_radio_button_springs_to_selected_and_to_unselected_with_the_theme_s_fast_spatial_motion() {
	let transitions = |radio_button: fn() -> RadioButton| {
		let bytes = shown(radio_button);
		let nodes = support::props(&bytes);
		nodes
			.values()
			.flatten()
			.filter_map(|prop| match prop {
				Prop::Transitions(transitions) => Some(format!("{transitions:?}")),
				_ => None,
			})
			.collect::<Vec<_>>()
	};
	let spring = |stiffness: &str, damping_ratio: &str| {
		format!(
			"[Transition {{ prop: DisplayList, timing: Timing {{ kind: Spring, duration: 0.0, x1: \
			 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: {stiffness}, damping_ratio: \
			 {damping_ratio}, delay: 0.0 }} }}]"
		)
	};
	assert_eq!(transitions(|| listened(false)), [spring("800.0", "0.6")]);
	assert_eq!(transitions(|| listened(true)), [spring("800.0", "0.6")]);
	assert_eq!(
		transitions(|| listened(true).disabled(true)),
		Vec::<String>::new()
	);
}

#[test]
fn a_radio_button_is_centered_in_a_box_48_dp_square_and_shows_a_ripple_in_a_circle_40_dp_across() {
	let bytes = shown(|| listened(false));
	assert_eq!(frames(&bytes, 0.), [
		[0., 0., 48., 48.],
		[4., 4., 40., 40.],
		[10., 10., 20., 20.],
	]);
	let (_, props) = support::with_role(&bytes, Role::RadioButton);
	for prop in [
		Prop::TopLeftRadius(20.),
		Prop::TouchTarget(48.),
		Prop::Ripple(Some(Rgba(0x1d1b_201a))),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
}

#[test]
fn the_app_s_style_places_and_sizes_the_box_and_the_radio_button_stays_in_its_middle() {
	let bytes = shown(|| listened(false).w(px(100.)).mt(px(8.)));
	assert_eq!(frames(&bytes, 0.), [
		[0., 8., 100., 48.],
		[30., 4., 40., 40.],
		[10., 10., 20., 20.],
	]);
}

#[test]
fn a_radio_button_is_told_a_radio_button_with_its_label_and_whether_it_is_selected() {
	let selected = |radio_button: fn() -> RadioButton| {
		let bytes = shown(radio_button);
		let (_, props) = support::with_role(&bytes, Role::RadioButton);
		assert!(props.contains(&Prop::AccessibilityLabel("Small")));
		assert!(
			!props.iter().any(|prop| matches!(prop, Prop::Checked(_))),
			"it is told selected, not checked"
		);
		props.iter().find_map(|prop| match prop {
			Prop::Selected(selected) => *selected,
			_ => None,
		})
	};
	assert_eq!(selected(|| listened(false)), Some(false));
	assert_eq!(selected(|| listened(true)), Some(true));
}

#[test]
fn a_click_on_a_radio_button_tells_the_app() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let counting = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let counting = Rc::clone(&counting);
		RadioButton::new("small", "Small", false)
			.on_click(move |_, _, _| counting.set(counting.get() + 1))
			.into_any_element()
	});
	let (node, _) = support::with_role(&support::batch(&mut app), Role::RadioButton);
	app.click(node);
	assert_eq!(clicks.get(), 1);
}

#[test]
fn a_disabled_radio_button_takes_no_touches_and_is_told_disabled() {
	let bytes = shown(|| listened(true).disabled(true));
	let (_, props) = support::with_role(&bytes, Role::RadioButton);
	assert!(props.contains(&Prop::Disabled(true)), "{props:?}");
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::Clickable(_) | Prop::Ripple(_))),
		"a disabled radio button is not pressed and takes no clicks: {props:?}"
	);
}

#[test]
fn a_radio_button_the_app_does_not_listen_to_is_only_drawn_with_2_dp_around_it_in_its_style() {
	let bytes = shown(|| RadioButton::new("small", "Small", true).mt(px(8.)));
	assert_eq!(frames(&bytes, 0.), [[0., 8., 24., 24.], [2., 2., 20., 20.]]);
	let nodes = support::props(&bytes);
	assert!(
		!nodes.values().flatten().any(|prop| matches!(
			prop,
			Prop::AccessibilityRole(_) | Prop::Clickable(_) | Prop::Ripple(_)
		)),
		"a radio button that is only drawn takes no touches and is told nothing: {nodes:?}"
	);
	let sized = shown(|| RadioButton::new("small", "Small", true).size(px(48.)));
	assert_eq!(frames(&sized, 0.), [[0., 0., 48., 48.], [
		14., 14., 20., 20.
	]]);
}
