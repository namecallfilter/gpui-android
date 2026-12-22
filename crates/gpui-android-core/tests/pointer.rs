//! The first finger of a touch is the mouse: what it does runs the mouse listeners of the views
//! the host had when it did it.

mod batches;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{mem, thread};

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Host, HostEvent, NodeId, PointerPhase, TestApp, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
	MouseUpEvent, Window, WindowOptions, div, point, px,
};

/// Renders whatever `build` returns and keeps what its listeners log.
struct Touches {
	build: fn(&mut Context<Touches>) -> AnyElement,
	log: Vec<String>,
}

impl Render for Touches {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A listener for any event that logs `entry`.
fn log<E>(
	entry: &'static str, cx: &Context<Touches>,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	cx.listener(move |touches, _, _, _| touches.log.push(entry.to_owned()))
}

/// A listener for any event that logs `entry` and stops the event's propagation.
fn stop<E>(
	entry: &'static str, cx: &Context<Touches>,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	cx.listener(move |touches, _, _, cx| {
		touches.log.push(entry.to_owned());
		cx.stop_propagation();
	})
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Touches>) -> AnyElement) -> Entity<Touches> {
	let touches = app.update(|cx| {
		let touches = cx.new(|_| Touches {
			build,
			log: Vec::new(),
		});
		let root = touches.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		touches
	});
	app.take_batches();
	touches
}

/// Makes `touches` show `build`'s tree from the next render on.
fn show(
	app: &mut TestApp, touches: &Entity<Touches>, build: fn(&mut Context<Touches>) -> AnyElement,
) {
	app.update(|cx| {
		touches.update(cx, |touches, cx| {
			touches.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, touches: &Entity<Touches>) -> Vec<String> {
	app.update(|cx| touches.update(cx, |touches, _| mem::take(&mut touches.log)))
}

/// A card that is node 1 with a pad in it that is node 2, and a bar beside the card that is
/// node 3. Each logs every mouse event it is given.
fn pad_in_a_card_and_a_bar(cx: &mut Context<Touches>) -> AnyElement {
	let pad = div()
		.on_mouse_down(MouseButton::Left, log("pad down", cx))
		.on_mouse_move(log("pad move", cx))
		.on_mouse_up(MouseButton::Left, log("pad up", cx))
		.on_mouse_up_out(MouseButton::Left, log("pad up out", cx));
	let card = div()
		.on_mouse_down(MouseButton::Left, log("card down", cx))
		.on_mouse_move(log("card move", cx))
		.on_mouse_up(MouseButton::Left, log("card up", cx))
		.on_mouse_up_out(MouseButton::Left, log("card up out", cx))
		.child(pad);
	let bar = div()
		.on_mouse_up(MouseButton::Left, log("bar up", cx))
		.on_mouse_up_out(MouseButton::Left, log("bar up out", cx));
	div().child(card).child(bar).into_any_element()
}

const CARD: NodeId = NodeId(1);
const PAD: NodeId = NodeId(2);

#[test]
fn an_element_tells_the_host_which_events_of_a_pointer_its_listeners_are_for() {
	fn with_a_down_listener(cx: &mut Context<Touches>) -> AnyElement {
		div()
			.on_mouse_down(MouseButton::Left, log("down", cx))
			.into_any_element()
	}
	fn with_a_move_listener(cx: &mut Context<Touches>) -> AnyElement {
		div().on_mouse_move(log("move", cx)).into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, |_| div().into_any_element());

	show(&mut app, &touches, with_a_down_listener);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(PointerEvents(Edges))] }"
	]]);

	show(&mut app, &touches, with_a_move_listener);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(PointerEvents(All))] }"
	]]);

	show(&mut app, &touches, |_| div().into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(PointerEvents)] }"
	]]);
}

#[test]
fn a_finger_that_goes_down_and_moves_reaches_the_element_under_it_and_then_those_around_it() {
	let mut app = TestApp::new();
	let touches = open(&mut app, pad_in_a_card_and_a_bar);

	app.pointer(Some(PAD), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["pad down", "card down"]);

	app.pointer(Some(PAD), PointerPhase::Move, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["pad move", "card move"]);

	app.pointer(Some(CARD), PointerPhase::Move, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["card move"]);
}

#[test]
fn a_finger_that_lifts_is_up_over_the_elements_under_it_and_up_outside_of_the_others() {
	let mut app = TestApp::new();
	let touches = open(&mut app, pad_in_a_card_and_a_bar);

	app.pointer(Some(PAD), PointerPhase::Up, 0., 0.);
	assert_eq!(logged(&mut app, &touches), [
		"bar up out",
		"pad up",
		"card up"
	]);

	app.pointer(Some(CARD), PointerPhase::Up, 0., 0.);
	assert_eq!(logged(&mut app, &touches), [
		"pad up out",
		"bar up out",
		"card up"
	]);
}

#[test]
fn a_finger_that_lifts_in_an_overlay_is_up_outside_of_the_element_it_is_declared_in() {
	fn card_with_an_overlay(cx: &mut Context<Touches>) -> AnyElement {
		let pad = div().on_mouse_up(MouseButton::Left, log("pad up", cx));
		div()
			.on_mouse_up(MouseButton::Left, log("card up", cx))
			.on_mouse_up_out(MouseButton::Left, log("card up out", cx))
			.child(overlay().child(pad))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, card_with_an_overlay);

	app.pointer(Some(NodeId(2)), PointerPhase::Up, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["card up out", "pad up"]);
}

#[test]
fn a_finger_over_an_element_that_occludes_is_over_none_of_the_elements_around_it() {
	fn pad_in_an_occluding_panel_in_a_card(cx: &mut Context<Touches>) -> AnyElement {
		let pad = div()
			.on_mouse_down(MouseButton::Left, log("pad down", cx))
			.on_mouse_up(MouseButton::Left, log("pad up", cx));
		div()
			.on_mouse_down(MouseButton::Left, log("card down", cx))
			.on_mouse_up(MouseButton::Left, log("card up", cx))
			.on_mouse_up_out(MouseButton::Left, log("card up out", cx))
			.child(div().occlude().child(pad))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, pad_in_an_occluding_panel_in_a_card);

	app.pointer(Some(NodeId(2)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["pad down"]);

	app.pointer(Some(NodeId(2)), PointerPhase::Up, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["card up out", "pad up"]);
}

/// A menu that is node 1 with an item in it that is node 2, and a field beside the menu that is
/// node 3.
fn menu_and_a_field(cx: &mut Context<Touches>) -> AnyElement {
	let item = div().on_mouse_down(MouseButton::Left, log("item down", cx));
	let menu = div()
		.on_mouse_down(MouseButton::Left, log("menu down", cx))
		.on_mouse_down_out(log("menu down out", cx))
		.child(item);
	let field = div()
		.on_mouse_down(MouseButton::Left, log("field down", cx))
		.on_mouse_down_out(log("field down out", cx));
	div().child(menu).child(field).into_any_element()
}

#[test]
fn a_finger_that_goes_down_is_first_down_outside_of_the_elements_it_is_not_in() {
	let mut app = TestApp::new();
	let touches = open(&mut app, menu_and_a_field);

	app.pointer(Some(NodeId(3)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["menu down out", "field down"]);

	app.pointer(Some(NodeId(2)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), [
		"field down out",
		"item down",
		"menu down"
	]);

	app.pointer(None, PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), [
		"menu down out",
		"field down out"
	]);

	app.pointer(None, PointerPhase::Up, 0., 0.);
	assert_eq!(logged(&mut app, &touches), [""; 0]);
}

#[test]
fn a_finger_that_goes_down_on_something_over_an_element_is_not_outside_of_the_element() {
	let mut app = TestApp::new();
	let touches = open(&mut app, menu_and_a_field);

	app.send(HostEvent::Pointer {
		attachment: AttachmentId(1),
		seq: BatchSeq(1),
		node: Some(NodeId(3)),
		phase: PointerPhase::Down,
		under: vec![NodeId(1), NodeId(3)],
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(&mut app, &touches), ["field down"]);
}

#[test]
fn a_mouse_down_outside_that_stops_the_propagation_reaches_no_other_listener() {
	let mut app = TestApp::new();
	let touches = open(&mut app, |cx| {
		let menu = div().on_mouse_down_out(stop("menu down out", cx));
		let field = div()
			.on_mouse_down(MouseButton::Left, log("field down", cx))
			.child("Name");
		div().child(menu).child(field).into_any_element()
	});

	app.pointer(Some(NodeId(2)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["menu down out"]);
}

#[test]
fn a_finger_that_lifts_over_no_element_with_a_listener_is_up_outside_of_every_one() {
	let mut app = TestApp::new();
	let touches = open(&mut app, pad_in_a_card_and_a_bar);

	app.pointer(None, PointerPhase::Up, 0., 0.);

	assert_eq!(logged(&mut app, &touches), [
		"card up out",
		"pad up out",
		"bar up out"
	]);
}

#[test]
fn a_touch_that_is_cancelled_is_up_outside_of_every_element_and_over_none() {
	let mut app = TestApp::new();
	let touches = open(&mut app, pad_in_a_card_and_a_bar);
	app.pointer(Some(PAD), PointerPhase::Down, 0., 0.);
	logged(&mut app, &touches);

	app.pointer(Some(PAD), PointerPhase::Cancel, 0., 0.);

	assert_eq!(logged(&mut app, &touches), [
		"card up out",
		"pad up out",
		"bar up out"
	]);
}

#[test]
fn the_listeners_of_one_element_run_from_the_last_added_to_the_first() {
	fn pad(cx: &mut Context<Touches>) -> AnyElement {
		div()
			.on_mouse_down(MouseButton::Left, log("down, added first", cx))
			.on_mouse_down(MouseButton::Left, log("down, added last", cx))
			.on_mouse_move(log("move, added first", cx))
			.on_mouse_move(log("move, added last", cx))
			.on_mouse_up(MouseButton::Left, log("up, added first", cx))
			.on_mouse_up(MouseButton::Left, log("up, added last", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, pad);

	app.pointer(Some(NodeId(0)), PointerPhase::Down, 0., 0.);
	app.pointer(Some(NodeId(0)), PointerPhase::Move, 0., 0.);
	app.pointer(Some(NodeId(0)), PointerPhase::Up, 0., 0.);

	assert_eq!(logged(&mut app, &touches), [
		"down, added last",
		"down, added first",
		"move, added last",
		"move, added first",
		"up, added last",
		"up, added first"
	]);
}

#[test]
fn a_listener_that_stops_the_propagation_of_a_mouse_event_is_the_last_to_run() {
	/// A header that is node 1, a card that is node 2 with a pad in it that is node 3, and a bar
	/// that is node 4.
	fn pad_that_stops_in_a_card(cx: &mut Context<Touches>) -> AnyElement {
		let header = div().on_mouse_up_out(MouseButton::Left, log("header up out", cx));
		let pad = div()
			.on_mouse_down(MouseButton::Left, log("pad down, added first", cx))
			.on_mouse_down(MouseButton::Left, stop("pad down, added last", cx))
			.on_mouse_up_out(MouseButton::Left, stop("pad up out", cx));
		let card = div()
			.on_mouse_down(MouseButton::Left, log("card down", cx))
			.on_mouse_up(MouseButton::Left, log("card up", cx))
			.child(pad);
		let bar = div().on_mouse_up_out(MouseButton::Left, log("bar up out", cx));
		div()
			.child(header)
			.child(card)
			.child(bar)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, pad_that_stops_in_a_card);

	app.pointer(Some(NodeId(3)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["pad down, added last"]);

	app.pointer(Some(NodeId(2)), PointerPhase::Up, 0., 0.);
	assert_eq!(
		logged(&mut app, &touches),
		["header up out", "pad up out"],
		"the pad stops the mouse up before the bar is told that it is outside, and the card that \
		 it is over"
	);
}

#[test]
fn a_listener_for_a_button_that_a_finger_does_not_press_never_runs() {
	fn pad(cx: &mut Context<Touches>) -> AnyElement {
		div()
			.on_mouse_down(MouseButton::Right, log("right down", cx))
			.on_mouse_down(MouseButton::Left, log("left down", cx))
			.on_mouse_up(MouseButton::Middle, log("middle up", cx))
			.on_mouse_up(MouseButton::Left, log("left up", cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, pad);

	app.pointer(Some(NodeId(0)), PointerPhase::Down, 0., 0.);
	app.pointer(Some(NodeId(0)), PointerPhase::Up, 0., 0.);

	assert_eq!(logged(&mut app, &touches), ["left down", "left up"]);
}

#[test]
fn a_mouse_event_says_where_the_finger_is_and_that_it_presses_the_left_button() {
	fn pad(cx: &mut Context<Touches>) -> AnyElement {
		let down = cx.listener(|touches: &mut Touches, event: &MouseDownEvent, _, _| {
			touches.log.push(format!("down {event:?}"));
		});
		let moved = cx.listener(|touches: &mut Touches, event: &MouseMoveEvent, _, _| {
			touches
				.log
				.push(format!("move {event:?} dragging {}", event.dragging()));
		});
		let up = cx.listener(|touches: &mut Touches, event: &MouseUpEvent, _, _| {
			touches.log.push(format!("up {event:?}"));
		});
		div()
			.on_mouse_down(MouseButton::Left, down)
			.on_mouse_move(moved)
			.on_mouse_up(MouseButton::Left, up)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, pad);

	app.pointer(Some(NodeId(0)), PointerPhase::Down, 1., 2.);
	app.pointer(Some(NodeId(0)), PointerPhase::Move, 3.5, 4.);
	app.pointer(Some(NodeId(0)), PointerPhase::Up, 5., 6.);

	let down = MouseDownEvent {
		button: MouseButton::Left,
		position: point(px(1.), px(2.)),
		click_count: 1,
		..MouseDownEvent::default()
	};
	let moved = MouseMoveEvent {
		position: point(px(3.5), px(4.)),
		pressed_button: Some(MouseButton::Left),
		..MouseMoveEvent::default()
	};
	let up = MouseUpEvent {
		button: MouseButton::Left,
		position: point(px(5.), px(6.)),
		click_count: 1,
		..MouseUpEvent::default()
	};
	assert_eq!(logged(&mut app, &touches), [
		format!("down {down:?}"),
		format!("move {moved:?} dragging true"),
		format!("up {up:?}"),
	]);
}

#[test]
fn a_mouse_event_made_before_a_batch_is_applied_runs_the_listeners_of_the_view_that_was_touched() {
	fn first(cx: &mut Context<Touches>) -> AnyElement {
		div()
			.on_mouse_down(MouseButton::Left, log("first", cx))
			.child("first")
			.into_any_element()
	}
	fn second(cx: &mut Context<Touches>) -> AnyElement {
		div()
			.on_mouse_down(MouseButton::Left, log("second", cx))
			.child("second")
			.into_any_element()
	}

	let mut app = TestApp::new();
	let touches = open(&mut app, first);
	app.hold_acknowledgements();
	show(&mut app, &touches, second);
	assert_eq!(
		batches(&mut app).len(),
		1,
		"the host has been sent the second view and still shows the first"
	);

	app.pointer(Some(NodeId(0)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["first"]);

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	app.pointer(Some(NodeId(0)), PointerPhase::Down, 0., 0.);
	assert_eq!(logged(&mut app, &touches), ["second"]);
}

#[test]
#[should_panic(expected = "a node that had no listener for one")]
fn a_pointer_on_a_view_that_has_no_mouse_listener_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, |cx| {
		div()
			.id("button")
			.on_click(log("click", cx))
			.into_any_element()
	});

	app.pointer(Some(NodeId(0)), PointerPhase::Down, 0., 0.);
}

#[test]
#[should_panic(expected = "a node that had no listener for one")]
fn a_pointer_that_lifts_on_a_view_with_no_mouse_listener_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, |cx| {
		let outside = div().on_mouse_up_out(MouseButton::Left, stop("up out", cx));
		let button = div().id("button").on_click(log("click", cx));
		div().child(outside).child(button).into_any_element()
	});

	app.pointer(Some(NodeId(2)), PointerPhase::Up, 0., 0.);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// Logs what its one view is told of the mouse. A mouse down waits at the gate, so the test
/// decides what is on the app's queue when the app comes back to it.
struct GatedPad {
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for GatedPad {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let log = |pad: &Self, entry: String| {
			pad.log.send(entry).expect("the test outlives the app");
		};
		div()
			.on_mouse_down(
				MouseButton::Left,
				cx.listener(move |pad, _, _, _| {
					log(pad, "down".to_owned());
					pad.gate.recv().expect("the test opens the gate");
				}),
			)
			.on_mouse_move(cx.listener(move |pad, event: &MouseMoveEvent, _, _| {
				log(pad, format!("move to {}", f32::from(event.position.x)));
			}))
			.on_mouse_up(
				MouseButton::Left,
				cx.listener(move |pad, _, _, _| log(pad, "up".to_owned())),
			)
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_of_the_moves_it_missed_and_of_every_edge() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			cx.open_window(WindowOptions::default(), |_, cx| {
				cx.new(|_| GatedPad {
					log: log_sender,
					gate,
				})
			})
			.expect("the app has no window yet");
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	let pointer = |phase, x| {
		send(HostEvent::Pointer {
			attachment: ATTACHMENT,
			seq: BatchSeq(1),
			node: Some(NodeId(0)),
			phase,
			under: Vec::new(),
			x,
			y: 0.,
		});
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});

	pointer(PointerPhase::Down, 0.);
	assert_eq!(logged(), "down");
	pointer(PointerPhase::Move, 1.);
	pointer(PointerPhase::Move, 2.);
	pointer(PointerPhase::Move, 3.);
	pointer(PointerPhase::Up, 3.);
	pointer(PointerPhase::Down, 4.);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "move to 3");
	assert_eq!(logged(), "up");

	assert_eq!(logged(), "down");
	pointer(PointerPhase::Move, 5.);
	pointer(PointerPhase::Up, 5.);
	pointer(PointerPhase::Move, 6.);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "move to 5");
	assert_eq!(logged(), "up");
	assert_eq!(logged(), "move to 6");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}
