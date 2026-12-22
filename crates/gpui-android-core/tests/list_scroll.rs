//! A state says where the host last had its list scrolled to and scrolls the list where it is
//! asked to, its scroll handler is told which items are in sight, and a host that comes later is
//! told to scroll the list to where it was.

mod batches;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Host, HostEvent, ListStateExt, NodeId, PointerPhase, TestApp,
};
use gpui::prelude::*;
use gpui::{
	Application, Bounds, Entity, ListAlignment, ListOffset, ListScrollEvent, ListState,
	MouseButton, Window, WindowOptions, div, list, px,
};

/// The list of every [`Log`].
const LIST: NodeId = NodeId(1);

/// Shows a list of its state unless it is hidden.
struct Log {
	hidden: bool,
	state: ListState,
}

impl Render for Log {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let log = list(self.state.clone(), |item, _, _| {
			format!("item {item}").into_any_element()
		});
		div().children((!self.hidden).then_some(log))
	}
}

/// Opens a window that shows a log of `state`.
fn open(app: &mut TestApp, state: &ListState) -> Entity<Log> {
	app.update(|cx| {
		let log = cx.new(|_| Log {
			hidden: false,
			state: state.clone(),
		});
		let root = log.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		log
	})
}

/// Hides the log's list, or shows it again.
fn hide(app: &mut TestApp, log: &Entity<Log>, hidden: bool) {
	app.update(|cx| {
		log.update(cx, |log, cx| {
			log.hidden = hidden;
			cx.notify();
		});
	});
}

/// Has a host that has none of the app's views take the place of the one attached.
fn attach_another(app: &mut TestApp, attached: u32) {
	app.send(HostEvent::Detached {
		attachment: AttachmentId(attached),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(attached + 1),
		window: None,
		environment: Box::default(),
	});
}

/// Keeps the events that the state's scroll handler is told of.
fn scroll_events(state: &ListState) -> Rc<RefCell<Vec<ListScrollEvent>>> {
	let events = Rc::new(RefCell::new(Vec::new()));
	let told = Rc::clone(&events);
	state.set_scroll_handler(move |event, _, _| told.borrow_mut().push(event.clone()));
	events
}

fn offset(item_ix: usize, offset_in_item: f32) -> ListOffset {
	ListOffset {
		item_ix,
		offset_in_item: px(offset_in_item),
	}
}

#[test]
fn a_list_is_at_its_start_until_the_host_says_otherwise() {
	let top = ListState::new(100, ListAlignment::Top, px(0.));
	assert_eq!(top.logical_scroll_top(), offset(0, 0.));
	top.splice(0..0, 5);
	assert_eq!(top.logical_scroll_top(), offset(0, 0.));

	let bottom = ListState::new(100, ListAlignment::Bottom, px(0.));
	assert_eq!(bottom.logical_scroll_top(), offset(100, 0.));
	bottom.splice(100..100, 1);
	assert_eq!(bottom.logical_scroll_top(), offset(101, 0.));
}

#[test]
fn a_move_moves_where_a_state_says_its_list_is_as_a_removal_and_then_an_insertion_would() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 40..52, 12.5);

	state.move_item(30, 60);
	assert_eq!(
		state.logical_scroll_top(),
		offset(39, 12.5),
		"an item before the first in sight went past it"
	);
	state.move_item(39, 70);
	assert_eq!(
		state.logical_scroll_top(),
		offset(39, 0.),
		"the first in sight went, and the next took its place"
	);
	state.move_item(80, 0);
	assert_eq!(state.logical_scroll_top(), offset(40, 0.));
}

#[test]
fn a_state_says_where_the_host_last_had_its_list() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Bottom, px(0.));
	open(&mut app, &state);

	app.list_scroll(LIST, 1, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(40, 12.5));

	app.list_at_start(LIST, 1, 88..100);
	assert_eq!(state.logical_scroll_top(), offset(100, 0.));
	assert_eq!(
		batches(&mut app).len(),
		1,
		"the host is sent the window, and nothing for what it tells of the list"
	);
}

#[test]
fn a_splice_moves_where_the_state_says_its_list_is() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 40..52, 12.5);

	state.splice(41..41, 3);
	assert_eq!(
		state.logical_scroll_top(),
		offset(40, 12.5),
		"the items come after the one at the top"
	);

	state.splice(0..10, 2);
	assert_eq!(
		state.logical_scroll_top(),
		offset(32, 12.5),
		"eight fewer items come before the one at the top"
	);

	state.splice(32..32, 1);
	assert_eq!(
		state.logical_scroll_top(),
		offset(33, 12.5),
		"an item comes right before the one at the top"
	);

	state.splice(30..34, 7);
	assert_eq!(
		state.logical_scroll_top(),
		offset(30, 0.),
		"the item at the top is replaced, and the first of the new ones has its place"
	);

	state.splice(28..30, 0);
	assert_eq!(
		state.logical_scroll_top(),
		offset(28, 0.),
		"the items right before the one at the top go"
	);
}

#[test]
fn the_scroll_handler_is_told_which_items_are_in_sight() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	open(&mut app, &state);
	assert_eq!(*events.borrow(), []);

	app.list_at_start(LIST, 1, 0..12);
	app.list_scroll(LIST, 1, 40..52, 12.5);

	assert_eq!(*events.borrow(), [
		ListScrollEvent {
			visible_range: 0..12,
			count: 100,
			is_scrolled: false,
			is_following_tail: false,
		},
		ListScrollEvent {
			visible_range: 40..52,
			count: 100,
			is_scrolled: true,
			is_following_tail: false,
		},
	]);
}

#[test]
fn a_host_that_has_yet_to_run_a_splice_is_taken_to_be_where_the_splice_leaves_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	open(&mut app, &state);
	// In the order the other way, the second splice comes after the row at the top.
	app.update(|_| {
		state.splice(0..0, 10);
		state.splice(45..55, 0);
	});

	app.list_scroll(LIST, 1, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(45, 0.));
	assert_eq!(*events.borrow(), [ListScrollEvent {
		visible_range: 45..57,
		count: 100,
		is_scrolled: true,
		is_following_tail: false,
	}]);

	app.list_scroll(LIST, 2, 40..52, 12.5);
	assert_eq!(
		state.logical_scroll_top(),
		offset(40, 12.5),
		"the host has run the splices"
	);

	app.update(|_| state.splice(0..95, 0));
	app.list_scroll(LIST, 2, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(0, 0.));
	assert_eq!(
		events.borrow().last(),
		Some(&ListScrollEvent {
			visible_range: 0..5,
			count: 5,
			is_scrolled: true,
			is_following_tail: false,
		}),
		"the list has fewer rows than the host had in sight"
	);
}

#[test]
fn where_a_host_has_a_list_is_taken_as_the_splices_the_list_has_yet_to_make_leave_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	let log = open(&mut app, &state);
	app.hold_acknowledgements();
	app.update(|_| state.splice(100..100, 1));
	app.take_batches();

	// The host has yet to apply the batch of the first splice, so the list waits to make the
	// second.
	app.update(|_| state.splice(0..0, 50));
	app.list_scroll(LIST, 1, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(90, 12.5));
	assert_eq!(*events.borrow(), [ListScrollEvent {
		visible_range: 90..102,
		count: 151,
		is_scrolled: true,
		is_following_tail: false,
	}]);

	// The list goes before it makes a splice that leaves it fewer rows than the host had before
	// the one in sight.
	app.update(|_| state.splice(0..151, 5));
	app.list_scroll(LIST, 1, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(0, 0.));
	hide(&mut app, &log, true);
	for seq in [2, 3] {
		app.send(HostEvent::Applied {
			attachment: AttachmentId(1),
			seq: BatchSeq(seq),
		});
	}
	app.take_batches();
	hide(&mut app, &log, false);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 5 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"ListScrollTo { node: NodeId(1), version: 2, row: 0, offset: 0.0 }",
	]]);
}

#[test]
fn where_a_host_had_a_list_before_it_scrolled_it_as_asked_is_dropped() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	open(&mut app, &state);

	app.update(|_| state.scroll_to(offset(40, 12.5)));
	app.list_at_start(LIST, 1, 0..12);
	assert_eq!(state.logical_scroll_top(), offset(40, 12.5));
	assert_eq!(*events.borrow(), []);

	app.list_scroll(LIST, 2, 40..52, 10.);
	assert_eq!(
		state.logical_scroll_top(),
		offset(40, 10.),
		"the host has scrolled the list"
	);
	assert_eq!(events.borrow().len(), 1);

	// The host has yet to apply the batch of the splice, so the list waits to be asked to
	// scroll.
	app.hold_acknowledgements();
	app.update(|_| state.splice(100..100, 1));
	app.update(|_| state.scroll_to(offset(10, 0.)));
	app.list_scroll(LIST, 2, 60..72, 0.);
	assert_eq!(state.logical_scroll_top(), offset(10, 0.));
	assert_eq!(events.borrow().len(), 1);

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});
	app.take_batches();
	attach_another(&mut app, 1);
	let attached = batches(&mut app).concat();
	assert_eq!(
		attached[3],
		"ListScrollTo { node: NodeId(1), version: 5, row: 10, offset: 0.0 }"
	);
}

#[test]
fn a_host_that_has_run_the_splices_of_a_list_and_has_yet_to_scroll_it_asks_for_the_rows_it_names() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.update(|_| state.splice(1..1, 10));
	app.update(|_| state.scroll_to(offset(40, 0.)));
	app.take_batches();

	app.list_range(LIST, 2, 0..3);
	let given = batches(&mut app).concat();
	assert_eq!(
		given.last().expect("the host is given rows"),
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2), NodeId(3), NodeId(4)] }"
	);
}

#[test]
fn a_host_that_attaches_later_is_told_to_scroll_the_list_to_where_it_was() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 40..52, 12.5);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.update(|_| state.splice(0..0, 5));
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 0, inserted: 105 }",
		"ListScrollTo { node: NodeId(1), version: 3, row: 45, offset: 12.5 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.list_at_start(LIST, 3, 0..12);
	attach_another(&mut app, 2);
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: List }",
			"ListSplice { node: NodeId(1), version: 3, start: 0, removed: 0, inserted: 105 }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"a list at its start is where a host starts it"
	);
}

#[test]
fn a_list_that_starts_to_show_a_state_is_scrolled_to_where_the_state_is() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_scroll(LIST, 1, 40..52, 12.5);
	hide(&mut app, &log, true);
	app.update(|_| state.splice(0..0, 5));
	app.take_batches();

	hide(&mut app, &log, false);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 105 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"ListScrollTo { node: NodeId(1), version: 2, row: 45, offset: 12.5 }",
	]]);

	attach_another(&mut app, 1);
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: List }",
			"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 0, inserted: 105 }",
			"ListScrollTo { node: NodeId(1), version: 3, row: 45, offset: 12.5 }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"the list is where it was told to scroll to until a host says otherwise"
	);
}

#[test]
fn a_state_that_is_scrolled_before_a_list_shows_it_has_the_list_start_there() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	state.scroll_to(offset(40, 12.5));
	open(&mut app, &state);

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
		"ListScrollTo { node: NodeId(1), version: 2, row: 40, offset: 12.5 }",
	]]);

	let mut app = TestApp::new();
	let empty = ListState::new(0, ListAlignment::Top, px(0.));
	empty.scroll_to(offset(0, 0.));
	open(&mut app, &empty);

	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: List }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
			"ListScrollTo { node: NodeId(1), version: 1, row: 0, offset: 0.0 }",
		]],
		"a state that has no items"
	);
}

#[test]
fn a_list_is_scrolled_to_where_its_state_is_asked_to_scroll_to() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| state.scroll_to(offset(40, 12.5)));
	assert_eq!(state.logical_scroll_top(), offset(40, 12.5));
	assert_eq!(batches(&mut app), [[
		"ListScrollTo { node: NodeId(1), version: 2, row: 40, offset: 12.5 }",
	]]);

	app.update(|_| state.scroll_to(offset(99, 3.)));
	assert_eq!(batches(&mut app), [[
		"ListScrollTo { node: NodeId(1), version: 3, row: 99, offset: 3.0 }",
	]]);

	for (version, past_the_last) in [(4, 100), (5, usize::MAX)] {
		app.update(|_| state.scroll_to(offset(past_the_last, 3.)));
		assert_eq!(state.logical_scroll_top(), offset(100, 0.));
		assert_eq!(batches(&mut app), [[format!(
			"ListScrollTo {{ node: NodeId(1), version: {version}, row: 100, offset: 0.0 }}"
		)]]);
	}

	app.update(|_| state.scroll_to_end());
	assert_eq!(batches(&mut app), [[
		"ListScrollTo { node: NodeId(1), version: 6, row: 100, offset: 0.0 }"
	]]);

	attach_another(&mut app, 1);
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: List }",
			"ListSplice { node: NodeId(1), version: 6, start: 0, removed: 0, inserted: 100 }",
			"ListScrollTo { node: NodeId(1), version: 7, row: 100, offset: 0.0 }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"the list is where it was asked to scroll to until a host says otherwise"
	);
}

#[test]
fn a_list_glides_to_where_its_state_is_asked_to_animate_a_scroll_to_and_the_state_follows_the_host()
{
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 10..22, 0.);
	app.take_batches();

	app.update(|_| state.animate_scroll_to(offset(40, 12.5)));
	assert_eq!(batches(&mut app), [[
		"ListAnimateScrollTo { node: NodeId(1), version: 2, row: 40, offset: 12.5 }",
	]]);
	assert_eq!(state.logical_scroll_top(), offset(40, 12.5));

	app.list_scroll(LIST, 2, 25..37, 3.);
	assert_eq!(
		state.logical_scroll_top(),
		offset(25, 3.),
		"the host tells where the list is as it moves"
	);
	app.list_scroll(LIST, 2, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(40, 12.5));
	let told: Vec<_> = events
		.borrow()
		.iter()
		.map(|event| event.visible_range.clone())
		.collect();
	assert_eq!(told, [10..22, 25..37, 40..52]);

	app.update(|_| state.animate_scroll_to_end());
	assert_eq!(batches(&mut app), [[
		"ListAnimateScrollTo { node: NodeId(1), version: 3, row: 100, offset: 0.0 }"
	]]);
	app.update(|_| state.animate_scroll_to_reveal_item(usize::MAX));
	assert_eq!(batches(&mut app), [[
		"ListAnimateReveal { node: NodeId(1), version: 4, row: 100, at: Nearest }"
	]]);

	attach_another(&mut app, 1);
	assert_eq!(
		batches(&mut app).concat()[3],
		"ListScrollTo { node: NodeId(1), version: 5, row: 100, offset: 0.0 }",
		"a host that comes later jumps to where the list was asked to go"
	);
}

#[test]
fn an_animated_scroll_back_to_the_top_leaves_the_state_at_its_start() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 60..72, 4.);
	app.take_batches();

	app.update(|_| state.animate_scroll_to(ListOffset::default()));
	assert_eq!(batches(&mut app), [[
		"ListAnimateScrollTo { node: NodeId(1), version: 2, row: 0, offset: 0.0 }",
	]]);
	app.list_scroll(LIST, 2, 20..32, 8.);
	app.list_at_start(LIST, 2, 0..12);
	assert_eq!(state.logical_scroll_top(), offset(0, 0.));
	assert_eq!(
		events.borrow().last().map(|event| event.is_scrolled),
		Some(false)
	);
}

#[test]
fn a_list_glides_once_it_is_spliced_to_where_the_splices_leave_what_was_asked_for() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| {
		state.animate_scroll_to(offset(40, 12.5));
		state.splice(0..0, 10);
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 0, inserted: 10 }",
		"ListAnimateScrollTo { node: NodeId(1), version: 3, row: 50, offset: 12.5 }",
	]]);

	app.update(|_| {
		state.animate_scroll_to_reveal_item(40);
		state.splice(0..0, 10);
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 4, start: 0, removed: 0, inserted: 10 }",
		"ListAnimateReveal { node: NodeId(1), version: 5, row: 50, at: Nearest }",
	]]);
}

#[test]
fn a_list_that_starts_to_show_a_state_asked_to_animate_a_scroll_goes_there_at_once() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	state.animate_scroll_to(offset(40, 12.5));
	open(&mut app, &state);
	assert_eq!(
		batches(&mut app).concat().last().map(String::as_str),
		Some("ListScrollTo { node: NodeId(1), version: 2, row: 40, offset: 12.5 }")
	);

	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	state.animate_scroll_to_reveal_item(40);
	open(&mut app, &state);
	assert_eq!(
		batches(&mut app).concat().last().map(String::as_str),
		Some("ListReveal { node: NodeId(1), version: 2, row: 40, at: Nearest }")
	);
}

#[test]
fn a_list_is_scrolled_once_it_is_spliced_to_where_the_splices_leave_what_was_asked_for() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| {
		state.scroll_to(offset(40, 12.5));
		state.splice(0..0, 10);
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 0, inserted: 10 }",
		"ListScrollTo { node: NodeId(1), version: 3, row: 50, offset: 12.5 }",
	]]);

	app.update(|_| {
		state.splice(0..0, 10);
		state.scroll_to(offset(40, 12.5));
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 4, start: 0, removed: 0, inserted: 10 }",
		"ListScrollTo { node: NodeId(1), version: 5, row: 40, offset: 12.5 }",
	]]);
}

#[test]
fn a_splice_between_a_scroll_and_its_report_leaves_the_list_where_the_host_scrolled_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.update(|_| state.scroll_to(offset(40, 12.5)));
	app.take_batches();
	app.hold_acknowledgements();

	// The host moves where it was asked to scroll the list as the splice moves the row.
	app.update(|_| state.splice(0..0, 10));
	assert_eq!(state.logical_scroll_top(), offset(50, 12.5));
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 3, start: 0, removed: 0, inserted: 10 }"
	]]);

	// The list was scrolled before the host ran the splice.
	app.list_scroll(LIST, 2, 70..82, 5.);
	assert_eq!(state.logical_scroll_top(), offset(80, 5.));
	app.update(|_| state.splice(0..0, 10));
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});
	assert_eq!(state.logical_scroll_top(), offset(90, 5.));
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 4, start: 0, removed: 0, inserted: 10 }"
	]]);
}

#[test]
fn a_state_that_is_reset_shows_its_list_from_its_start_whatever_rows_come() {
	let alignments = [
		(ListAlignment::Top, 0, 0, 0..12),
		(ListAlignment::Bottom, 55, 65, 53..65),
	];
	for (alignment, start, end, in_sight) in alignments {
		let mut app = TestApp::new();
		let state = ListState::new(100, alignment, px(0.));
		open(&mut app, &state);
		app.list_scroll(LIST, 1, 40..52, 12.5);
		app.take_batches();

		// A row that comes before the first leaves the list at its start.
		app.update(|_| {
			state.reset(50);
			state.splice(0..0, 5);
		});
		assert_eq!(state.logical_scroll_top(), offset(start, 0.));
		let ops = batches(&mut app).concat();
		let scroll = "ListScrollToStart { node: NodeId(1), version: 3 }";
		assert_eq!(
			ops.last().map(String::as_str),
			Some(scroll),
			"{alignment:?}"
		);

		// Rows that come before the first and after the last before the host has the list at its
		// start leave it there too: the host keeps a list at its start, and is not asked again.
		app.update(|_| {
			state.splice(0..0, 5);
			state.splice(60..60, 5);
		});
		assert_eq!(state.logical_scroll_top(), offset(end, 0.));
		assert_eq!(
			batches(&mut app),
			[[
				"ListSplice { node: NodeId(1), version: 4, start: 0, removed: 0, inserted: 5 }",
				"ListSplice { node: NodeId(1), version: 4, start: 60, removed: 0, inserted: 5 }",
			]],
			"{alignment:?}: the list is not asked again"
		);
		app.list_at_start(LIST, 4, in_sight);
		assert_eq!(state.logical_scroll_top(), offset(end, 0.));

		attach_another(&mut app, 1);
		let ops = batches(&mut app).concat();
		let scrolls = ops.iter().filter(|op| op.starts_with("ListScrollTo"));
		assert_eq!(
			scrolls.count(),
			0,
			"{alignment:?}: a host starts a list at its start"
		);
	}
}

#[test]
fn a_scroll_handler_splices_the_state_and_sets_the_handler_that_follows_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();
	let told = Rc::new(RefCell::new(Vec::new()));
	state.set_scroll_handler({
		let (state, told) = (state.clone(), Rc::clone(&told));
		move |event, _, _| {
			told.borrow_mut().push("the first");
			state.splice(0..event.visible_range.start, 0);
			let told = Rc::clone(&told);
			state.set_scroll_handler(move |_, _, _| told.borrow_mut().push("the second"));
		}
	});

	app.list_scroll(LIST, 1, 40..52, 12.5);
	assert_eq!(state.logical_scroll_top(), offset(0, 12.5));
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 40, inserted: 0 }",
	]]);

	app.list_scroll(LIST, 2, 0..12, 20.);
	assert_eq!(*told.borrow(), ["the first", "the second"]);
}

#[test]
fn what_a_host_tells_of_a_list_that_is_gone_is_dropped() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let events = scroll_events(&state);
	let log = open(&mut app, &state);
	hide(&mut app, &log, true);

	app.list_scroll(LIST, 1, 40..52, 12.5);

	assert_eq!(state.logical_scroll_top(), offset(0, 0.));
	assert_eq!(*events.borrow(), []);
}

#[test]
#[should_panic(expected = "the host has the row 101 in sight of a list that has 100 rows")]
fn a_host_that_has_a_row_in_sight_that_the_list_does_not_have_panics() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);

	app.list_scroll(LIST, 1, 101..102, 0.);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad that is node 1 and a list that is node 2. A mouse down on the pad waits at the gate, so
/// the test decides what is on the app's queue when the app comes back to it.
struct GatedLog {
	state: ListState,
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for GatedLog {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|log, _, _, _| {
				log.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				log.gate.recv().expect("the test opens the gate");
			}),
		);
		let log = list(self.state.clone(), |_, _, _| div().into_any_element());
		div().child(pad).child(log)
	}
}

#[test]
fn an_app_that_is_behind_is_told_only_of_where_the_host_last_had_the_list() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			let state = ListState::new(100, ListAlignment::Top, px(0.));
			let scrolled = log_sender.clone();
			state.set_scroll_handler(move |event, _, _| {
				scrolled
					.send(format!("{:?}", event.visible_range))
					.expect("the test outlives the app");
			});
			cx.open_window(WindowOptions::default(), |_, cx| {
				cx.new(|_| GatedLog {
					state,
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
	let scroll_to = |first: u32| {
		send(HostEvent::ListScroll {
			attachment: ATTACHMENT,
			node: NodeId(2),
			version: 1,
			first,
			end: first + 12,
			offset: 0.,
			at_start: false,
			at_end: None,
			following: false,
			bounds: Bounds::default(),
			rows: vec![None; 12],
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

	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(1)),
		phase: PointerPhase::Down,
		under: Vec::new(),
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	scroll_to(10);
	scroll_to(20);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "20..32");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}

#[test]
fn a_list_reveals_the_item_that_its_state_is_asked_to_reveal_and_the_state_says_where_once_the_host_does()
 {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.list_scroll(LIST, 1, 10..22, 0.);
	app.take_batches();

	app.update(|_| state.scroll_to_reveal_item(40));
	assert_eq!(batches(&mut app), [[
		"ListReveal { node: NodeId(1), version: 2, row: 40, at: Nearest }"
	]]);
	assert_eq!(
		state.logical_scroll_top(),
		offset(10, 0.),
		"the host has yet to say where that took the list"
	);

	app.list_scroll(LIST, 1, 12..24, 0.);
	assert_eq!(
		state.logical_scroll_top(),
		offset(10, 0.),
		"the host scrolled the list before it revealed the item"
	);
	app.list_scroll(LIST, 2, 29..41, 5.);
	assert_eq!(state.logical_scroll_top(), offset(29, 5.));

	app.update(|_| state.scroll_to_reveal_item(usize::MAX));
	assert_eq!(
		batches(&mut app),
		[["ListReveal { node: NodeId(1), version: 3, row: 100, at: Nearest }"]],
		"an item past the last is the end of the list"
	);
}

#[test]
fn a_list_reveals_the_item_its_state_was_asked_to_reveal_where_the_splices_since_moved_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	state.scroll_to_reveal_item(40);
	state.splice(0..0, 10);
	let log = open(&mut app, &state);
	let ops = batches(&mut app).concat();
	assert_eq!(
		ops.last().map(String::as_str),
		Some("ListReveal { node: NodeId(1), version: 2, row: 50, at: Nearest }"),
		"a list that starts to show the state reveals the item"
	);

	app.update(|_| {
		state.scroll_to_reveal_item(40);
		state.splice(0..0, 10);
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 3, start: 0, removed: 0, inserted: 10 }",
		"ListReveal { node: NodeId(1), version: 4, row: 50, at: Nearest }",
	]]);

	app.list_scroll(LIST, 4, 39..51, 2.);
	hide(&mut app, &log, true);
	app.take_batches();
	hide(&mut app, &log, false);
	let ops = batches(&mut app).concat();
	assert_eq!(
		ops.last().map(String::as_str),
		Some("ListScrollTo { node: NodeId(1), version: 2, row: 39, offset: 2.0 }"),
		"once the host says where the list is, a list that starts to show the state starts there"
	);
}
