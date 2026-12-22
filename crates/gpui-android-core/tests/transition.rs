//! A transition reaches the host as a prop of its element's node that lists each prop it moves,
//! with its timing, and the host does the moving.

mod batches;
mod support;

use std::time::Duration;

use gpui::android::{Animated, CubicBezier, StyledExt, TestApp, Timing, TransitionElement};
use gpui::prelude::*;
use gpui::{AnyElement, canvas, div, px, rgb};

#[test]
fn an_element_sends_a_transition_for_each_prop_it_moves_and_the_last_one_given_wins() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.transition(Animated::Scale, Timing::spring(400., 0.5))
			.transition(
				Animated::Opacity,
				Timing::tween(Duration::from_millis(200), CubicBezier::EASE),
			)
			.transition(
				Animated::Opacity,
				Timing::tween(Duration::from_millis(300), CubicBezier::LINEAR),
			)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Transitions([\
		 Transition { prop: Opacity, timing: Timing { kind: Tween, duration: 300.0, x1: 0.0, \
		 y1: 0.0, x2: 1.0, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }, \
		 Transition { prop: ScaleX, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, \
		 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } }, \
		 Transition { prop: ScaleY, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, \
		 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } }]))] }",
		"SetRoot { node: NodeId(0) }",
	]);

	// The same transitions given in another order are the same prop.
	support::show(&mut app, &screen, || {
		div()
			.transition(
				Animated::Opacity,
				Timing::tween(Duration::from_millis(300), CubicBezier::LINEAR),
			)
			.transition(Animated::Scale, Timing::spring(400., 0.5))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), Vec::<String>::new());

	support::show(&mut app, &screen, || div().into_any_element());
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Transitions)] }"
	]);
}

/// Each kind of transition that a div can have, with a stiffness of its own and the props it moves.
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
const KINDS: [(Animated, f32, &[&str]); 13] = [
	(Animated::Opacity, 100., &["Opacity"]),
	(Animated::Translate, 200., &["TranslateX", "TranslateY"]),
	(Animated::Scale, 300., &["ScaleX", "ScaleY"]),
	(Animated::Rotation, 400., &["Rotation"]),
	(Animated::Background, 500., &["Background"]),
	(Animated::BorderColor, 600., &["BorderColor"]),
	(Animated::CornerRadii, 700., &[
		"TopLeftRadius",
		"TopRightRadius",
		"BottomRightRadius",
		"BottomLeftRadius",
	]),
	(Animated::Size, 800., &["Width", "Height"]),
	(Animated::Padding, 900., &[
		"PaddingTop",
		"PaddingRight",
		"PaddingBottom",
		"PaddingLeft",
	]),
	(Animated::Margin, 1000., &[
		"MarginTop",
		"MarginRight",
		"MarginBottom",
		"MarginLeft",
	]),
	(Animated::Gap, 1100., &["ColumnGap", "RowGap"]),
	(Animated::BorderWidths, 1200., &[
		"BorderTopWidth",
		"BorderRightWidth",
		"BorderBottomWidth",
		"BorderLeftWidth",
	]),
	(Animated::BorderGap, 1300., &[
		"BorderGapStart",
		"BorderGapLength",
	]),
];

#[test]
fn each_kind_of_transition_moves_the_props_of_its_own() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		KINDS
			.iter()
			.fold(div(), |div, &(kind, stiffness, _)| {
				div.transition(kind, Timing::spring(stiffness, 0.5))
			})
			.into_any_element()
	});
	let sent = batches::batches(&mut app).concat();
	let transitions = sent
		.iter()
		.find(|op| op.contains("Set(Transitions("))
		.expect("the div sends its transitions");
	let mut moved: Vec<(String, String)> = transitions
		.split("Transition { prop: ")
		.skip(1)
		.map(|transition| {
			let (prop, timing) = transition
				.split_once(',')
				.expect("a transition names its prop and then its timing");
			let stiffness = timing
				.split("stiffness: ")
				.nth(1)
				.and_then(|rest| rest.split(',').next())
				.expect("a spring's timing has a stiffness");
			(prop.to_owned(), stiffness.to_owned())
		})
		.collect();
	moved.sort();
	let mut expected: Vec<(String, String)> = KINDS
		.iter()
		.flat_map(|&(_, stiffness, props)| {
			props
				.iter()
				.map(move |prop| ((*prop).to_owned(), format!("{stiffness:?}")))
		})
		.collect();
	expected.sort();
	assert_eq!(moved, expected);
}

#[test]
fn each_named_easing_reaches_the_host_with_the_control_points_of_css_s() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		let tween = |easing| Timing::tween(Duration::from_millis(300), easing);
		div()
			.transition(Animated::Opacity, tween(CubicBezier::EASE))
			.transition(Animated::Rotation, tween(CubicBezier::EASE_IN))
			.transition(Animated::Background, tween(CubicBezier::EASE_OUT))
			.transition(Animated::BorderColor, tween(CubicBezier::EASE_IN_OUT))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Transitions([\
		 Transition { prop: Opacity, timing: Timing { kind: Tween, duration: 300.0, x1: 0.25, \
		 y1: 0.1, x2: 0.25, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }, \
		 Transition { prop: Rotation, timing: Timing { kind: Tween, duration: 300.0, x1: 0.42, \
		 y1: 0.0, x2: 1.0, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }, \
		 Transition { prop: Background, timing: Timing { kind: Tween, duration: 300.0, x1: 0.0, \
		 y1: 0.0, x2: 0.58, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }, \
		 Transition { prop: BorderColor, timing: Timing { kind: Tween, duration: 300.0, x1: 0.42, \
		 y1: 0.0, x2: 0.58, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }]))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_delayed_timing_reaches_the_host_with_the_last_delay_it_was_given_in_milliseconds() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		let delay = Duration::from_millis(120);
		let tween = Timing::tween(Duration::from_millis(300), CubicBezier::EASE);
		div()
			.transition(Animated::Opacity, Timing::spring(400., 1.).delayed(delay))
			.transition(
				Animated::Rotation,
				tween.delayed(Duration::from_secs(1)).delayed(delay),
			)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Transitions([\
		 Transition { prop: Opacity, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, \
		 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 1.0, delay: 120.0 } }, \
		 Transition { prop: Rotation, timing: Timing { kind: Tween, duration: 300.0, x1: 0.25, \
		 y1: 0.1, x2: 0.25, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 120.0 } }]))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn an_active_style_sends_what_the_props_a_transition_can_move_show_pressed_where_it_is_new() {
	fn card(opacity: f32) -> AnyElement {
		div()
			.id("card")
			.bg(rgb(0x58_65f2))
			.opacity(opacity)
			.active(|style| {
				style
					.bg(rgb(0x58_65f2))
					.opacity(1.)
					.scale(0.9)
					.p_4()
					.flex_col()
			})
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = support::open(&mut app, || card(0.5));
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Background(Rgba(0x5865f2ff))), \
		 Set(Clickable(true)), Set(Opacity(0.5)), \
		 Set(Pressed([PaddingTop(Dp(16.0)), PaddingRight(Dp(16.0)), PaddingBottom(Dp(16.0)), \
		 PaddingLeft(Dp(16.0)), Opacity(1.0), ScaleX(0.9), ScaleY(0.9)]))] }",
		"SetRoot { node: NodeId(0) }",
	]);

	support::show(&mut app, &screen, || card(1.));
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Opacity), \
		 Set(Pressed([PaddingTop(Dp(16.0)), PaddingRight(Dp(16.0)), PaddingBottom(Dp(16.0)), \
		 PaddingLeft(Dp(16.0)), ScaleX(0.9), ScaleY(0.9)]))] }"
	]);
}

#[test]
fn an_active_style_sends_the_border_widths_it_shows_pressed_of_either_kind_of_border() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.child(div().id("taking").border_1().active(Styled::border_4))
			.child(
				div()
					.id("overlaid")
					.border_1()
					.border_overlay()
					.active(Styled::border_4),
			)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Set(BorderTopWidth(1.0)), \
		 Set(BorderRightWidth(1.0)), Set(BorderBottomWidth(1.0)), Set(BorderLeftWidth(1.0)), \
		 Set(Pressed([BorderTopWidth(4.0), BorderRightWidth(4.0), BorderBottomWidth(4.0), \
		 BorderLeftWidth(4.0)]))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true)), Set(BorderTopWidth(1.0)), \
		 Set(BorderRightWidth(1.0)), Set(BorderBottomWidth(1.0)), Set(BorderLeftWidth(1.0)), \
		 Set(Pressed([BorderTopWidth(4.0), BorderRightWidth(4.0), BorderBottomWidth(4.0), \
		 BorderLeftWidth(4.0)])), Set(BorderOverlay(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_canvas_sends_a_transition_of_its_drawing() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		canvas(|_, _, _| (), |_, (), _, _| {})
			.size(px(10.))
			.transition(Animated::Drawing, Timing::spring(400., 0.5))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Canvas }",
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), \
		 Set(Transitions([Transition { prop: DisplayList, timing: Timing { kind: Spring, \
		 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, \
		 damping_ratio: 0.5, delay: 0.0 } }])), \
		 Set(DisplayList(DisplayList { width: 10.0, height: 10.0, commands: [] }))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
#[should_panic(expected = "a spring's damping ratio is a finite number above 0")]
fn a_spring_with_no_damping_is_refused() {
	let _ = Timing::spring(400., 0.);
}

#[test]
#[should_panic(expected = "each x of an easing curve is from 0 to 1")]
fn an_easing_curve_that_goes_back_in_time_is_refused() {
	let _ = CubicBezier::new(0.5, 0., 1.5, 1.);
}

#[test]
#[should_panic(expected = "a spring's damping ratio is a finite number above 0")]
fn a_spring_of_endless_damping_is_refused() {
	let _ = Timing::spring(400., f32::INFINITY);
}

#[test]
#[should_panic(expected = "a spring's stiffness is a finite number above 0")]
fn a_spring_of_no_stiffness_is_refused() {
	let _ = Timing::spring(0., 0.5);
}

#[test]
#[should_panic(expected = "a spring's stiffness is a finite number above 0")]
fn a_spring_of_endless_stiffness_is_refused() {
	let _ = Timing::spring(f32::INFINITY, 0.5);
}

#[test]
#[should_panic(expected = "each x of an easing curve is from 0 to 1")]
fn an_easing_curve_whose_first_x_is_below_0_is_refused() {
	let _ = CubicBezier::new(-0.5, 0., 0.5, 1.);
}

#[test]
#[should_panic(expected = "each x of an easing curve is from 0 to 1")]
fn an_easing_curve_whose_first_x_is_above_1_is_refused() {
	let _ = CubicBezier::new(1.5, 0., 0.5, 1.);
}

#[test]
#[should_panic(expected = "each x of an easing curve is from 0 to 1")]
fn an_easing_curve_whose_second_x_is_below_0_is_refused() {
	let _ = CubicBezier::new(0.5, 0., -0.5, 1.);
}

#[test]
#[should_panic(expected = "each y of an easing curve is a finite number")]
fn an_easing_curve_whose_first_y_is_not_finite_is_refused() {
	let _ = CubicBezier::new(0.5, f32::INFINITY, 0.5, 1.);
}

#[test]
#[should_panic(expected = "each y of an easing curve is a finite number")]
fn an_easing_curve_whose_second_y_is_not_finite_is_refused() {
	let _ = CubicBezier::new(0.5, 0., 0.5, f32::NAN);
}
