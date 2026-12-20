//! An animation follows the animator duration scale that the host tells of: time passes for it at
//! the real rate divided by the scale, from the frame after the scale changes, and while the scale
//! is 0 it stands still at its end and asks for no frames.

mod batches;
mod support;

use std::time::Duration;

use batches::batches;
use gpui::android::{Environment, TestApp};
use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, Styled, div, px};

/// When the host draws the first frame that a test tells of.
const START: Duration = Duration::from_secs(100);

const SECOND: Duration = Duration::from_secs(1);

/// The op that asks the host for a frame, which names the root.
const ASK: &str = "RequestFrame { node: NodeId(0) }";

/// The op that shows the box faded in, at the end of its animation.
const FADED_IN: &str = "SetProps { node: NodeId(1), props: [Reset(Opacity)] }";

fn dot() -> gpui::Div {
	div().size(px(10.))
}

fn empty() -> AnyElement {
	div().into_any_element()
}

/// A box, node 1 under the root, that fades in over a second.
fn fading() -> AnyElement {
	div()
		.child(dot().with_animation("fade", Animation::new(SECOND), Styled::opacity))
		.into_any_element()
}

/// The box fading in again and again.
fn pulsing() -> AnyElement {
	let animation = Animation::new(SECOND).repeat();
	div()
		.child(dot().with_animation("fade", animation, Styled::opacity))
		.into_any_element()
}

/// The box fading in to half over a second, and then the rest of the way over another.
fn fading_twice() -> AnyElement {
	let animations = vec![Animation::new(SECOND), Animation::new(SECOND)];
	div()
		.child(
			dot().with_animations("fade", animations, |dot, index, delta| {
				let before = if index == 0 { 0. } else { 0.5 };
				dot.opacity(before + delta / 2.)
			}),
		)
		.into_any_element()
}

/// The box fading in to half again and again, before an animation that would fade it the rest of
/// the way.
fn pulsing_before_fading() -> AnyElement {
	let animations = vec![Animation::new(SECOND).repeat(), Animation::new(SECOND)];
	div()
		.child(
			dot().with_animations("fade", animations, |dot, index, delta| {
				let before = if index == 0 { 0. } else { 0.5 };
				dot.opacity(before + delta / 2.)
			}),
		)
		.into_any_element()
}

/// The box faded in by an animation of no duration that repeats, which stands at its end.
fn faded_in_at_once() -> AnyElement {
	let animation = Animation::new(Duration::ZERO).repeat();
	div()
		.child(dot().with_animation("fade", animation, Styled::opacity))
		.into_any_element()
}

/// A host's view with animations taking `scale` times as long as their own.
fn scaled(scale: f32) -> Environment {
	let mut environment = Environment::default();
	environment.animator_duration_scale = scale;
	environment
}

/// Opens a window that shows `build`'s tree while animations take `scale` times as long as their
/// own, and returns the ops of its first batches.
fn opened_at(scale: f32, build: fn() -> AnyElement) -> (TestApp, Vec<String>) {
	let mut app = TestApp::new();
	app.environment_changed(scaled(scale));
	support::open(&mut app, build);
	let shown = batches(&mut app).concat();
	(app, shown)
}

fn set_opacity(opacity: f32) -> String {
	format!("SetProps {{ node: NodeId(1), props: [Set(Opacity({opacity:?}))] }}")
}

#[test]
fn at_a_scale_of_2_an_animation_takes_twice_as_long() {
	let (mut app, _) = opened_at(2., fading);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 2);
	assert_eq!(batches(&mut app), [[set_opacity(0.25), ASK.to_owned()]]);

	app.frame(START + SECOND * 5 / 2);
	assert_eq!(batches(&mut app), [[FADED_IN]]);
}

#[test]
fn a_scale_near_0_moves_an_animation_past_its_end_at_the_next_frame() {
	let (mut app, _) = opened_at(f32::MIN_POSITIVE, fading);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 60);
	assert_eq!(batches(&mut app), [[FADED_IN]]);
}

#[test]
fn a_change_of_the_scale_times_the_animation_from_the_next_frame_on() {
	let (mut app, _) = opened_at(1., fading);
	app.frame(START);
	app.frame(START + SECOND / 4);
	app.take_batches();

	app.environment_changed(scaled(0.5));
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the render for the change shows the box where it was"
	);

	app.frame(START + SECOND / 2);
	assert_eq!(
		batches(&mut app),
		[[set_opacity(0.75), ASK.to_owned()]],
		"the quarter second before the change took a quarter, and the one after it a half"
	);
}

#[test]
fn at_a_scale_of_0_an_animation_is_shown_at_its_end_and_asks_for_no_frame() {
	let (mut app, shown) = opened_at(0., fading);
	assert!(
		!shown.iter().any(|op| op.contains("Opacity") || op == ASK),
		"the box is shown faded in, and no frame is asked for: {shown:#?}"
	);

	app.frame(START);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn at_a_scale_of_0_a_repeating_animation_that_a_render_shows_stands_at_the_end_of_its_first_run() {
	let mut app = TestApp::new();
	app.environment_changed(scaled(0.));
	let screen = support::open(&mut app, empty);
	app.frame(START);
	app.take_batches();

	support::show(&mut app, &screen, pulsing);
	let shown = batches(&mut app).concat();
	assert!(
		!shown.iter().any(|op| op.contains("Opacity") || op == ASK),
		"the box is shown faded in, and no frame is asked for: {shown:#?}"
	);

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn at_a_scale_of_0_a_chain_of_animations_is_at_the_end_of_the_last() {
	let (mut app, shown) = opened_at(0., fading_twice);
	assert!(
		!shown.iter().any(|op| op.contains("Opacity") || op == ASK),
		"the box is shown faded all the way in, and no frame is asked for: {shown:#?}"
	);

	app.frame(START);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn at_a_scale_of_0_a_chain_stands_at_the_end_of_the_run_of_a_repeating_animation_in_it() {
	let (_app, shown) = opened_at(0., pulsing_before_fading);
	let faded_in_to_half = |op: &String| {
		op.starts_with("SetProps { node: NodeId(1),") && op.contains("Set(Opacity(0.5))")
	};
	assert!(
		shown.iter().any(faded_in_to_half) && !shown.iter().any(|op| op == ASK),
		"the box is shown faded in to half, and no frame is asked for: {shown:#?}"
	);
}

#[test]
fn a_scale_of_0_in_the_middle_of_a_run_ends_the_animation_and_it_stays_ended() {
	let (mut app, _) = opened_at(1., fading);
	app.frame(START);
	app.frame(START + SECOND / 4);
	app.take_batches();

	app.environment_changed(scaled(0.));
	assert_eq!(batches(&mut app), [[FADED_IN]]);
	app.frame(START + SECOND / 2);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the animation asks for no frame"
	);

	app.environment_changed(scaled(1.));
	app.frame(START + SECOND * 3 / 4);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the animation stays at its end once the scale is above 0 again"
	);
}

#[test]
fn a_scale_of_0_stands_a_repeating_animation_at_the_end_of_its_run_until_the_scale_is_above_0() {
	let (mut app, _) = opened_at(1., pulsing);
	app.frame(START);
	app.frame(START + SECOND * 5 / 4);
	app.take_batches();

	app.environment_changed(scaled(0.));
	assert_eq!(batches(&mut app), [[FADED_IN]]);
	app.frame(START + SECOND * 6 / 4);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the animation asks for no frame"
	);

	app.environment_changed(scaled(1.));
	assert_eq!(
		batches(&mut app),
		[[set_opacity(0.), ASK.to_owned()]],
		"the next run waits for the next frame"
	);
	app.frame(START + SECOND * 7 / 4);
	app.take_batches();
	app.frame(START + SECOND * 8 / 4);
	assert_eq!(batches(&mut app), [[set_opacity(0.25), ASK.to_owned()]]);
}

#[test]
fn a_scale_of_0_in_the_middle_of_a_chain_ends_it_at_the_end_of_its_last_animation() {
	let (mut app, _) = opened_at(1., fading_twice);
	app.frame(START);
	app.frame(START + SECOND / 4);
	app.take_batches();

	app.environment_changed(scaled(0.));
	assert_eq!(batches(&mut app), [[FADED_IN]]);

	app.environment_changed(scaled(1.));
	app.frame(START + SECOND / 2);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the chain stays at its end once the scale is above 0 again"
	);
}

#[test]
fn a_repeating_animation_of_no_duration_stays_at_its_end_once_the_scale_is_above_0_again() {
	let (mut app, _) = opened_at(0., faded_in_at_once);
	app.frame(START);
	app.take_batches();

	app.environment_changed(scaled(1.));
	app.frame(START + SECOND);
	assert_eq!(
		batches(&mut app),
		Vec::<Vec<String>>::new(),
		"the box stays faded in, and no frame is asked for"
	);
}
