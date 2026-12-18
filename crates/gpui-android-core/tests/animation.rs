//! An animation renders its element again for each frame the host draws, for the time of that
//! frame since the first frame after the render that showed it. The host is asked for each frame
//! in a batch, and tells of it once it has applied that batch.

mod batches;
mod support;

use std::mem;
use std::time::Duration;

use batches::batches;
use gpui::android::{AttachmentId, BatchSeq, Environment, HostEvent, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, Entity, Styled, Window, WindowOptions, div, px};

/// When the host draws the first frame that a test tells of.
const START: Duration = Duration::from_secs(100);

const SECOND: Duration = Duration::from_secs(1);

/// The op that asks the host for a frame, which names the root.
const ASK: &str = "RequestFrame { node: NodeId(0) }";

/// A box, node 1 under the root, that fades in over a second.
fn fading() -> AnyElement {
	div()
		.child(
			dot().with_animation("fade", Animation::new(SECOND), |dot, delta| {
				dot.opacity(delta)
			}),
		)
		.into_any_element()
}

/// The box fading in again and again.
fn pulsing() -> AnyElement {
	div()
		.child(
			dot().with_animation("fade", Animation::new(SECOND).repeat(), |dot, delta| {
				dot.opacity(delta)
			}),
		)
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

/// The box fading in to half over a second, and then the rest of the way over two seconds, slowly
/// at first.
fn fading_twice_unevenly() -> AnyElement {
	let animations = vec![
		Animation::new(SECOND),
		Animation::new(SECOND * 2).with_easing(gpui::quadratic),
	];
	div()
		.child(
			dot().with_animations("fade", animations, |dot, index, delta| {
				let before = if index == 0 { 0. } else { 0.5 };
				dot.opacity(before + delta / 2.)
			}),
		)
		.into_any_element()
}

/// The box fading in over a second, slowly at first.
fn fading_slowly_at_first() -> AnyElement {
	let animation = Animation::new(SECOND).with_easing(gpui::quadratic);
	div()
		.child(dot().with_animation("fade", animation, Styled::opacity))
		.into_any_element()
}

/// The box at half its opacity, which a map gives the element that an animation that changes
/// nothing renders.
fn mapped() -> AnyElement {
	div()
		.child(
			dot()
				.with_animation("still", Animation::new(SECOND), |dot, _| dot)
				.map_element(|dot| dot.opacity(0.5)),
		)
		.into_any_element()
}

fn empty() -> AnyElement {
	div().into_any_element()
}

fn dot() -> gpui::Div {
	div().size(px(10.))
}

/// Two boxes that fade in with one id.
fn twins() -> AnyElement {
	let fading = || dot().with_animation("fade", Animation::new(SECOND), Styled::opacity);
	div().child(fading()).child(fading()).into_any_element()
}

/// The box, and after it a box that fades in with another id.
fn fading_and_glowing() -> AnyElement {
	div()
		.child(dot().with_animation("fade", Animation::new(SECOND), Styled::opacity))
		.child(dot().with_animation("glow", Animation::new(SECOND), Styled::opacity))
		.into_any_element()
}

/// The box shown faded in at once.
fn at_once() -> AnyElement {
	div()
		.child(dot().with_animation("fade", Animation::new(Duration::ZERO), Styled::opacity))
		.into_any_element()
}

/// The box shown faded in at once, over and over.
fn at_once_repeatedly() -> AnyElement {
	let animation = Animation::new(Duration::ZERO).repeat();
	div()
		.child(dot().with_animation("fade", animation, Styled::opacity))
		.into_any_element()
}

/// The box in a row with the id `a`.
fn in_a() -> AnyElement {
	div()
		.child(div().id("a").child(fading()))
		.into_any_element()
}

/// The box in a row with the id `b`, and after it the one in `a`.
fn in_b_and_a() -> AnyElement {
	div()
		.child(div().id("b").child(fading()))
		.child(div().id("a").child(fading()))
		.into_any_element()
}

/// Reports the batch `seq` applied by the host of `attachment`.
fn applied(attachment: u32, seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(attachment),
		seq: BatchSeq(seq),
	}
}

fn opened(build: fn() -> AnyElement) -> (TestApp, Entity<support::Screen>) {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, build);
	app.take_batches();
	(app, screen)
}

#[test]
fn a_render_shows_an_animation_at_its_start_and_asks_the_host_for_a_frame() {
	let mut app = TestApp::new();
	support::open(&mut app, fading);
	let shown = batches(&mut app).concat();
	let faded_out = |op: &String| {
		op.starts_with("SetProps { node: NodeId(1),") && op.contains("Set(Opacity(0.0))")
	};
	assert!(
		shown.iter().any(faded_out),
		"the box is shown faded out: {shown:#?}"
	);
	assert_eq!(shown.last().map(String::as_str), Some(ASK), "{shown:#?}");
}

#[test]
fn each_frame_shows_the_animation_as_it_is_that_long_after_the_frame_it_started_at() {
	let (mut app, _screen) = opened(fading);

	app.frame(START);
	assert_eq!(
		batches(&mut app),
		[[ASK]],
		"the animation starts at the first frame, where it is as it was shown"
	);

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);

	app.frame(START + SECOND * 5 / 4);
	assert_eq!(
		batches(&mut app),
		[["SetProps { node: NodeId(1), props: [Reset(Opacity)] }"]],
		"the animation ends at its end and asks for no frame"
	);

	app.frame(START + SECOND * 6 / 4);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn an_animation_that_repeats_starts_again_where_it_ended() {
	let (mut app, _screen) = opened(pulsing);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND * 5 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);

	app.frame(START + SECOND * 10 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.5))] }",
		ASK
	]]);
}

#[test]
fn an_animation_that_repeats_is_at_its_end_at_the_frame_its_run_ends_at() {
	let (mut app, _screen) = opened(pulsing);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Opacity)] }",
		ASK
	]]);
}

#[test]
fn a_chain_of_animations_runs_each_from_the_frame_that_the_one_before_ended_at() {
	let (mut app, _screen) = opened(fading_twice);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 2);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);

	app.frame(START + SECOND * 5 / 4);
	assert_eq!(
		batches(&mut app),
		[[
			"SetProps { node: NodeId(1), props: [Set(Opacity(0.5))] }",
			ASK
		]],
		"the first animation is at its end at the frame that the second starts at"
	);

	app.frame(START + SECOND * 6 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.625))] }",
		ASK
	]]);

	app.frame(START + SECOND * 10 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Opacity)] }"
	]]);
}

#[test]
fn each_animation_of_a_chain_runs_for_its_own_duration_with_its_own_easing() {
	let (mut app, _screen) = opened(fading_twice_unevenly);
	app.frame(START);
	app.frame(START + SECOND * 5 / 4);
	app.take_batches();

	app.frame(START + SECOND * 9 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.625))] }",
		ASK
	]]);
}

#[test]
fn an_animation_s_easing_shapes_each_frame() {
	let (mut app, _screen) = opened(fading_slowly_at_first);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 2);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}

#[test]
fn an_easing_takes_an_animation_past_its_end() {
	let (mut app, _screen) = opened(|| {
		let animation = Animation::new(SECOND).with_easing(|delta| delta * 3.);
		div()
			.child(dot().with_animation("grow", animation, |dot, delta| dot.w(px(delta * 10.))))
			.into_any_element()
	});
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 2);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Width(Dp(15.0)))] }",
		ASK
	]]);
}

#[test]
fn synced_animations_are_in_phase_whenever_they_start() {
	fn pulsing(id: &'static str) -> impl IntoElement {
		dot().with_animation(id, Animation::new(SECOND).repeat_synced(), Styled::opacity)
	}
	let (mut app, screen) = opened(|| div().child(pulsing("first")).into_any_element());
	app.frame(START);
	app.frame(START + SECOND / 4);
	app.take_batches();
	support::show(&mut app, &screen, || {
		div()
			.child(pulsing("first"))
			.child(pulsing("second"))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), \
		 Set(Opacity(0.25))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
	]]);
	app.frame(START + SECOND / 2);
	app.take_batches();

	app.frame(START + SECOND * 3 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.75))] }",
		"SetProps { node: NodeId(2), props: [Set(Opacity(0.75))] }",
		ASK
	]]);
}

#[test]
fn a_chain_that_loses_the_animation_that_runs_goes_on_with_its_last() {
	let (mut app, screen) = opened(fading_twice);
	for frame in [START, START + SECOND * 5 / 4, START + SECOND * 6 / 4] {
		app.frame(frame);
	}
	support::show(&mut app, &screen, || {
		div()
			.child(dot().with_animations(
				"fade",
				vec![Animation::new(SECOND)],
				|dot, index, delta| {
					assert_eq!(index, 0, "the chain has one animation");
					dot.opacity(delta)
				},
			))
			.into_any_element()
	});
	app.take_batches();

	app.frame(START + SECOND * 7 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.5))] }",
		ASK
	]]);
}

#[test]
fn children_of_an_animation_are_those_of_its_element() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		dot()
			.with_animation("fade", Animation::new(SECOND), Styled::opacity)
			.child(div())
			.into_any_element()
	});
	let shown = batches(&mut app).concat();
	let children = "SetChildren { node: NodeId(0), children: [NodeId(1)] }";
	assert!(shown.iter().any(|op| op == children), "{shown:#?}");
}

#[test]
fn an_animation_renders_the_element_as_its_map_made_it() {
	let mut app = TestApp::new();
	support::open(&mut app, mapped);
	let shown = batches(&mut app).concat();
	assert!(
		shown.iter().any(|op| op.contains("Set(Opacity(0.5))")),
		"{shown:#?}"
	);
}

#[test]
fn each_easing_shapes_delta_as_its_name_says() {
	let bounced = gpui::bounce(gpui::linear);
	let breathing = gpui::pulsating_between(0.2, 0.8);
	for (easing, eased, expected) in [
		("quadratic(0.5)", gpui::quadratic(0.5), 0.25),
		("ease_in_out(0.25)", gpui::ease_in_out(0.25), 0.125),
		("ease_in_out(0.75)", gpui::ease_in_out(0.75), 0.875),
		(
			"ease_out_quint()(0.5)",
			gpui::ease_out_quint()(0.5),
			0.968_75,
		),
		("bounce(linear)(0.25)", bounced(0.25), 0.5),
		("bounce(linear)(0.75)", bounced(0.75), 0.5),
		("heartbeat(0.)", gpui::heartbeat(0.), 0.),
		("heartbeat(0.2)", gpui::heartbeat(0.2), 1.),
		("heartbeat(0.4)", gpui::heartbeat(0.4), 0.58),
		("pulsating_between(0.2, 0.8)(0.)", breathing(0.), 0.5),
		("pulsating_between(0.2, 0.8)(0.25)", breathing(0.25), 0.8),
	] {
		assert!(
			(eased - expected).abs() < 1e-4,
			"{easing} is {eased}, not {expected}"
		);
	}
}

#[test]
fn an_animation_that_a_render_shows_between_frames_starts_at_the_next_frame() {
	let (mut app, screen) = opened(empty);
	app.frame(START);
	app.take_batches();

	support::show(&mut app, &screen, fading);
	app.take_batches();
	app.frame(START + SECOND * 5);
	assert_eq!(
		batches(&mut app),
		[[ASK]],
		"the frame drawn before the render is not where the animation starts"
	);

	app.frame(START + SECOND * 21 / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}

#[test]
fn an_animation_that_a_render_after_one_for_a_frame_shows_starts_at_the_next_frame() {
	let (mut app, screen) = opened(in_a);
	app.frame(START);
	app.hold_acknowledgements();
	app.frame(START + SECOND / 4);
	support::show(&mut app, &screen, in_b_and_a);
	app.send(applied(1, 3));
	app.send(applied(1, 4));
	app.take_batches();

	app.frame(START + SECOND / 2);
	assert_eq!(
		batches(&mut app),
		[[
			"SetProps { node: NodeId(3), props: [Set(Opacity(0.5))] }",
			ASK
		]],
		"the box in `b` starts at this frame, not at the one the render before was for"
	);
}

#[test]
fn a_view_rendered_again_before_the_frame_it_asked_for_asks_the_host_once() {
	let (mut app, screen) = opened(fading);
	support::show(&mut app, &screen, fading);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn two_animations_with_one_id_in_elements_with_other_ids_keep_states_of_their_own() {
	let (mut app, screen) = opened(in_a);
	app.frame(START);
	app.frame(START + SECOND / 2);
	app.take_batches();

	support::show(&mut app, &screen, in_b_and_a);
	let shown = batches(&mut app).concat();
	assert!(
		shown.iter().any(|op| op.contains("Set(Opacity(0.0))")),
		"the box in `b` starts its animation: {shown:#?}"
	);

	app.frame(START + SECOND * 3 / 4);
	assert_eq!(
		batches(&mut app),
		[[
			"SetProps { node: NodeId(3), props: [Set(Opacity(0.75))] }",
			ASK
		]],
		"the box in `a` runs on from where it was, and the one in `b` starts at this frame"
	);
}

#[test]
fn animations_with_other_ids_in_the_same_elements_keep_states_of_their_own() {
	let (mut app, screen) = opened(fading);
	app.frame(START);
	app.frame(START + SECOND / 2);
	support::show(&mut app, &screen, fading_and_glowing);
	app.take_batches();

	app.frame(START + SECOND * 3 / 4);
	assert_eq!(
		batches(&mut app),
		[[
			"SetProps { node: NodeId(1), props: [Set(Opacity(0.75))] }",
			ASK
		]],
		"the box that fades runs on from where it was, and the one that glows starts at this frame"
	);
}

#[test]
fn an_animation_that_a_render_takes_away_starts_again_when_one_shows_it() {
	let (mut app, screen) = opened(fading);
	app.frame(START);
	app.frame(START + SECOND / 2);
	support::show(&mut app, &screen, empty);
	app.take_batches();

	support::show(&mut app, &screen, fading);
	let shown = batches(&mut app).concat();
	assert!(
		shown.iter().any(|op| op.contains("Set(Opacity(0.0))")),
		"{shown:#?}"
	);
}

#[test]
fn a_host_that_attaches_while_an_animation_runs_is_asked_for_a_frame_and_it_runs_on() {
	let (mut app, _screen) = opened(fading);
	app.frame(START);
	app.frame(START + SECOND / 4);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	let shown = batches(&mut app).concat();
	assert_eq!(shown.last().map(String::as_str), Some(ASK), "{shown:#?}");

	app.frame(START + SECOND / 2);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.5))] }",
		ASK
	]]);
}

#[test]
fn a_frame_that_a_host_no_longer_attached_tells_of_is_ignored() {
	let (mut app, _screen) = opened(fading);
	app.frame(START);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.take_batches();

	app.send(HostEvent::Frame {
		attachment: AttachmentId(1),
		time: START + SECOND / 2,
	});
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}

#[test]
fn animations_with_the_same_ids_share_their_state() {
	let (mut app, _screen) = opened(twins);
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.25))] }",
		"SetProps { node: NodeId(2), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}

#[test]
fn an_animation_of_no_duration_ends_at_its_first_frame() {
	let (mut app, _screen) = opened(at_once);
	app.frame(START);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Opacity)] }"
	]]);
}

#[test]
fn a_repeating_animation_of_no_duration_stands_at_the_end_of_its_first_run() {
	let (mut app, _screen) = opened(at_once_repeatedly);
	app.frame(START);
	assert_eq!(
		batches(&mut app),
		[["SetProps { node: NodeId(1), props: [Reset(Opacity)] }"]],
		"the box is faded in and the host is asked for no frame"
	);
}

#[test]
fn an_animation_that_the_render_for_a_host_that_attaches_shows_starts_at_the_next_frame() {
	let (mut app, screen) = opened(in_a);
	app.frame(START);
	app.hold_acknowledgements();
	app.frame(START + SECOND / 4);
	app.frame(START + SECOND / 2);
	support::show(&mut app, &screen, in_b_and_a);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.send(applied(2, 1));
	app.take_batches();

	app.frame(START + SECOND * 3 / 4);
	assert_eq!(
		batches(&mut app),
		[[
			"SetProps { node: NodeId(6), props: [Set(Opacity(0.75))] }",
			ASK
		]],
		"the box in `b` starts at this frame, not at the one drawn before the host attached"
	);
}

/// A view that shows a [`Fader`] in a row with an id, and asks for a frame in its first render.
struct Panel {
	asks: bool,
	fader: Entity<Fader>,
}

impl Render for Panel {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		if mem::take(&mut self.asks) {
			window.request_animation_frame();
		}
		div().child(div().id("panel").child(self.fader.clone()))
	}
}

/// A view that shows the box fading in.
struct Fader;

impl Render for Fader {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		fading()
	}
}

#[test]
fn an_animation_runs_on_when_its_view_is_rendered_without_the_view_it_is_in() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let fader = cx.new(|_| Fader);
		let panel = cx.new(|_| Panel { asks: true, fader });
		cx.open_window(WindowOptions::default(), |_, _| panel)
			.expect("the app has no window yet");
	});
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}

/// A view that shows the box fading in, and a [`Fader`] once it has one.
struct Pair {
	fader: Option<Entity<Fader>>,
}

impl Render for Pair {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child(fading()).children(self.fader.clone())
	}
}

#[test]
fn a_view_that_asks_while_the_host_has_a_frame_to_tell_of_waits_for_that_frame() {
	let mut app = TestApp::new();
	let pair = app.update(|cx| {
		let pair = cx.new(|_| Pair { fader: None });
		let root = pair.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		pair
	});
	app.frame(START);
	app.hold_acknowledgements();
	app.frame(START + SECOND / 4);
	app.update(|cx| {
		pair.update(cx, |pair, cx| {
			pair.fader = Some(cx.new(|_| Fader));
			cx.notify();
		});
	});
	app.take_batches();

	app.send(applied(1, 3));
	let shown = batches(&mut app).concat();
	assert!(
		!shown.iter().any(|op| op == ASK),
		"the host was asked for a frame already: {shown:#?}"
	);

	app.send(applied(1, 4));
	app.frame(START + SECOND / 2);
	app.send(applied(1, 5));
	app.frame(START + SECOND * 3 / 4);
	assert_eq!(
		batches(&mut app)
			.last()
			.expect("the frame renders both boxes"),
		&[
			"SetProps { node: NodeId(2), props: [Set(Opacity(0.75))] }",
			"SetProps { node: NodeId(4), props: [Set(Opacity(0.25))] }",
			ASK
		],
		"the box of the view that asked runs from the frame after"
	);
}

/// A view that asks for a frame when it is clicked, and counts its renders.
struct Asker {
	renders: u32,
}

impl Render for Asker {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div()
			.id("ask")
			.on_click(|_, window, _| window.request_animation_frame())
	}
}

#[test]
fn a_frame_asked_for_outside_a_render_renders_the_root_view_again() {
	let mut app = TestApp::new();
	let asker = app.update(|cx| {
		let asker = cx.new(|_| Asker { renders: 0 });
		let root = asker.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		asker
	});
	app.take_batches();

	app.click(NodeId(0));
	assert_eq!(batches(&mut app), [[ASK]]);

	app.frame(START);
	assert_eq!(app.update(|cx| asker.read(cx).renders), 2);
}

/// A view that holds another, and counts its renders.
struct Outer {
	renders: u32,
	inner: Entity<Inner>,
}

impl Render for Outer {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div().child(self.inner.clone())
	}
}

/// A view that asks for each frame, and counts its renders.
struct Inner {
	renders: u32,
}

impl Render for Inner {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		window.request_animation_frame();
		div()
	}
}

#[test]
fn a_frame_renders_again_only_the_views_that_asked_for_it() {
	let mut app = TestApp::new();
	let outer = app.update(|cx| {
		let inner = cx.new(|_| Inner { renders: 0 });
		let outer = cx.new(|_| Outer { renders: 0, inner });
		let root = outer.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		outer
	});
	app.frame(START);
	app.frame(START + SECOND / 60);
	let renders = app.update(|cx| {
		let outer = outer.read(cx);
		(outer.renders, outer.inner.read(cx).renders)
	});
	assert_eq!(renders, (1, 3));
}

/// A view that shows nothing.
struct Blank;

impl Render for Blank {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
	}
}

/// A view that shows a [`Blank`], and after it the box fading in.
struct AfterBlank {
	blank: Entity<Blank>,
}

impl Render for AfterBlank {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child(self.blank.clone()).child(fading())
	}
}

#[test]
fn an_animation_after_a_view_in_its_own_view_asks_for_its_own_view_s_frames() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let blank = cx.new(|_| Blank);
		let root = cx.new(|_| AfterBlank { blank });
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
	});
	app.frame(START);
	app.take_batches();

	app.frame(START + SECOND / 4);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Opacity(0.25))] }",
		ASK
	]]);
}
