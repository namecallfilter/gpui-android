//! A list shows the items of its state: the host is told where items come and go, and the rows
//! around a splice keep their nodes.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, DrivenValue, Environment, HostEvent, ListElement, ListScrollState,
	ListStateExt, NodeId, RefreshEvent, RefreshIndicator, TestApp, Timing,
};
use gpui::prelude::*;
use gpui::{
	App, Div, Entity, ListAlignment, ListOffset, ListState, Pixels, Window, WindowOptions, div,
	list, px, rgb, size, uniform_list,
};

/// The list of every [`Log`].
const LIST: NodeId = NodeId(1);

/// What was submitted when no batch was.
const NO_BATCHES: [[&str; 0]; 0] = [];
/// What a list was asked for that was asked for no items.
const NO_ITEMS: [usize; 0] = [];

/// Shows a list of the state `above` if it has one, then a list of its state unless it is hidden,
/// and keeps the items that this second list was asked to render. The second list is node 1 if
/// it was shown first.
struct Log {
	above: Option<ListState>,
	hidden: bool,
	lanes: u16,
	lane_gap: Pixels,
	content_padding: (Pixels, Pixels),
	animated: bool,
	state: ListState,
	asked_for: Vec<usize>,
}

impl Render for Log {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let render_item = cx.processor(|log: &mut Self, item: usize, _, _| {
			log.asked_for.push(item);
			format!("item {item}").into_any_element()
		});
		let log = list(self.state.clone(), render_item)
			.lanes(self.lanes)
			.lane_gap(self.lane_gap)
			.content_padding_across(self.content_padding.0, self.content_padding.1)
			.when(self.animated, ListElement::animated);
		let above = self.above.clone();
		let above = above.map(|state| list(state, |_, _, _| "above".into_any_element()));
		div()
			.children(above)
			.children((!self.hidden).then_some(log))
	}
}

/// Opens a window that shows a log of `state`.
fn open(app: &mut TestApp, state: &ListState) -> Entity<Log> {
	app.update(|cx| {
		let log = cx.new(|_| Log {
			above: None,
			hidden: false,
			lanes: 1,
			lane_gap: Pixels::ZERO,
			content_padding: (Pixels::ZERO, Pixels::ZERO),
			animated: false,
			state: state.clone(),
			asked_for: Vec::new(),
		});
		let root = log.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		log
	})
}

/// Changes the log and has it rendered again.
fn change(app: &mut TestApp, log: &Entity<Log>, change: impl FnOnce(&mut Log)) {
	app.update(|cx| {
		log.update(cx, |log, cx| {
			change(log);
			cx.notify();
		});
	});
}

/// The items that the list was asked to render since the last call.
fn asked_for(app: &mut TestApp, log: &Entity<Log>) -> Vec<usize> {
	app.update(|cx| log.update(cx, |log, _| mem::take(&mut log.asked_for)))
}

/// Makes the host's view 480 dp tall, which ten rows of the default estimate fill.
fn ten_rows_tall(app: &mut TestApp) {
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(480.));
		environment
	});
}

/// The ops of the batches submitted since the last call that are of lists.
fn list_ops(app: &mut TestApp) -> Vec<String> {
	let ops = batches(app).into_iter().flatten();
	ops.filter(|op| op.starts_with("List")).collect()
}

#[test]
fn a_list_has_the_items_of_its_state_and_renders_each_one_that_the_host_asks_for() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.list_range(LIST, 1, 7..9);
	assert_eq!(asked_for(&mut app, &log), [7, 8]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"item 7\"))] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"item 8\"))] }",
		"ListRows { node: NodeId(1), start: 7, rows: [NodeId(2), NodeId(3)] }",
	]]);
}

#[test]
fn a_list_that_is_aligned_to_the_bottom_tells_the_host_so() {
	let mut app = TestApp::new();
	let state = ListState::new(3, ListAlignment::Bottom, px(0.));
	open(&mut app, &state);

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"SetProps { node: NodeId(1), props: [Set(ListAlignment(Bottom))] }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 3 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_splice_reaches_the_host_without_a_notification_and_the_rows_around_it_keep_their_nodes() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &log);

	app.update(|_| state.splice(1..2, 3));

	assert_eq!(state.item_count(), 102);
	assert_eq!(
		asked_for(&mut app, &log),
		[0, 1, 2, 3, 4],
		"the item that was third is now fifth"
	);
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 1, removed: 1, inserted: 3 }",
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"item 1\"))] }",
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"item 2\"))] }",
		"Create { node: NodeId(7), kind: Text }",
		"SetProps { node: NodeId(7), props: [Set(Text(\"item 3\"))] }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"item 4\"))] }",
		"ListRows { node: NodeId(1), start: 1, rows: [NodeId(5), NodeId(6), NodeId(7)] }",
		"Delete { node: NodeId(3) }",
	]]);
}

#[test]
fn a_moved_item_keeps_its_node_and_the_rows_between_keep_theirs() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &log);

	app.update(|_| state.move_item(0, 2));

	assert_eq!(state.item_count(), 100);
	assert_eq!(asked_for(&mut app, &log), [0, 1, 2]);
	assert_eq!(
		batches(&mut app),
		[[
			"ListMove { node: NodeId(1), version: 2, from: 0, to: 2 }",
			"SetProps { node: NodeId(3), props: [Set(Text(\"item 0\"))] }",
			"SetProps { node: NodeId(4), props: [Set(Text(\"item 1\"))] }",
			"SetProps { node: NodeId(2), props: [Set(Text(\"item 2\"))] }",
		]],
		"the log renders each item by its number, so each node that moved shows another number"
	);
}

#[test]
fn a_move_that_brings_a_row_among_the_wanted_ones_gives_it_a_node_with_the_move() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &log);

	app.update(|_| state.move_item(50, 1));

	assert_eq!(
		asked_for(&mut app, &log),
		[0, 1, 2, 3],
		"the host still wants rows 0 to 2, and has the node of the one that went from 2 to 3"
	);
	assert_eq!(list_ops(&mut app), [
		"ListMove { node: NodeId(1), version: 2, from: 50, to: 1 }",
		"ListRows { node: NodeId(1), start: 1, rows: [NodeId(5)] }",
	]);
}

#[test]
fn an_animated_list_tells_the_host_so() {
	let mut app = TestApp::new();
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.take_batches();

	change(&mut app, &log, |log| log.animated = true);

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListAnimated(true))] }",
	]]);
}

#[test]
fn the_splices_of_one_turn_reach_the_host_in_the_order_they_were_made() {
	let mut app = TestApp::new();
	let state = ListState::new(10, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| {
		state.splice(10..10, 5);
		state.splice(0..2, 0);
		state.splice(3..3, 0);
	});

	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 10, removed: 0, inserted: 5 }",
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 2, inserted: 0 }",
	]]);
}

#[test]
fn the_rows_asked_for_before_the_host_ran_a_batch_are_those_that_its_splices_leave_in_turn() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.hold_acknowledgements();
	app.update(|_| {
		state.splice(2..3, 1);
		state.splice(1..1, 5);
	});
	app.take_batches();

	app.list_range(LIST, 1, 0..6);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});

	assert_eq!(
		asked_for(&mut app, &log),
		[0, 1, 2, 3],
		"the first splice leaves three rows, and the second one row and three that it inserts"
	);
}

#[test]
fn a_host_is_sent_the_splices_of_a_turn_only_once_it_ran_those_of_the_turn_before() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();
	app.hold_acknowledgements();
	app.update(|_| state.splice(0..60, 0));
	app.update(|_| state.splice(0..30, 0));
	assert_eq!(list_ops(&mut app), [
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 60, inserted: 0 }",
	]);

	app.list_range(LIST, 1, 80..100);
	app.list_scroll(LIST, 1, 80..90, 0.);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	assert_eq!(list_ops(&mut app), [
		"ListSplice { node: NodeId(1), version: 3, start: 0, removed: 30, inserted: 0 }",
	]);

	app.list_range(LIST, 2, 30..40);
	app.list_scroll(LIST, 2, 30..40, 0.);
}

#[test]
fn a_splice_leaves_the_rows_before_it_wanted_and_as_many_new_ones_as_were_wanted() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 10..13);
	app.list_scroll(LIST, 1, 10..13, 0.);
	asked_for(&mut app, &log);

	app.update(|_| state.splice(13..13, 5));
	assert_eq!(
		asked_for(&mut app, &log),
		[10, 11, 12, 13, 14, 15],
		"the splice starts right after the three wanted rows"
	);

	app.update(|_| state.splice(17..17, 1));
	assert_eq!(
		asked_for(&mut app, &log),
		[10, 11, 12, 13, 14, 15],
		"the splice starts after a row that is not wanted"
	);

	app.update(|_| state.splice(5..5, 20));
	assert_eq!(
		asked_for(&mut app, &log),
		[30, 31, 32, 33, 34, 35],
		"the splice starts before the wanted rows and leaves none wanted, so the host is given as \
		 many from the first row in sight on, which are the ones it has nodes for"
	);
}

#[test]
fn a_state_that_was_spliced_while_no_list_showed_it_is_shown_as_it_is() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	change(&mut app, &log, |log| log.hidden = true);
	app.take_batches();

	app.update(|_| state.splice(0..90, 0));
	assert_eq!(batches(&mut app), NO_BATCHES);

	change(&mut app, &log, |log| log.hidden = false);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 10 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]]);
}

#[test]
fn a_list_that_is_given_another_state_is_another_list() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 0..1);
	app.take_batches();

	let other = ListState::new(7, ListAlignment::Top, px(0.));
	change(&mut app, &log, |log| log.state = other.clone());
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: List }",
		"ListSplice { node: NodeId(3), version: 1, start: 0, removed: 0, inserted: 7 }",
		"SetChildren { node: NodeId(0), children: [NodeId(3)] }",
		"Delete { node: NodeId(1) }",
		"Delete { node: NodeId(2) }",
	]]);

	app.update(|_| {
		state.splice(0..1, 0);
		other.splice(7..7, 1);
	});
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(3), version: 2, start: 7, removed: 0, inserted: 1 }",
	]]);
}

#[test]
fn a_list_keeps_its_node_and_its_rows_when_another_list_comes_before_it() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 50..51);
	app.take_batches();

	let other = ListState::new(3, ListAlignment::Top, px(0.));
	change(&mut app, &log, |log| log.above = Some(other.clone()));

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: List }",
		"ListSplice { node: NodeId(3), version: 1, start: 0, removed: 0, inserted: 3 }",
		"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(1)] }",
	]]);
}

#[test]
fn lists_that_show_one_state_are_each_told_of_its_splices() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	change(&mut app, &log, |log| log.above = Some(state.clone()));
	app.take_batches();

	app.update(|_| state.splice(0..1, 0));
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 1, inserted: 0 }",
		"ListSplice { node: NodeId(2), version: 2, start: 0, removed: 1, inserted: 0 }",
	]]);

	// The two lists have one key, so the first of them has the node that the only list had.
	app.list_range(LIST, 2, 80..81);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"above\"))] }",
		"ListRows { node: NodeId(1), start: 80, rows: [NodeId(3)] }",
	]]);
}

#[test]
fn lists_that_show_one_state_are_each_scrolled_to_where_it_is_asked_to_scroll_to() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	change(&mut app, &log, |log| log.above = Some(state.clone()));
	app.take_batches();

	let scroll_top = ListOffset {
		item_ix: 40,
		offset_in_item: px(0.),
	};
	app.update(|_| state.scroll_to(scroll_top));
	assert_eq!(batches(&mut app), [[
		"ListScrollTo { node: NodeId(1), version: 2, row: 40, offset: 0.0 }",
		"ListScrollTo { node: NodeId(2), version: 2, row: 40, offset: 0.0 }",
	]]);
}

#[test]
fn a_state_that_is_reset_replaces_every_item() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	open(&mut app, &state);
	app.take_batches();

	app.update(|_| state.reset(5));

	assert_eq!(state.item_count(), 5);
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 100, inserted: 5 }",
		"ListScrollToStart { node: NodeId(1), version: 3 }",
	]]);
}

#[test]
fn a_new_list_is_given_the_rows_at_its_start_that_fill_the_window_and_as_many_again() {
	let mut app = TestApp::new();
	ten_rows_tall(&mut app);
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);

	assert_eq!(asked_for(&mut app, &log), Vec::from_iter(0..20));
	assert_eq!(list_ops(&mut app), [
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"ListWanted { node: NodeId(1), start: 0, end: 20 }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2), NodeId(3), NodeId(4), \
		 NodeId(5), NodeId(6), NodeId(7), NodeId(8), NodeId(9), NodeId(10), NodeId(11), \
		 NodeId(12), NodeId(13), NodeId(14), NodeId(15), NodeId(16), NodeId(17), NodeId(18), \
		 NodeId(19), NodeId(20), NodeId(21)] }",
	]);
}

#[test]
fn a_new_list_aligned_to_its_bottom_is_given_its_last_rows() {
	let mut app = TestApp::new();
	ten_rows_tall(&mut app);
	let state = ListState::new(100, ListAlignment::Bottom, px(0.));
	let log = open(&mut app, &state);

	assert_eq!(asked_for(&mut app, &log), Vec::from_iter(80..100));
}

#[test]
fn a_new_list_of_a_state_that_is_scrolled_is_given_the_rows_from_where_it_is() {
	let mut app = TestApp::new();
	ten_rows_tall(&mut app);
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	state.scroll_to(ListOffset {
		item_ix: 50,
		offset_in_item: px(10.),
	});
	let log = open(&mut app, &state);

	assert_eq!(asked_for(&mut app, &log), Vec::from_iter(50..70));
	let ops = list_ops(&mut app);
	assert_eq!(
		ops[ops.len() - 1],
		"ListScrollTo { node: NodeId(1), version: 2, row: 50, offset: 10.0 }"
	);
}

#[test]
fn a_list_that_is_reset_is_given_as_many_rows_at_its_start_as_the_host_wanted() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Bottom, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 96..100);
	app.list_at_start(LIST, 1, 98..100);
	asked_for(&mut app, &log);
	app.take_batches();

	app.update(|_| state.reset(10));

	assert_eq!(asked_for(&mut app, &log), [6, 7, 8, 9]);
	assert_eq!(list_ops(&mut app), [
		"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 100, inserted: 10 }",
		"ListWanted { node: NodeId(1), start: 6, end: 10 }",
		"ListRows { node: NodeId(1), start: 6, rows: [NodeId(6), NodeId(7), NodeId(8), \
		 NodeId(9)] }",
		"ListScrollToStart { node: NodeId(1), version: 3 }",
	]);
}

#[test]
fn rows_that_a_host_asks_for_before_it_is_given_rows_ahead_are_not_rendered() {
	let mut app = TestApp::new();
	let state = ListState::new(100, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.list_range(LIST, 1, 40..44);
	app.list_scroll(LIST, 1, 41..43, 0.);
	app.update(|_| state.reset(10));
	asked_for(&mut app, &log);

	app.list_range(LIST, 1, 38..42);
	assert_eq!(
		asked_for(&mut app, &log),
		NO_ITEMS,
		"the host asked before it ran the reset, from which on it wants the rows it was given"
	);
	app.list_range(LIST, 3, 0..4);
	assert_eq!(
		asked_for(&mut app, &log),
		NO_ITEMS,
		"the host was given those"
	);
	app.list_range(LIST, 3, 0..5);
	assert_eq!(asked_for(&mut app, &log), [4]);
}

#[test]
#[should_panic(expected = "a list aligned to its bottom has one lane")]
fn a_list_aligned_to_its_bottom_in_more_than_one_lane_panics() {
	let mut app = TestApp::new();
	let state = ListState::new(3, ListAlignment::Bottom, px(0.));
	let log = open(&mut app, &state);

	change(&mut app, &log, |log| log.lanes = 2);
}

#[test]
#[should_panic(expected = "a list of 3 items has no item 3 to move to 0")]
fn a_move_of_an_item_that_the_list_does_not_have_panics() {
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	state.move_item(3, 0);
}

#[test]
#[should_panic(expected = "a list of 3 items has no items 2..4 to replace")]
fn a_splice_of_items_that_the_list_does_not_have_panics() {
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	state.splice(2..4, 1);
}

#[test]
#[should_panic(expected = "a list has at most `i32::MAX` items")]
fn a_state_of_more_items_than_a_number_can_count_panics() {
	let state = ListState::new(1, ListAlignment::Top, px(0.));
	state.splice(1..1, usize::MAX);
}

#[test]
#[should_panic(expected = "a list has at most `i32::MAX` items")]
fn a_state_of_more_items_than_a_host_can_count_panics() {
	let state = ListState::new(0, ListAlignment::Top, px(0.));
	state.splice(0..0, 1 << 31);
}

/// Shows a list of 100 items, node 1, that the user can pull to refresh, and counts the pulls.
/// A pull has the list refresh if `starts` says so.
struct Pulled {
	state: ListState,
	horizontal: bool,
	refreshing: bool,
	starts: bool,
	pulls: usize,
}

impl Render for Pulled {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let refresh = cx.listener(|pulled: &mut Self, _: &RefreshEvent, _, cx| {
			pulled.pulls += 1;
			if pulled.starts {
				pulled.refreshing = true;
				cx.notify();
			}
		});
		let item = |item, _: &mut Window, _: &mut App| format!("item {item}").into_any_element();
		let list = list(self.state.clone(), item)
			.when(self.horizontal, ListElement::horizontal)
			.on_refresh(refresh)
			.refreshing(self.refreshing);
		div().child(list)
	}
}

/// Opens a window that shows a list that the user can pull to refresh, which starts to refresh
/// when it is pulled if `starts`.
fn open_pulled(app: &mut TestApp, starts: bool) -> Entity<Pulled> {
	app.update(|cx| {
		let pulled = cx.new(|_| Pulled {
			state: ListState::new(100, ListAlignment::Top, px(0.)),
			horizontal: false,
			refreshing: false,
			starts,
			pulls: 0,
		});
		let root = pulled.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		pulled
	})
}

#[test]
fn a_list_with_a_refresh_listener_can_be_pulled_and_shows_while_it_refreshes() {
	let mut app = TestApp::new();
	let pulled = open_pulled(&mut app, false);

	let opened = batches(&mut app).concat();
	assert!(
		opened
			.contains(&"SetProps { node: NodeId(1), props: [Set(ListRefreshable(true))] }".into()),
		"{opened:#?}"
	);
	app.update(|cx| {
		pulled.update(cx, |pulled, cx| {
			pulled.refreshing = true;
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListRefreshing(true))] }"
	]]);
}

/// How much lower than its top an [`Indicated`] list shows that it refreshes.
const OFFSET: Pixels = px(56.);
/// The color of the arrow and the spinner of an [`Indicated`] list.
const COLOR: u32 = 0x58_65f2;
/// The color of the circle of an [`Indicated`] list.
const CONTAINER_COLOR: u32 = 0x2b_2d31;
/// What accessibility services are told once an [`Indicated`] list starts to refresh.
const LABEL: &str = "Bringing new posts";

/// Shows a list of one item, node 1, which shows that it refreshes [`OFFSET`] lower and in
/// [`COLOR`] on [`CONTAINER_COLOR`], with services told [`LABEL`], while `indicated`.
struct Indicated {
	state: ListState,
	indicated: bool,
}

impl Render for Indicated {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let item = |item, _: &mut Window, _: &mut App| format!("item {item}").into_any_element();
		let list = list(self.state.clone(), item).when(self.indicated, |list| {
			list.refresh_offset(OFFSET)
				.refresh_color(rgb(COLOR))
				.refresh_container_color(rgb(CONTAINER_COLOR))
				.refresh_label(LABEL)
		});
		div().child(list)
	}
}

#[test]
fn a_list_tells_the_host_where_and_how_it_shows_that_it_refreshes_until_it_does_not() {
	let mut app = TestApp::new();
	let view = app.update(|cx| {
		let view = cx.new(|_| Indicated {
			state: ListState::new(1, ListAlignment::Top, px(0.)),
			indicated: false,
		});
		let root = view.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		view
	});
	app.take_batches();
	let mut indicate = |indicated| {
		app.update(|cx| {
			view.update(cx, |view, cx| {
				view.indicated = indicated;
				cx.notify();
			});
		});
		batches(&mut app)
	};

	assert_eq!(indicate(true), [[
		"SetProps { node: NodeId(1), props: [Set(ListRefreshOffset(56.0)), \
		 Set(ListRefreshColor(Some(Rgba(0x5865f2ff)))), \
		 Set(ListRefreshContainerColor(Some(Rgba(0x2b2d31ff)))), \
		 Set(ListRefreshLabel(\"Bringing new posts\"))] }"
	]]);
	assert_eq!(indicate(false), [[
		"SetProps { node: NodeId(1), props: [Reset(ListRefreshOffset), Reset(ListRefreshColor), \
		 Reset(ListRefreshContainerColor), Reset(ListRefreshLabel)] }"
	]]);
}

#[test]
fn a_pull_calls_the_listener_and_is_answered_after_what_the_listener_changed() {
	for (starts, answer) in [
		(false, vec!["ListRefreshed { node: NodeId(1) }"]),
		(true, vec![
			"SetProps { node: NodeId(1), props: [Set(ListRefreshing(true))] }",
			"ListRefreshed { node: NodeId(1) }",
		]),
	] {
		let mut app = TestApp::new();
		let pulled = open_pulled(&mut app, starts);
		app.take_batches();

		app.refresh_list(LIST);

		assert_eq!(app.update(|cx| pulled.read(cx).pulls), 1);
		assert_eq!(
			batches(&mut app),
			[answer],
			"when the pull starts a refresh: {starts}"
		);
	}
}

#[test]
#[should_panic = "a list that refreshes is vertical"]
fn a_horizontal_list_with_a_refresh_listener_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let pulled = cx.new(|_| Pulled {
			state: ListState::new(1, ListAlignment::Top, px(0.)),
			horizontal: true,
			refreshing: false,
			starts: false,
			pulls: 0,
		});
		cx.open_window(WindowOptions::default(), |_, _| pulled)
			.expect("the app has no window yet");
	});
	app.take_batches();
}

/// Shows a list of 100 items, node 1, that the user can pull to refresh, which moves `pull` if
/// it has one and draws `indicator`, and keeps the scroll states that it is told of while
/// `listened`.
struct Watched {
	state: ListState,
	pull: Option<Entity<DrivenValue>>,
	indicator: RefreshIndicator,
	listened: bool,
	scroll_states: Vec<ListScrollState>,
}

impl Render for Watched {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scrolled = cx.listener(|watched: &mut Self, state: &ListScrollState, _, _| {
			watched.scroll_states.push(*state);
		});
		let item = |item, _: &mut Window, _: &mut App| format!("item {item}").into_any_element();
		let list = list(self.state.clone(), item)
			.on_refresh(|_, _, _| {})
			.refresh_indicator(self.indicator)
			.when_some(self.pull.as_ref(), ListElement::refresh_pull)
			.when(self.listened, |list| list.on_scroll_state(scrolled));
		div().child(list)
	}
}

/// Opens a window that shows a [`Watched`] list that moves `pull`.
fn open_watched(app: &mut TestApp, pull: Option<Entity<DrivenValue>>) -> Entity<Watched> {
	app.update(|cx| {
		let watched = cx.new(|_| Watched {
			state: ListState::new(100, ListAlignment::Top, px(0.)),
			pull,
			indicator: RefreshIndicator::Material,
			listened: false,
			scroll_states: Vec::new(),
		});
		let root = watched.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		watched
	})
}

fn change_watched(app: &mut TestApp, watched: &Entity<Watched>, change: impl FnOnce(&mut Watched)) {
	app.update(|cx| {
		watched.update(cx, |watched, cx| {
			change(watched);
			cx.notify();
		});
	});
}

#[test]
fn a_list_has_the_host_report_its_scroll_states_while_it_has_a_listener_for_them() {
	let mut app = TestApp::new();
	let watched = open_watched(&mut app, None);
	let opened = batches(&mut app).concat();
	assert!(
		opened
			.iter()
			.all(|op| !op.contains("ListScrollStateReported")),
		"{opened:#?}"
	);

	change_watched(&mut app, &watched, |watched| watched.listened = true);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListScrollStateReported(true))] }"
	]]);
	for state in [
		ListScrollState::Dragging,
		ListScrollState::Settling,
		ListScrollState::Idle,
	] {
		app.change_list_scroll_state(LIST, state);
	}
	assert_eq!(app.update(|cx| watched.read(cx).scroll_states.clone()), [
		ListScrollState::Dragging,
		ListScrollState::Settling,
		ListScrollState::Idle
	]);

	change_watched(&mut app, &watched, |watched| watched.listened = false);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ListScrollStateReported)] }"
	]]);
}

#[test]
fn a_list_s_refresh_pull_is_given_to_the_host_before_the_list_and_goes_with_its_last_handle() {
	let mut app = TestApp::new();
	let pull = app.update(|cx| cx.new(DrivenValue::refresh_pull));
	let watched = open_watched(&mut app, Some(pull.clone()));

	let opened = batches(&mut app).concat();
	let created = opened
		.iter()
		.position(|op| op == "CreateValue { value: ValueId(0), number: 0.0, source: RefreshPull }");
	let named = opened
		.iter()
		.position(|op| op.contains("Set(ListRefreshValues([ValueId(0)]))"));
	assert!(
		created.is_some_and(|created| named.is_some_and(|named| created < named)),
		"{opened:#?}"
	);

	change_watched(&mut app, &watched, |watched| {
		watched.indicator = RefreshIndicator::Hidden;
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListRefreshIndicator(false))] }"
	]]);

	drop(pull);
	change_watched(&mut app, &watched, |watched| {
		watched.pull = None;
		watched.indicator = RefreshIndicator::Material;
	});
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(ListRefreshValues), \
		 Reset(ListRefreshIndicator)] }",
		"DeleteValue { value: ValueId(0) }",
	]);
}

#[test]
#[should_panic = "a list moves as it is pulled to refresh only a value that \
                  `DrivenValue::refresh_pull` made"]
fn a_refresh_pull_that_refresh_pull_did_not_make_panics() {
	let mut app = TestApp::new();
	let free = app.update(|cx| cx.new(|cx| DrivenValue::free(0., cx)));
	open_watched(&mut app, Some(free));
	app.take_batches();
}

/// Shows a list and a uniform list, nodes 1 and 2, that press `refreshing` while they show that
/// they refresh and are pulled as [`pulled_far`] says.
struct PulledFar {
	refreshing: Entity<DrivenValue>,
}

fn pulled_far<L: ListElement>(list: L, refreshing: &Entity<DrivenValue>) -> L {
	list.on_refresh(|_, _, _| {})
		.refresh_distance(px(96.))
		.refresh_limit(2.)
		.refresh_settle(Timing::spring(400., 1.))
		.refresh_presses(refreshing)
}

impl Render for PulledFar {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let state = ListState::new(0, ListAlignment::Top, px(0.));
		let list = list(state, |_, _, _| div().into_any_element());
		let uniform = uniform_list("uniform", 0, |_, _, _| Vec::<Div>::new());
		div()
			.child(pulled_far(list, &self.refreshing))
			.child(pulled_far(uniform, &self.refreshing))
	}
}

#[test]
fn both_kinds_of_list_tell_the_host_how_far_they_are_pulled_and_what_they_press() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let settle = Timing::spring(400., 1.);
		let refreshing = cx.new(|cx| DrivenValue::pressed(settle, settle, cx));
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| PulledFar { refreshing })
		})
		.expect("the app has no window yet");
	});

	let opened = batches(&mut app).concat();
	for node in [1, 2] {
		assert!(
			opened.contains(&format!(
				"SetProps {{ node: NodeId({node}), props: [Set(ListRefreshable(true)), \
				 Set(ListRefreshDistance(96.0)), Set(ListRefreshLimit(2.0)), \
				 Set(ListRefreshSettle(Some(Timing {{ kind: Spring, duration: 0.0, x1: 0.0, \
				 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 1.0, delay: 0.0 \
				 }}))), Set(ListRefreshPresses([ValueId(0)]))] }}"
			)),
			"{opened:#?}"
		);
	}
}

#[test]
#[should_panic = "a pull refreshes a list from a finite length above zero on"]
fn a_list_is_not_refreshed_by_a_pull_of_no_length() {
	let _ = list(ListState::new(0, ListAlignment::Top, px(0.)), |_, _, _| {
		div().into_any_element()
	})
	.refresh_distance(px(0.));
}

#[test]
#[should_panic = "a list's refresh pull goes up to a finite number of at least 1"]
fn a_list_s_refresh_pull_goes_up_to_where_letting_go_refreshes_it() {
	let _ = uniform_list("uniform", 0, |_, _, _| Vec::<Div>::new()).refresh_limit(0.9);
}

#[test]
fn a_list_sends_its_lane_gap_and_cross_axis_content_padding() {
	let mut app = TestApp::new();
	let state = ListState::new(0, ListAlignment::Top, px(0.));
	let log = open(&mut app, &state);
	app.take_batches();

	app.update(|cx| {
		log.update(cx, |log, cx| {
			log.lanes = 2;
			log.lane_gap = px(8.);
			log.content_padding = (px(12.), px(20.));
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListLanes(2)), Set(ListLaneGap(8.0)), \
		 Set(ListContentPaddingStart(12.0)), Set(ListContentPaddingEnd(20.0))] }",
	]]);
}
