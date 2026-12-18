//! An element that listens for its frame has the host report it, and the frame reaches the
//! element's own listeners, whose changes are rendered as any others are.

mod batches;

use std::ops::Range;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{mem, thread};

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Environment, Host, HostEvent, MeasuredElement, NodeId,
	PointerPhase, TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Bounds, Entity, MouseButton, Pixels, Window, WindowOptions,
	bounds, div, point, px, size, uniform_list,
};

/// Renders whatever `build` returns and keeps what its listeners log.
struct Measured {
	build: fn(&Measured, &mut Context<Measured>) -> AnyElement,
	log: Vec<String>,
	width: Pixels,
}

impl Render for Measured {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(self, cx)
	}
}

/// A listener that logs `name` with the frame it is given.
fn log(
	name: &'static str, cx: &Context<Measured>,
) -> impl Fn(&Bounds<Pixels>, &mut Window, &mut App) + 'static {
	cx.listener(move |measured, bounds: &Bounds<Pixels>, _, _| {
		let Bounds { origin, size } = *bounds;
		measured.log.push(format!(
			"{name} at {}, {} is {} by {}",
			f32::from(origin.x),
			f32::from(origin.y),
			f32::from(size.width),
			f32::from(size.height)
		));
	})
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(
	app: &mut TestApp, build: fn(&Measured, &mut Context<Measured>) -> AnyElement,
) -> Entity<Measured> {
	let measured = app.update(|cx| {
		let measured = cx.new(|_| Measured {
			build,
			log: Vec::new(),
			width: px(0.),
		});
		let root = measured.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		measured
	});
	app.take_batches();
	measured
}

/// Makes `measured` show `build`'s tree from the next render on.
fn show(
	app: &mut TestApp, measured: &Entity<Measured>,
	build: fn(&Measured, &mut Context<Measured>) -> AnyElement,
) {
	app.update(|cx| {
		measured.update(cx, |measured, cx| {
			measured.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, measured: &Entity<Measured>) -> Vec<String> {
	app.update(|cx| measured.update(cx, |measured, _| mem::take(&mut measured.log)))
}

fn frame(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
	bounds(point(px(x), px(y)), size(px(width), px(height)))
}

/// A box in node 1 that says how wide it was last laid out.
fn says_its_width(measured: &Measured, cx: &mut Context<Measured>) -> AnyElement {
	let measure = cx.listener(|measured: &mut Measured, bounds: &Bounds<Pixels>, _, cx| {
		measured.width = bounds.size.width;
		cx.notify();
	});
	div()
		.child(
			div()
				.on_layout(measure)
				.child(format!("{} wide", f32::from(measured.width))),
		)
		.into_any_element()
}

#[test]
fn only_an_element_with_a_layout_listener_has_its_frame_reported() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let measured = cx.new(|_| Measured {
			build: says_its_width,
			log: Vec::new(),
			width: px(0.),
		});
		cx.open_window(WindowOptions::default(), |_, _| measured)
			.expect("the app has no window yet");
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(ReportsLayout(true))] }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"0 wide\"))] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_frame_runs_the_listener_and_the_render_it_causes_is_sent() {
	let mut app = TestApp::new();
	open(&mut app, says_its_width);
	app.laid_out(NodeId(1), frame(0., 0., 320., 40.));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"320 wide\"))] }"
	]]);

	app.laid_out(NodeId(1), frame(0., 0., 180.5, 40.));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"180.5 wide\"))] }"
	]]);
}

/// An element in node 1 with two layout listeners, inside one that has its own.
fn nested(_: &Measured, cx: &mut Context<Measured>) -> AnyElement {
	let inner = div()
		.on_layout(log("first", cx))
		.on_layout(log("second", cx));
	div()
		.on_layout(log("outer", cx))
		.child(inner)
		.into_any_element()
}

#[test]
fn a_frame_reaches_the_elements_own_listeners_from_the_first_added() {
	let mut app = TestApp::new();
	let measured = open(&mut app, nested);
	app.laid_out(NodeId(1), frame(8., 16., 100., 50.));
	assert_eq!(logged(&mut app, &measured), [
		"first at 8, 16 is 100 by 50",
		"second at 8, 16 is 100 by 50"
	]);

	app.laid_out(NodeId(0), frame(0., 0., 400., 800.));
	assert_eq!(logged(&mut app, &measured), ["outer at 0, 0 is 400 by 800"]);
}

#[test]
fn a_listener_that_stops_the_propagation_is_the_last_to_run() {
	let mut app = TestApp::new();
	let measured = open(&mut app, |_, cx| {
		let stop = cx.listener(|measured: &mut Measured, _: &Bounds<Pixels>, _, cx| {
			measured.log.push("stop".to_owned());
			cx.stop_propagation();
		});
		div()
			.on_layout(stop)
			.on_layout(log("after", cx))
			.into_any_element()
	});
	app.laid_out(NodeId(0), frame(0., 0., 10., 10.));
	assert_eq!(logged(&mut app, &measured), ["stop"]);
}

#[test]
fn a_frame_after_one_that_stopped_its_propagation_reaches_every_listener() {
	let mut app = TestApp::new();
	let measured = open(&mut app, |_, cx| {
		let stop = cx.listener(|measured: &mut Measured, _: &Bounds<Pixels>, _, cx| {
			measured.log.push("stop".to_owned());
			cx.stop_propagation();
		});
		let inner = div()
			.on_layout(log("first", cx))
			.on_layout(log("second", cx));
		div()
			.child(div().on_layout(stop))
			.child(inner)
			.into_any_element()
	});
	app.laid_out(NodeId(1), frame(0., 0., 10., 10.));
	app.laid_out(NodeId(2), frame(0., 10., 10., 10.));
	assert_eq!(logged(&mut app, &measured), [
		"stop",
		"first at 0, 10 is 10 by 10",
		"second at 0, 10 is 10 by 10"
	]);
}

#[test]
fn giving_up_the_last_layout_listener_stops_the_reports() {
	let mut app = TestApp::new();
	let measured = open(&mut app, says_its_width);
	show(&mut app, &measured, |_, _| {
		div().child(div().child("0 wide")).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ReportsLayout)] }"
	]]);
}

#[test]
fn a_frame_of_a_view_that_an_outstanding_batch_deletes_still_reaches_its_listeners() {
	let mut app = TestApp::new();
	let measured = open(&mut app, nested);
	app.hold_acknowledgements();
	show(&mut app, &measured, |_, _| div().into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(ReportsLayout)] }",
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);

	app.laid_out(NodeId(1), frame(0., 0., 1., 2.));
	assert_eq!(logged(&mut app, &measured), [
		"first at 0, 0 is 1 by 2",
		"second at 0, 0 is 1 by 2"
	]);
}

#[test]
fn a_frame_of_a_rows_root_reaches_the_listener_of_that_row() {
	let mut app = TestApp::new();
	let measured = open(&mut app, |_, cx| {
		let rows = cx.processor(|_: &mut Measured, rows: Range<usize>, _, cx| {
			let row = |row| {
				let measured = cx.listener(
					move |measured: &mut Measured, bounds: &Bounds<Pixels>, _, _| {
						let width = f32::from(bounds.size.width);
						measured.log.push(format!("row {row} is {width} wide"));
					},
				);
				div().on_layout(measured).into_any_element()
			};
			rows.map(row).collect::<Vec<_>>()
		});
		uniform_list("rows", 3, rows).into_any_element()
	});
	app.list_range(NodeId(0), 1, 0..2);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(ReportsLayout(true))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(ReportsLayout(true))] }",
		"ListRows { node: NodeId(0), start: 0, rows: [NodeId(1), NodeId(2)] }",
	]]);

	app.laid_out(NodeId(2), frame(16., 0., 300., 40.));
	assert_eq!(logged(&mut app, &measured), ["row 1 is 300 wide"]);
}

/// A box in node 1, 16 dp inside the root, that logs both its frame and where it is in the window.
fn placed(_: &Measured, cx: &mut Context<Measured>) -> AnyElement {
	div()
		.p(px(16.))
		.child(
			div()
				.on_layout(log("frame", cx))
				.on_layout_in_window(log("window", cx)),
		)
		.into_any_element()
}

#[test]
fn only_an_element_with_a_window_layout_listener_has_its_place_in_the_window_reported() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let measured = cx.new(|_| Measured {
			build: placed,
			log: Vec::new(),
			width: px(0.),
		});
		cx.open_window(WindowOptions::default(), |_, _| measured)
			.expect("the app has no window yet");
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(PaddingTop(Dp(16.0))), Set(PaddingRight(Dp(16.0))), \
		 Set(PaddingBottom(Dp(16.0))), Set(PaddingLeft(Dp(16.0)))] }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(ReportsLayout(true)), \
		 Set(ReportsLayoutInWindow(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_place_in_the_window_reaches_only_the_window_listeners_and_a_frame_only_the_others() {
	let mut app = TestApp::new();
	let measured = open(&mut app, placed);
	app.laid_out(NodeId(1), frame(16., 16., 100., 50.));
	assert_eq!(logged(&mut app, &measured), [
		"frame at 16, 16 is 100 by 50"
	]);

	app.laid_out_in_window(NodeId(1), frame(16., 72., 100., 50.));
	assert_eq!(logged(&mut app, &measured), [
		"window at 16, 72 is 100 by 50"
	]);
}

#[test]
fn giving_up_the_last_window_layout_listener_stops_only_those_reports() {
	let mut app = TestApp::new();
	let measured = open(&mut app, placed);
	show(&mut app, &measured, |_, cx| {
		div()
			.p(px(16.))
			.child(div().on_layout(log("frame", cx)))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ReportsLayoutInWindow)] }"
	]]);
}

#[test]
#[should_panic(expected = "a node that had no listener for it")]
fn a_place_in_the_window_of_a_view_with_only_a_frame_listener_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, says_its_width);
	app.laid_out_in_window(NodeId(1), frame(0., 0., 10., 10.));
}

#[test]
#[should_panic(expected = "a node that had no listener for it")]
fn a_frame_of_a_view_with_no_layout_listener_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, |_, cx| {
		div()
			.id("button")
			.on_click(cx.listener(|_, _, _, _| {}))
			.into_any_element()
	});
	app.laid_out(NodeId(0), frame(0., 0., 10., 10.));
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad that is node 1, and two elements, nodes 2 and 3, that log their widths. A mouse down on
/// the pad waits at the gate, so the test decides what is on the app's queue when the app comes
/// back to it.
struct Gated {
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for Gated {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|gated, _, _, _| {
				gated
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				gated.gate.recv().expect("the test opens the gate");
			}),
		);
		let measured = |name: &'static str| {
			div().on_layout(
				cx.listener(move |gated: &mut Self, bounds: &Bounds<Pixels>, _, _| {
					let width = f32::from(bounds.size.width);
					gated
						.log
						.send(format!("{name} {width}"))
						.expect("the test outlives the app");
				}),
			)
		};
		div()
			.child(pad)
			.child(measured("first"))
			.child(measured("second"))
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_of_the_frames_of_an_element_that_it_missed() {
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
				cx.new(|_| Gated {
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
	let laid_out = |node, width| {
		send(HostEvent::Layout {
			attachment: ATTACHMENT,
			seq: BatchSeq(1),
			node: NodeId(node),
			x: 0.,
			y: 0.,
			width,
			height: 10.,
		});
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Environment::default(),
	});
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});
	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(1)),
		phase: PointerPhase::Down,
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	laid_out(2, 1.);
	laid_out(2, 2.);
	laid_out(3, 7.);
	laid_out(2, 3.);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "first 2");
	assert_eq!(
		logged(),
		"second 7",
		"a frame of one element does not stand for a frame of another"
	);
	assert_eq!(logged(), "first 3");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}
