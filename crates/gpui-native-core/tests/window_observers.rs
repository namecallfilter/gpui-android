//! Observers and subscribers made with `observe_in` and `subscribe_in` are given the app's window
//! when the turn that notified or emitted has returned, whether a listener of the window made the
//! change, or a task, or the host, and even if they were made before the window was open.

use std::cell::Cell;
use std::mem;
use std::rc::Rc;

use gpui::native::{Drag, DragEnded, DrivenElement, DrivenValue, NodeId, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{App, Axis, Entity, EventEmitter, FocusHandle, Window, WindowOptions, div, px};

const RAISE: NodeId = NodeId(1);
const VALUE: ValueId = ValueId(0);

struct Counter {
	count: u32,
}

struct Changed(u32);

impl EventEmitter<Changed> for Counter {}

/// Raises the count, then notifies and emits the new count.
fn raise(counter: &mut Counter, cx: &mut Context<Counter>) {
	counter.count += 1;
	cx.notify();
	cx.emit(Changed(counter.count));
}

/// Logs what its window observers and subscribers of a counter and a free value are told, and
/// shows a button in [`RAISE`] that raises the count and a box that drags the value. The observer
/// of the count focuses the box through the window it is given, and the watch logs that too.
struct Watch {
	counter: Entity<Counter>,
	value: Entity<DrivenValue>,
	focus: FocusHandle,
	log: Vec<String>,
}

impl Watch {
	fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let counter = cx.new(|_| Counter { count: 0 });
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let focus = cx.focus_handle();
		cx.observe_in(&counter, window, |watch, counter, window, cx| {
			watch
				.log
				.push(format!("notified {}", counter.read(cx).count));
			window.focus(&watch.focus, cx);
		})
		.detach();
		cx.subscribe_in(&counter, window, |watch, _, changed: &Changed, _, _| {
			watch.log.push(format!("changed {}", changed.0));
		})
		.detach();
		cx.observe_in(&value, window, |watch, value, _, cx| {
			watch
				.log
				.push(format!("value at {}", value.read(cx).number()));
		})
		.detach();
		cx.subscribe_in(&value, window, |watch, _, ended: &DragEnded, _, _| {
			watch.log.push(format!("{ended:?}"));
		})
		.detach();
		cx.on_focus(&focus, window, |watch, _, _| {
			watch.log.push("focused".to_owned());
		})
		.detach();
		Self {
			counter,
			value,
			focus,
			log: Vec::new(),
		}
	}
}

impl Render for Watch {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let raise = cx.listener(|watch: &mut Self, _, _, cx| watch.counter.update(cx, raise));
		div().child(div().id("raise").on_click(raise)).child(
			div()
				.size(px(10.))
				.track_focus(&self.focus)
				.drag(Drag::new(Axis::Horizontal, &self.value)),
		)
	}
}

/// Opens an active window whose root is a [`Watch`] made while the window opens, after
/// `while_opening` has had the watch and the window, and drops the batch that creates it.
fn open(
	app: &mut TestApp, while_opening: impl FnOnce(&Entity<Watch>, &mut Window, &mut App),
) -> Entity<Watch> {
	app.window_active(true);
	let watch = app.update(|cx| {
		let mut watch = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let root = cx.new(|cx| Watch::new(window, cx));
			while_opening(&root, window, cx);
			watch.insert(root).clone()
		})
		.expect("the app has no window yet");
		watch.expect("the window is opened with its root")
	});
	app.take_batches();
	watch
}

/// What the watch logged since the last call.
fn logged(app: &mut TestApp, watch: &Entity<Watch>) -> Vec<String> {
	app.update(|cx| watch.update(cx, |watch, _| mem::take(&mut watch.log)))
}

#[test]
fn a_notify_and_an_event_made_in_a_click_listener_reach_the_window_observers_once_it_returns() {
	let mut app = TestApp::new();
	let watch = open(&mut app, |_, _, _| {});

	app.click(RAISE);
	app.click(RAISE);

	assert_eq!(logged(&mut app, &watch), [
		"notified 1",
		"changed 1",
		"focused",
		"notified 2",
		"changed 2"
	]);
}

#[test]
fn a_notify_and_an_event_from_a_task_or_the_host_reach_the_window_observers() {
	let mut app = TestApp::new();
	let watch = open(&mut app, |_, _, _| {});

	app.update(|cx| {
		let counter = watch.read(cx).counter.clone();
		cx.spawn(async move |cx| counter.update(cx, raise)).detach();
	});
	app.value_changed(VALUE, 0.5);
	app.drag_ended(VALUE, DragEnded::Cancelled(0.25));

	assert_eq!(logged(&mut app, &watch), [
		"notified 1",
		"changed 1",
		"focused",
		"value at 0.5",
		"Cancelled(0.25)"
	]);
}

#[test]
fn a_notify_and_an_event_made_while_the_window_opens_reach_its_observers_once_it_is_open() {
	let mut app = TestApp::new();
	let watch = open(&mut app, |watch, _, cx| {
		let counter = watch.read(cx).counter.clone();
		counter.update(cx, raise);
	});

	assert_eq!(logged(&mut app, &watch), [
		"notified 1",
		"changed 1",
		"focused"
	]);
}

#[test]
fn window_observers_and_subscribers_end_with_their_entity() {
	struct Released;

	let mut app = TestApp::new();
	let calls = Rc::new(Cell::new(0));
	let watch = open(&mut app, |watch, window, cx| {
		let counter = watch.read(cx).counter.clone();
		let released = cx.new(|cx| {
			let observed = Rc::clone(&calls);
			cx.observe_in(&counter, window, move |_: &mut Released, _, _, _| {
				observed.set(observed.get() + 1);
			})
			.detach();
			let changed = Rc::clone(&calls);
			cx.subscribe_in(&counter, window, move |_, _, _: &Changed, _, _| {
				changed.set(changed.get() + 1);
			})
			.detach();
			Released
		});
		drop(released);
	});

	app.click(RAISE);

	assert_eq!(logged(&mut app, &watch), [
		"notified 1",
		"changed 1",
		"focused"
	]);
	assert_eq!(calls.get(), 0);
	assert_eq!(
		Rc::strong_count(&calls),
		1,
		"the callbacks are dropped once their entity is released"
	);
}
