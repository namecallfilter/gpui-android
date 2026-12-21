//! A state in `FollowMode::Tail` has the host follow the end of its list, and is told by the host
//! whether the list follows it.

mod batches;

use std::cell::RefCell;
use std::rc::Rc;

use batches::batches;
use gpui::android::{AttachmentId, HostEvent, ListElement, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	Entity, FollowMode, ListAlignment, ListOffset, ListScrollEvent, ListState, Window,
	WindowOptions, div, list, px,
};

/// The list of every [`Log`].
const LIST: NodeId = NodeId(1);

const NO_BATCHES: [[&str; 0]; 0] = [];

/// Shows a list of its state in `lanes` lanes unless it is hidden.
struct Log {
	hidden: bool,
	lanes: u16,
	state: ListState,
}

impl Render for Log {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let log = list(self.state.clone(), |item, _, _| {
			format!("item {item}").into_any_element()
		})
		.lanes(self.lanes);
		div().children((!self.hidden).then_some(log))
	}
}

/// Opens a window that shows a log of `state` in `lanes` lanes.
fn open_in_lanes(app: &mut TestApp, state: &ListState, lanes: u16) -> Entity<Log> {
	app.update(|cx| {
		let log = cx.new(|_| Log {
			hidden: false,
			lanes,
			state: state.clone(),
		});
		let root = log.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		log
	})
}

fn open(app: &mut TestApp, state: &ListState) -> Entity<Log> {
	open_in_lanes(app, state, 1)
}

/// Opens a window that shows a log of a state of `items` items that follows its end, whose host
/// has asked for the rows of the list, and returns the state.
fn following(app: &mut TestApp, items: usize) -> ListState {
	let state = ListState::new(items, ListAlignment::Top, px(0.));
	state.set_follow_mode(FollowMode::Tail);
	open(app, &state);
	app.take_batches();
	state
}

/// Keeps the events that the state's scroll handler is told of.
fn scroll_events(state: &ListState) -> Rc<RefCell<Vec<ListScrollEvent>>> {
	let events = Rc::new(RefCell::new(Vec::new()));
	let told = Rc::clone(&events);
	state.set_scroll_handler(move |event, _, _| told.borrow_mut().push(event.clone()));
	events
}

/// The ops of the batches submitted since the last call, in order.
fn ops(app: &mut TestApp) -> Vec<String> {
	batches(app).concat()
}

#[test]
fn a_state_follows_nothing_until_it_is_in_tail_mode() {
	let state = ListState::new(18, ListAlignment::Top, px(0.));
	assert!(!state.is_following_tail());

	state.set_follow_mode(FollowMode::Tail);
	assert!(state.is_following_tail());

	state.set_follow_mode(FollowMode::Normal);
	assert!(!state.is_following_tail());
}

#[test]
fn tail_mode_reaches_the_host_without_a_render_and_scrolls_the_list_to_its_end() {
	let mut app = TestApp::new();
	let state = ListState::new(18, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| state.set_follow_mode(FollowMode::Tail));

	let ops = ops(&mut app);
	let follows = ops
		.iter()
		.position(|op| op == "SetProps { node: NodeId(1), props: [Set(ListFollowsEnd(true))] }");
	let to_end = ops
		.iter()
		.position(|op| op == "ListScrollTo { node: NodeId(1), version: 2, row: 18, offset: 0.0 }");
	assert!(
		follows.is_some() && to_end.is_some(),
		"the host is told that the list follows its end, and to scroll it there: {ops:#?}"
	);
}

#[test]
fn normal_mode_reaches_the_host_and_has_it_follow_nothing() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	let events = scroll_events(&state);

	app.update(|_| state.set_follow_mode(FollowMode::Normal));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ListFollowsEnd)] }"
	]]);

	// What the host told before it was sent the batch.
	app.list_following(LIST, 2, 13..18, 4.);
	assert!(!state.is_following_tail());
	assert!(!events.borrow()[0].is_following_tail);
}

#[test]
fn the_host_says_whether_the_list_follows_its_end() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	let events = scroll_events(&state);

	app.list_scroll(LIST, 2, 5..10, 0.);
	assert!(
		!state.is_following_tail(),
		"the list is scrolled away from its end"
	);

	app.list_following(LIST, 2, 13..18, 4.);
	assert!(state.is_following_tail(), "the list is back at its end");
	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 13,
		offset_in_item: px(4.),
	});

	assert_eq!(
		events
			.borrow()
			.iter()
			.map(|event| event.is_following_tail)
			.collect::<Vec<_>>(),
		[false, true]
	);
}

#[test]
fn a_pause_holds_the_list_where_the_host_has_it_until_the_host_says_it_follows_again() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	app.list_following(LIST, 2, 13..18, 4.);

	app.update(|_| state.pause_following_tail());
	assert!(!state.is_following_tail());
	assert_eq!(batches(&mut app), [[
		"ListPauseFollowing { node: NodeId(1), version: 3 }"
	]]);

	app.list_following(LIST, 2, 13..18, 4.);
	assert!(
		!state.is_following_tail(),
		"the host told this before it paused the list"
	);

	app.list_following(LIST, 3, 13..18, 4.);
	assert!(
		state.is_following_tail(),
		"the host laid the paused list out at its end"
	);
}

#[test]
fn a_reveal_leaves_a_list_that_follows_its_end_there() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	app.list_following(LIST, 2, 13..18, 4.);

	app.update(|_| state.scroll_to_reveal_item(2));
	assert_eq!(batches(&mut app), NO_BATCHES);
	assert!(state.is_following_tail());

	app.list_scroll(LIST, 2, 5..10, 0.);
	app.update(|_| state.scroll_to_reveal_item(2));
	assert_eq!(batches(&mut app), [[
		"ListReveal { node: NodeId(1), version: 3, row: 2, at: Nearest }"
	]]);
}

#[test]
fn a_pause_of_a_list_that_follows_nothing_does_nothing() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	app.list_scroll(LIST, 2, 5..10, 0.);

	app.update(|_| state.pause_following_tail());
	assert_eq!(batches(&mut app), NO_BATCHES);

	state.set_follow_mode(FollowMode::Normal);
	app.update(|_| state.pause_following_tail());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ListFollowsEnd)] }"
	]]);
}

#[test]
fn a_scroll_to_an_item_stops_the_list_following_and_one_to_the_end_does_not() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	app.list_following(LIST, 2, 13..18, 4.);

	app.update(|_| state.scroll_to_end());
	assert!(state.is_following_tail());

	app.update(|_| {
		state.scroll_to(ListOffset {
			item_ix: 3,
			offset_in_item: px(0.),
		});
	});
	assert!(!state.is_following_tail());
}

#[test]
fn a_new_host_and_a_list_shown_again_are_asked_for_the_end_of_a_list_that_follows_it() {
	let mut app = TestApp::new();
	let state = ListState::new(18, ListAlignment::Top, px(0.));
	state.set_follow_mode(FollowMode::Tail);
	let log = open(&mut app, &state);
	app.list_following(LIST, 2, 13..18, 4.);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let attached = ops(&mut app);
	assert!(
		attached.contains(
			&"ListScrollTo { node: NodeId(1), version: 3, row: 18, offset: 0.0 }".to_owned()
		),
		"{attached:#?}"
	);

	app.update(|cx| {
		log.update(cx, |log, cx| {
			log.hidden = true;
			cx.notify();
		});
	});
	app.update(|cx| {
		log.update(cx, |log, cx| {
			log.hidden = false;
			cx.notify();
		});
	});
	let shown = ops(&mut app);
	assert!(
		shown
			.iter()
			.any(|op| op.starts_with("ListScrollTo") && op.contains("row: 18, offset: 0.0")),
		"{shown:#?}"
	);
}

#[test]
fn a_list_that_follows_its_end_is_given_the_rows_at_its_end_as_it_is_reset() {
	let mut app = TestApp::new();
	let state = following(&mut app, 100);
	app.list_range(LIST, 2, 88..100);
	app.list_following(LIST, 2, 90..100, 0.);
	app.take_batches();

	app.update(|_| state.reset(50));

	let ops = ops(&mut app);
	let asked = [
		"ListWanted { node: NodeId(1), start: 38, end: 50 }",
		"ListScrollTo { node: NodeId(1), version: 4, row: 50, offset: 0.0 }",
	];
	assert!(
		asked.iter().all(|op| ops.contains(&(*op).to_owned())),
		"{ops:#?}"
	);
	assert!(state.is_following_tail());
}

#[test]
fn a_list_that_stopped_following_its_end_is_reset_to_its_start() {
	let mut app = TestApp::new();
	let state = following(&mut app, 100);
	app.list_following(LIST, 2, 90..100, 0.);
	app.take_batches();

	app.update(|_| {
		state.pause_following_tail();
		state.reset(50);
	});

	let ops = ops(&mut app);
	assert!(
		ops.contains(&"ListScrollToStart { node: NodeId(1), version: 4 }".to_owned()),
		"{ops:#?}"
	);
}

#[test]
fn a_list_that_follows_its_end_is_given_the_rows_at_its_end_as_all_its_rows_are_replaced() {
	let mut app = TestApp::new();
	let state = following(&mut app, 18);
	app.list_range(LIST, 2, 6..18);
	app.list_following(LIST, 2, 13..18, 4.);
	app.take_batches();

	app.update(|_| state.splice(0..18, 60));

	let ops = ops(&mut app);
	assert!(
		ops.contains(&"ListWanted { node: NodeId(1), start: 48, end: 60 }".to_owned()),
		"{ops:#?}"
	);
}

#[test]
#[should_panic(expected = "a list that follows its end has one lane")]
fn a_list_in_lanes_cannot_follow_its_end() {
	let mut app = TestApp::new();
	let state = ListState::new(18, ListAlignment::Top, px(0.));
	state.set_follow_mode(FollowMode::Tail);
	open_in_lanes(&mut app, &state, 2);
}
