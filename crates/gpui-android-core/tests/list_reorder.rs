//! A list whose items the user can drag moves a dragged item in its state, tells the app and
//! answers the host with the move, unless the host is yet to be told of other changes of it.

mod batches;

use std::mem;
use std::ops::Range;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, HostEvent, ListElement, NodeId, ReorderEvent, TestApp,
};
use gpui::prelude::*;
use gpui::{
	App, Entity, ListAlignment, ListState, Window, WindowOptions, div, list, px, uniform_list,
};

/// The list of [`Tasks`].
const LIST: NodeId = NodeId(2);

/// What was submitted when no batch was.
const NO_BATCHES: [[&str; 0]; 0] = [];

/// A title, and a list of the tasks in `numbers` that the user can drag to reorder, which moves
/// them as the list's state moves its items and keeps what the listener was told. The user can move
/// only the tasks in `movable` if it is set.
struct Tasks {
	title: &'static str,
	numbers: Vec<usize>,
	state: ListState,
	movable: Option<Range<usize>>,
	reordered: Vec<ReorderEvent>,
}

impl Render for Tasks {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let task = cx.processor(|tasks: &mut Self, item: usize, _, _| {
			format!("task {}", tasks.numbers[item]).into_any_element()
		});
		let reorder = cx.listener(|tasks: &mut Self, event: &ReorderEvent, _, _| {
			let number = tasks.numbers.remove(event.from);
			tasks.numbers.insert(event.to, number);
			tasks.reordered.push(*event);
		});
		let list = list(self.state.clone(), task).on_reorder(reorder);
		let list = match &self.movable {
			Some(items) => list.reorderable_items(items.clone()),
			None => list,
		};
		div().child(self.title).child(list)
	}
}

/// Opens a window that shows ten tasks, and has the host want the first four.
fn open(app: &mut TestApp) -> Entity<Tasks> {
	open_moving(app, None)
}

/// Does what [`open`] does, with the tasks in `movable` the only ones that the user can move if it
/// is set.
fn open_moving(app: &mut TestApp, movable: Option<Range<usize>>) -> Entity<Tasks> {
	let tasks = app.update(|cx| {
		let tasks = cx.new(|_| Tasks {
			title: "Tasks",
			numbers: (0..10).collect(),
			state: ListState::new(10, ListAlignment::Top, px(0.)),
			movable,
			reordered: Vec::new(),
		});
		let root = tasks.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		tasks
	});
	app.list_range(LIST, 1, 0..4);
	tasks
}

/// What the reorder listener was told since the last call.
fn reordered(app: &mut TestApp, tasks: &Entity<Tasks>) -> Vec<ReorderEvent> {
	app.update(|cx| tasks.update(cx, |tasks, _| mem::take(&mut tasks.reordered)))
}

#[test]
fn a_list_with_a_reorder_listener_tells_the_host_that_its_items_can_be_dragged() {
	let mut app = TestApp::new();
	open(&mut app);

	let opened = batches(&mut app).concat();
	assert!(
		opened
			.contains(&"SetProps { node: NodeId(2), props: [Set(ListReorderable(true))] }".into()),
		"{opened:#?}"
	);
}

#[test]
fn a_list_tells_the_host_which_of_its_items_the_user_can_move() {
	let mut app = TestApp::new();
	open_moving(&mut app, Some(2..5));

	let opened = batches(&mut app).concat();
	let props = "SetProps { node: NodeId(2), props: [Set(ListReorderable(true)), \
	             Set(ListReorderableRows([2, 5]))] }";
	assert!(opened.contains(&props.into()), "{opened:#?}");
}

#[test]
fn a_drag_moves_the_item_in_the_state_tells_the_listener_and_is_answered_with_the_move() {
	let mut app = TestApp::new();
	let tasks = open(&mut app);
	app.take_batches();

	app.reorder_list(LIST, 1, 0, 2);

	assert_eq!(reordered(&mut app, &tasks), [ReorderEvent {
		from: 0,
		to: 2
	}]);
	assert_eq!(app.update(|cx| tasks.read(cx).state.item_count()), 10);
	assert_eq!(
		batches(&mut app),
		[["ListMove { node: NodeId(2), version: 2, from: 0, to: 2 }"]],
		"each task keeps its node, which shows the same task"
	);
}

#[test]
fn a_drag_of_a_list_as_it_was_before_a_change_the_host_is_yet_to_run_is_not_taken() {
	let mut app = TestApp::new();
	let tasks = open(&mut app);
	app.update(|cx| {
		tasks.update(cx, |tasks, _| {
			tasks.numbers.insert(0, 10);
			tasks.state.splice(0..0, 1);
		});
	});
	app.take_batches();

	app.reorder_list(LIST, 1, 0, 2);

	assert_eq!(reordered(&mut app, &tasks), []);
	assert_eq!(batches(&mut app), NO_BATCHES);
}

#[test]
fn a_drag_of_a_list_whose_state_has_a_change_that_is_yet_to_be_sent_is_not_taken() {
	let mut app = TestApp::new();
	let tasks = open(&mut app);
	app.take_batches();
	app.hold_acknowledgements();
	app.update(|cx| {
		tasks.update(cx, |tasks, cx| {
			tasks.title = "Some tasks";
			cx.notify();
		});
	});
	let held = batches(&mut app);
	app.update(|cx| {
		tasks.update(cx, |tasks, _| {
			tasks.numbers.insert(0, 10);
			tasks.state.splice(0..0, 1);
		});
	});

	app.reorder_list(LIST, 1, 0, 2);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});

	assert_eq!(held.len(), 1, "{held:#?}");
	assert_eq!(reordered(&mut app, &tasks), []);
	let splice = "ListSplice { node: NodeId(2), version: 2, start: 0, removed: 0, inserted: 1 }";
	assert_eq!(
		batches(&mut app).concat().first().map(String::as_str),
		Some(splice)
	);
}

#[test]
fn a_splice_that_changes_no_items_leaves_a_drag_to_be_taken() {
	let mut app = TestApp::new();
	let tasks = open(&mut app);
	app.take_batches();
	app.hold_acknowledgements();
	app.update(|cx| {
		tasks.update(cx, |tasks, cx| {
			tasks.title = "Some tasks";
			cx.notify();
		});
	});
	app.update(|cx| tasks.update(cx, |tasks, _| tasks.state.splice(10..10, 0)));

	app.reorder_list(LIST, 1, 0, 2);

	assert_eq!(reordered(&mut app, &tasks), [ReorderEvent {
		from: 0,
		to: 2
	}]);
}

/// A uniform list that the user could drag the items of.
struct Uniform;

impl Render for Uniform {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = |rows: Range<usize>, _: &mut Window, _: &mut App| rows.map(|_| div()).collect();
		uniform_list("tasks", 3, rows).on_reorder(|_, _, _| {})
	}
}

#[test]
#[should_panic = "a list that is reordered has a `ListState` to move its items in"]
fn a_uniform_list_cannot_be_reordered() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Uniform))
			.expect("the app has no window yet");
	});
}
