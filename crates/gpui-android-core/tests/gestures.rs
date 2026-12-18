//! A long press and a double tap run the listeners of their element alone, which is a click target
//! whether or not it has click listeners, and a long press on a click target that takes none runs
//! those of the nearest element around it that does. An element that takes only long presses is
//! told to the host as clickable only where its clicks reach a listener around it.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, ClickSource, DoubleTapEvent, GestureElement, HostEvent, LongPressEvent,
	NodeId, TestApp, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Entity, Pixels, Point, Window, WindowOptions, div, point, px,
};

/// The element around [`INNER`], which is the root.
const OUTER: NodeId = NodeId(0);
const INNER: NodeId = NodeId(1);

/// Renders whatever `build` returns and keeps what its listeners log.
struct Gestures {
	build: fn(&mut Context<Gestures>) -> AnyElement,
	log: Vec<(&'static str, Option<Point<Pixels>>)>,
}

impl Render for Gestures {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A click listener that logs `name`.
fn click(
	name: &'static str, cx: &Context<Gestures>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |gestures, _, _, _| gestures.log.push((name, None)))
}

/// A long press listener that logs `name` and where the long press was.
fn long_press(
	name: &'static str, cx: &Context<Gestures>,
) -> impl Fn(&LongPressEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |gestures, event: &LongPressEvent, _, _| {
		gestures.log.push((name, event.position));
	})
}

/// A double tap listener that logs `name` and where the double tap was.
fn double_tap(
	name: &'static str, cx: &Context<Gestures>,
) -> impl Fn(&DoubleTapEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |gestures, event: &DoubleTapEvent, _, _| {
		gestures.log.push((name, Some(event.position)));
	})
}

/// An element in another, each of which takes clicks, long presses and double taps.
fn nested(cx: &mut Context<Gestures>) -> AnyElement {
	let inner = div()
		.id("inner")
		.on_click(click("inner click", cx))
		.on_long_press(long_press("inner long press", cx))
		.on_double_tap(double_tap("inner double tap", cx));
	div()
		.id("outer")
		.on_click(click("outer click", cx))
		.on_long_press(long_press("outer long press", cx))
		.on_double_tap(double_tap("outer double tap", cx))
		.child(inner)
		.into_any_element()
}

/// An element that takes only a double tap, in one that takes a click and a long press.
fn double_tap_in_clickable(cx: &mut Context<Gestures>) -> AnyElement {
	div()
		.id("outer")
		.on_click(click("outer click", cx))
		.on_long_press(long_press("outer long press", cx))
		.child(div().on_double_tap(double_tap("inner double tap", cx)))
		.into_any_element()
}

/// An element that takes long presses, with a button in it, one in an element that occludes and
/// one in an overlay, each of which takes only clicks.
fn buttons_in_long_pressable(cx: &mut Context<Gestures>) -> AnyElement {
	div()
		.id("outer")
		.on_long_press(long_press("outer long press", cx))
		.child(div().id("button").on_click(click("button click", cx)))
		.child(
			div()
				.id("scrim")
				.occlude()
				.on_click(click("scrim click", cx))
				.child(div().id("occluded").on_click(click("occluded click", cx))),
		)
		.child(overlay().child(div().id("overlaid").on_click(click("overlaid click", cx))))
		.into_any_element()
}

/// Elements that take only long presses: one alone, one in an element that takes clicks, and one
/// in an overlay in that element.
fn holdables(cx: &mut Context<Gestures>) -> AnyElement {
	div()
		.child(div().id("alone").on_long_press(long_press("alone", cx)))
		.child(
			div()
				.id("card")
				.on_click(click("card click", cx))
				.child(div().id("in card").on_long_press(long_press("in card", cx)))
				.child(
					overlay().child(
						div()
							.id("overlaid")
							.on_long_press(long_press("overlaid", cx)),
					),
				),
		)
		.into_any_element()
}

/// An element with two listeners of each, the first of which stops the propagation.
fn stopped(cx: &mut Context<Gestures>) -> AnyElement {
	div()
		.on_long_press(|_, _, cx| cx.stop_propagation())
		.on_long_press(long_press("long press", cx))
		.on_double_tap(|_, _, cx| cx.stop_propagation())
		.on_double_tap(double_tap("double tap", cx))
		.into_any_element()
}

fn open(app: &mut TestApp, build: fn(&mut Context<Gestures>) -> AnyElement) -> Entity<Gestures> {
	app.update(|cx| {
		let gestures = cx.new(|_| Gestures {
			build,
			log: Vec::new(),
		});
		let root = gestures.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		gestures
	})
}

/// What the listeners logged since the last call.
fn logged(
	app: &mut TestApp, gestures: &Entity<Gestures>,
) -> Vec<(&'static str, Option<Point<Pixels>>)> {
	app.update(|cx| gestures.update(cx, |gestures, _| mem::take(&mut gestures.log)))
}

#[test]
fn a_long_press_and_a_double_tap_run_the_listeners_of_their_element_alone_with_where_they_were() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, nested);
	let at = Some(point(px(20.), px(30.)));

	app.long_press(INNER, 20., 30.);
	assert_eq!(logged(&mut app, &gestures), [("inner long press", at)]);
	app.double_tap(INNER, 20., 30.);
	assert_eq!(logged(&mut app, &gestures), [("inner double tap", at)]);
	app.long_press(OUTER, 20., 30.);
	assert_eq!(logged(&mut app, &gestures), [("outer long press", at)]);
	app.double_tap(OUTER, 20., 30.);
	assert_eq!(logged(&mut app, &gestures), [("outer double tap", at)]);
	app.click(INNER);
	assert_eq!(logged(&mut app, &gestures), [
		("inner click", None),
		("outer click", None)
	]);
}

#[test]
fn a_long_press_that_no_finger_made_is_at_no_point() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, nested);
	for source in [ClickSource::Keyboard, ClickSource::Accessibility] {
		app.send(HostEvent::LongPress {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: INNER,
			source,
			x: 20.,
			y: 30.,
		});
		assert_eq!(logged(&mut app, &gestures), [("inner long press", None)]);
	}
}

#[test]
fn an_element_with_only_a_double_tap_is_a_click_target_whose_clicks_go_to_the_elements_around_it() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, double_tap_in_clickable);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Clickable(true)), Set(LongPressable(true))] }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Set(LongPressable(true)), Set(DoubleTappable(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click(INNER);
	assert_eq!(logged(&mut app, &gestures), [("outer click", None)]);
}

#[test]
fn a_listener_that_stops_the_propagation_is_the_last_to_run() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, stopped);
	app.long_press(OUTER, 0., 0.);
	app.double_tap(OUTER, 0., 0.);
	assert_eq!(logged(&mut app, &gestures), []);
}

#[test]
fn a_long_press_on_a_button_that_takes_none_goes_to_the_element_around_it_that_does() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, buttons_in_long_pressable);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Focusable(true)), Set(LongPressable(true))] }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Set(LongPressable(true))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true)), Set(Occlude(true))] }",
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Clickable(true))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"Create { node: NodeId(4), kind: Overlay }",
		"SetProps { node: NodeId(4), props: [Set(OverlayOrder(1))] }",
		"Create { node: NodeId(5), kind: Container }",
		"SetProps { node: NodeId(5), props: [Set(Clickable(true))] }",
		"SetChildren { node: NodeId(4), children: [NodeId(5)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2), NodeId(4)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	let button = NodeId(1);
	app.long_press(button, 20., 30.);
	assert_eq!(logged(&mut app, &gestures), [(
		"outer long press",
		Some(point(px(20.), px(30.)))
	)]);
	app.click(button);
	assert_eq!(logged(&mut app, &gestures), [("button click", None)]);
}

/// An element that takes long presses once `long_press` is set, around a view of a button.
struct Toggled {
	long_press: bool,
	button: Entity<Button>,
}

struct Button;

impl Render for Button {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().id("button").on_click(|_, _, _| {})
	}
}

impl Render for Toggled {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("outer")
			.when(self.long_press, |outer| outer.on_long_press(|_, _, _| {}))
			.child(self.button.clone())
	}
}

#[test]
fn a_button_in_a_view_that_is_kept_takes_long_presses_once_an_element_around_it_does() {
	let mut app = TestApp::new();
	let toggled = app.update(|cx| {
		let button = cx.new(|_| Button);
		let toggled = cx.new(|_| Toggled {
			long_press: false,
			button,
		});
		let root = toggled.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		toggled
	});
	batches(&mut app);

	app.update(|cx| {
		toggled.update(cx, |toggled, cx| {
			toggled.long_press = true;
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(Focusable(true)), Set(LongPressable(true))] }",
		"SetProps { node: NodeId(1), props: [Set(LongPressable(true))] }",
	]]);
}

#[test]
fn an_element_that_takes_only_long_presses_is_clickable_only_where_its_clicks_reach_a_listener() {
	let mut app = TestApp::new();
	let gestures = open(&mut app, holdables);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Focusable(true)), Set(LongPressable(true))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true))] }",
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Clickable(true)), Set(LongPressable(true))] }",
		"Create { node: NodeId(4), kind: Overlay }",
		"SetProps { node: NodeId(4), props: [Set(OverlayOrder(1))] }",
		"Create { node: NodeId(5), kind: Container }",
		"SetProps { node: NodeId(5), props: [Set(Focusable(true)), Set(LongPressable(true))] }",
		"SetChildren { node: NodeId(4), children: [NodeId(5)] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3), NodeId(4)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click(NodeId(3));
	app.long_press(NodeId(1), 0., 0.);
	assert_eq!(logged(&mut app, &gestures), [
		("card click", None),
		("alone", Some(point(px(0.), px(0.))))
	]);
}

/// An element that takes clicks once `click` is set, around a view of an element that takes only
/// long presses.
struct Card {
	click: bool,
	holdable: Entity<Holdable>,
}

struct Holdable;

impl Render for Holdable {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().id("holdable").on_long_press(|_, _, _| {})
	}
}

impl Render for Card {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("card")
			.when(self.click, |card| card.on_click(|_, _, _| {}))
			.child(self.holdable.clone())
	}
}

#[test]
fn an_element_that_takes_only_long_presses_in_a_kept_view_is_clickable_once_one_around_takes_clicks()
 {
	let mut app = TestApp::new();
	let card = app.update(|cx| {
		let holdable = cx.new(|_| Holdable);
		let card = cx.new(|_| Card {
			click: false,
			holdable,
		});
		let root = card.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		card
	});
	batches(&mut app);

	app.update(|cx| {
		card.update(cx, |card, cx| {
			card.click = true;
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(Clickable(true))] }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Reset(Focusable)] }",
	]]);
}
