//! An element with a back listener is a back handler, numbered in the order the elements were
//! given one, and back reaches the listeners of the handler that the host names. A listener can
//! finish the Activity.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	AttachmentId, BackEvent, BackHandlingElement, BatchSeq, Environment, HostEvent, NodeId,
	TestApp, WindowExt,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Window, WindowOptions, div};

/// Renders whatever `build` returns and keeps what its listeners log.
struct Pages {
	build: fn(&mut Context<Pages>) -> AnyElement,
	log: Vec<String>,
}

impl Render for Pages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A listener that logs `name` with how back came.
fn log(
	name: &'static str, cx: &Context<Pages>,
) -> impl Fn(&BackEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |pages, event: &BackEvent, _, _| {
		let how = if event.gesture { "gesture" } else { "at once" };
		pages.log.push(format!("{name} {how}"));
	})
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Pages>) -> AnyElement) -> Entity<Pages> {
	let pages = app.update(|cx| {
		let pages = cx.new(|_| Pages {
			build,
			log: Vec::new(),
		});
		let root = pages.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		pages
	});
	app.take_batches();
	pages
}

/// Makes `pages` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, pages: &Entity<Pages>, build: fn(&mut Context<Pages>) -> AnyElement) {
	app.update(|cx| {
		pages.update(cx, |pages, cx| {
			pages.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, pages: &Entity<Pages>) -> Vec<String> {
	app.update(|cx| pages.update(cx, |pages, _| mem::take(&mut pages.log)))
}

fn handler(node: u32, order: Option<u32>) -> String {
	let prop = match order {
		Some(order) => format!("Set(BackHandler(Some({order})))"),
		None => "Reset(BackHandler)".to_owned(),
	};
	format!("SetProps {{ node: NodeId({node}), props: [{prop}] }}")
}

/// Node 1, the first of two pages, handles back.
fn first(cx: &mut Context<Pages>) -> AnyElement {
	div()
		.child(div().id("first").on_back(log("first", cx)))
		.child(div().id("second"))
		.into_any_element()
}

/// Both pages handle back.
fn both(cx: &mut Context<Pages>) -> AnyElement {
	div()
		.child(div().id("first").on_back(log("first", cx)))
		.child(div().id("second").on_back(log("second", cx)))
		.into_any_element()
}

/// Node 2, the second page, handles back.
fn second(cx: &mut Context<Pages>) -> AnyElement {
	div()
		.child(div().id("first"))
		.child(div().id("second").on_back(log("second", cx)))
		.into_any_element()
}

#[test]
fn each_element_given_a_back_listener_comes_after_those_given_one_before() {
	let mut app = TestApp::new();
	let pages = open(&mut app, second);

	show(&mut app, &pages, both);
	assert_eq!(
		batches(&mut app),
		[[handler(1, Some(2))]],
		"the second page keeps its place"
	);
	show(&mut app, &pages, second);
	assert_eq!(batches(&mut app), [[handler(1, None)]]);
	show(&mut app, &pages, both);
	assert_eq!(batches(&mut app), [[handler(1, Some(3))]]);
}

#[test]
fn back_reaches_the_listeners_of_the_node_the_host_names_and_says_how_it_came() {
	let mut app = TestApp::new();
	let pages = open(&mut app, |cx| {
		div()
			.on_back(log("page", cx))
			.child(
				div()
					.on_back(log("first dialog", cx))
					.on_back(log("second dialog", cx))
					.on_back(cx.listener(|_, _, _, cx| cx.stop_propagation()))
					.on_back(log("third dialog", cx)),
			)
			.into_any_element()
	});

	app.back(NodeId(1), false);
	app.back(NodeId(1), true);
	assert_eq!(logged(&mut app, &pages), [
		"first dialog at once",
		"second dialog at once",
		"first dialog gesture",
		"second dialog gesture"
	]);
}

#[test]
fn back_reaches_the_listeners_the_host_shows_until_it_applies_the_batch_that_removes_them() {
	let mut app = TestApp::new();
	let pages = open(&mut app, first);
	app.hold_acknowledgements();

	show(&mut app, &pages, second);
	app.back(NodeId(1), false);
	assert_eq!(logged(&mut app, &pages), ["first at once"]);
}

#[test]
fn a_new_host_is_given_the_back_handlers_in_the_order_they_were_given_listeners() {
	let mut app = TestApp::new();
	let pages = open(&mut app, second);
	show(&mut app, &pages, both);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	let handlers: Vec<String> = batches(&mut app)
		.concat()
		.into_iter()
		.filter(|op| op.contains("BackHandler"))
		.collect();
	assert_eq!(handlers, [handler(1, Some(2)), handler(2, Some(1))]);
}

#[test]
fn a_listener_finishes_the_activity_at_the_end_of_the_turn() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		div()
			.on_back(|_, window, _| window.finish_activity())
			.into_any_element()
	});

	app.back(NodeId(0), false);
	assert_eq!(batches(&mut app), [["FinishActivity { node: NodeId(0) }"]]);
}

/// The root finishes the Activity on back, and node 1 is a page in it.
fn leaving(_: &mut Context<Pages>) -> AnyElement {
	div()
		.on_back(|_, window, _| window.finish_activity())
		.child(div())
		.into_any_element()
}

#[test]
fn a_finish_that_the_host_has_yet_to_be_sent_does_not_reach_the_next_host() {
	let mut app = TestApp::new();
	let pages = open(&mut app, leaving);
	app.hold_acknowledgements();
	show(&mut app, &pages, |_| {
		div()
			.on_back(|_, window, _| window.finish_activity())
			.into_any_element()
	});
	app.take_batches();

	app.back(NodeId(0), false);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.send(HostEvent::Applied {
		attachment: AttachmentId(2),
		seq: BatchSeq(1),
	});
	let finishes: Vec<String> = batches(&mut app)
		.concat()
		.into_iter()
		.filter(|op| op.starts_with("FinishActivity"))
		.collect();
	assert_eq!(finishes, Vec::<String>::new());
}
