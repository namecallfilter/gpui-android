//! A list's state and a uniform list's handle say where the host last laid the list and its items
//! out, and a state scrolls its list by a distance from there.

mod batches;

use std::ops::Range;

use batches::batches;
use gpui::android::{NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Entity, FollowMode, ListAlignment, ListOffset, ListState, Pixels,
	UniformListScrollHandle, Window, WindowOptions, bounds, div, list, point, px, size,
	uniform_list,
};

/// The list of every [`Log`] and [`Feed`].
const LIST: NodeId = NodeId(1);

/// What was submitted when no op was.
const NO_OPS: [&str; 0] = [];

/// Shows a list of its state.
struct Log {
	state: ListState,
}

impl Render for Log {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child(list(self.state.clone(), |item, _, _| {
			format!("item {item}").into_any_element()
		}))
	}
}

/// Shows a uniform list of 40 rows that tracks its handle.
struct Feed {
	handle: UniformListScrollHandle,
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = |rows: Range<usize>, _: &mut Window, _: &mut App| {
			rows.map(|row| format!("row {row}")).collect::<Vec<_>>()
		};
		div().child(uniform_list("feed", 40, rows).track_scroll(&self.handle))
	}
}

/// Opens a window that shows a log of a state of `items` items, whose host has had its first
/// batch, and returns the state.
fn open(app: &mut TestApp, items: usize) -> ListState {
	let state = ListState::new(items, ListAlignment::Top, px(0.));
	open_state(app, &state);
	state
}

fn open_state(app: &mut TestApp, state: &ListState) -> Entity<Log> {
	let log = app.update(|cx| {
		let log = cx.new(|_| Log {
			state: state.clone(),
		});
		let root = log.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		log
	});
	app.take_batches();
	log
}

/// Where the list is in the window: 300 dp tall, 100 dp from its top.
fn viewport() -> Bounds<Pixels> {
	bounds(point(px(0.), px(100.)), size(px(360.), px(300.)))
}

/// Rows 50 dp tall that fill [`viewport`], the first of them `offset` above its top.
fn rows(offset: f32) -> Vec<Bounds<Pixels>> {
	let mut rows = Vec::new();
	let mut top = 100. - offset;
	while top < 400. {
		rows.push(bounds(point(px(0.), px(top)), size(px(360.), px(50.))));
		top += 50.;
	}
	rows
}

/// The ops of the batches submitted since the last call, in order.
fn ops(app: &mut TestApp) -> Vec<String> {
	batches(app).concat()
}

/// The ops since the last call that scroll the list, in order.
fn scrolls(app: &mut TestApp) -> Vec<String> {
	let mut ops = ops(app);
	ops.retain(|op| op.starts_with("ListScroll"));
	ops
}

#[test]
fn a_state_tells_nothing_of_where_its_items_are_until_a_host_lays_its_list_out() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);

	assert_eq!(state.viewport_bounds(), Bounds::default());
	assert_eq!(state.bounds_for_item(0), None);
	assert_eq!(state.is_scrolled_to_end(), None);
	assert_eq!(state.item_is_above_viewport(0), None);
	assert_eq!(state.item_is_below_viewport(30), None);
}

#[test]
fn a_state_has_the_bounds_of_its_list_and_of_the_items_in_sight() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);

	app.list_laid_out(LIST, 1, 4, viewport(), &rows(20.), Some(false));

	assert_eq!(state.viewport_bounds(), viewport());
	assert_eq!(
		state.bounds_for_item(4),
		Some(bounds(point(px(0.), px(80.)), size(px(360.), px(50.))))
	);
	assert_eq!(
		state.bounds_for_item(10),
		Some(bounds(point(px(0.), px(380.)), size(px(360.), px(50.))))
	);
	assert_eq!(
		state.bounds_for_item(3),
		None,
		"out of sight before the list"
	);
	assert_eq!(
		state.bounds_for_item(11),
		None,
		"out of sight after the list"
	);
	assert_eq!(
		state.bounds_for_item(40),
		None,
		"an item the list does not have"
	);
	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 4,
		offset_in_item: px(20.),
	});
}

#[test]
fn an_item_is_above_or_below_the_list_by_where_it_is_among_those_in_sight() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	let mut in_sight = rows(20.);
	// Row 6 ends where the list starts, as a row of a lane that a staggered list has scrolled
	// further would.
	in_sight[2] = bounds(point(px(0.), px(40.)), size(px(180.), px(60.)));
	app.list_laid_out(LIST, 1, 4, viewport(), &in_sight, Some(false));

	let above = |ix| state.item_is_above_viewport(ix);
	let below = |ix| state.item_is_below_viewport(ix);
	assert_eq!(
		(above(0), above(3), above(4), above(6), above(10), above(11)),
		(
			Some(true),
			Some(true),
			Some(false),
			Some(true),
			Some(false),
			Some(false)
		)
	);
	assert_eq!(
		(below(3), below(4), below(10), below(11), below(39)),
		(
			Some(false),
			Some(false),
			Some(false),
			Some(true),
			Some(true)
		)
	);
	assert_eq!((above(40), below(40)), (None, None));
}

#[test]
fn a_splice_leaves_where_the_items_are_unknown_until_the_host_tells_again() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(0.), Some(false));

	app.update(|_| state.splice(0..0, 2));

	assert_eq!(state.bounds_for_item(6), None);
	assert_eq!(state.item_is_below_viewport(30), None);
	assert_eq!(
		state.item_is_above_viewport(5),
		Some(true),
		"the items before the first in sight moved with it"
	);
	assert_eq!(state.viewport_bounds(), viewport());

	app.take_batches();
	app.list_laid_out(LIST, 2, 6, viewport(), &rows(0.), Some(false));
	assert_eq!(
		state.bounds_for_item(6),
		Some(bounds(point(px(0.), px(100.)), size(px(360.), px(50.))))
	);
}

#[test]
fn a_report_of_a_list_before_a_splice_tells_no_bounds_by_the_items_numbers() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.update(|_| state.splice(0..0, 2));
	app.take_batches();

	app.list_laid_out(LIST, 1, 4, viewport(), &rows(0.), Some(false));

	assert_eq!(state.bounds_for_item(4), None);
	assert_eq!(state.bounds_for_item(6), None);
	assert_eq!(state.item_is_above_viewport(5), Some(true));
	assert_eq!(state.viewport_bounds(), viewport());
}

#[test]
fn a_state_is_scrolled_to_its_end_as_the_host_last_told() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);

	app.list_laid_out(LIST, 1, 34, viewport(), &rows(0.), Some(true));
	assert_eq!(state.is_scrolled_to_end(), Some(true));

	app.list_laid_out(LIST, 1, 20, viewport(), &rows(0.), Some(false));
	assert_eq!(state.is_scrolled_to_end(), Some(false));

	app.list_laid_out(LIST, 1, 0, viewport(), &rows(0.), None);
	assert_eq!(
		state.is_scrolled_to_end(),
		None,
		"the items fit in the list"
	);
}

#[test]
fn scroll_by_has_the_host_scroll_the_list_from_where_it_is() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(20.), Some(false));

	app.update(|_| {
		state.scroll_by(px(100.));
		state.scroll_by(px(20.));
	});

	assert_eq!(ops(&mut app), [
		"ListScrollBy { node: NodeId(1), distance: 120.0 }"
	]);
	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 4,
		offset_in_item: px(140.),
	});
}

#[test]
fn a_list_scrolled_by_a_distance_before_each_report_still_tells_where_it_is() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(0.), Some(false));

	for frame in 1..4_u8 {
		let reported = 10. * f32::from(frame - 1);
		let told = rows(reported);
		app.update(|_| state.scroll_by(px(10.)));
		app.list_laid_out(LIST, 1, 4, viewport(), &told, Some(frame == 3));

		assert_eq!(state.logical_scroll_top().offset_in_item, px(reported));
		assert_eq!(state.bounds_for_item(4), Some(told[0]));
		assert_eq!(state.is_scrolled_to_end(), Some(frame == 3));
	}
}

#[test]
fn scroll_by_scrolls_from_where_the_list_was_last_asked_to_scroll_to() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(0.), Some(false));

	app.update(|_| {
		state.scroll_by(px(500.));
		state.scroll_to(ListOffset {
			item_ix: 12,
			offset_in_item: px(10.),
		});
		state.scroll_by(px(-30.));
	});

	assert_eq!(ops(&mut app), [
		"ListScrollTo { node: NodeId(1), version: 2, row: 12, offset: 10.0 }",
		"ListScrollBy { node: NodeId(1), distance: -30.0 }"
	]);
	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 12,
		offset_in_item: px(-20.),
	});
}

#[test]
fn scroll_by_scrolls_a_list_at_its_top_from_its_top_whatever_comes_there() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_at_start(LIST, 1, 0..6);

	app.update(|_| {
		state.splice(0..0, 10);
		state.scroll_by(px(100.));
	});

	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 0,
		offset_in_item: px(100.),
	});
}

#[test]
fn a_list_at_its_top_that_is_scrolled_by_a_distance_keeps_that_place_as_rows_come_before_it() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_at_start(LIST, 1, 0..6);

	app.update(|_| {
		state.scroll_by(px(100.));
		state.splice(0..0, 10);
	});

	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 10,
		offset_in_item: px(100.),
	});
	assert_eq!(scrolls(&mut app), [
		"ListScrollTo { node: NodeId(1), version: 3, row: 10, offset: 100.0 }"
	]);
}

#[test]
fn scroll_by_scrolls_a_list_at_its_bottom_from_its_first_item_in_sight() {
	let mut app = TestApp::new();
	let state = ListState::new(40, ListAlignment::Bottom, px(0.));
	open_state(&mut app, &state);
	app.list_at_start(LIST, 1, 34..40);
	assert_eq!(state.logical_scroll_top().item_ix, 40);

	app.update(|_| state.scroll_by(px(-50.)));

	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 34,
		offset_in_item: px(-50.),
	});
}

#[test]
fn scroll_by_toward_the_start_stops_a_list_following_its_end() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.update(|_| state.set_follow_mode(FollowMode::Tail));
	app.take_batches();
	app.list_following(LIST, 2, 34..40, 0.);

	app.update(|_| state.scroll_by(px(30.)));
	assert!(state.is_following_tail());
	assert_eq!(
		ops(&mut app),
		NO_OPS,
		"a list that follows its end stays there"
	);

	app.update(|_| state.scroll_by(px(-30.)));
	assert!(!state.is_following_tail());
	assert_eq!(ops(&mut app), [
		"ListScrollBy { node: NodeId(1), distance: -30.0 }"
	]);
}

#[test]
fn a_list_scrolled_away_from_its_end_stays_there_as_rows_come_after_it() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.update(|_| state.set_follow_mode(FollowMode::Tail));
	app.take_batches();
	app.list_following(LIST, 2, 34..40, 0.);

	app.update(|_| {
		state.scroll_by(px(-30.));
		state.splice(40..40, 1);
	});

	assert_eq!(state.logical_scroll_top(), ListOffset {
		item_ix: 34,
		offset_in_item: px(-30.),
	});
	assert_eq!(scrolls(&mut app), [
		"ListScrollTo { node: NodeId(1), version: 4, row: 34, offset: -30.0 }"
	]);
}

#[test]
fn a_list_paused_at_its_bottom_that_is_scrolled_by_a_distance_keeps_that_place() {
	let mut app = TestApp::new();
	let state = ListState::new(40, ListAlignment::Bottom, px(0.));
	open_state(&mut app, &state);
	app.update(|_| state.set_follow_mode(FollowMode::Tail));
	app.take_batches();
	app.list_at_start(LIST, 2, 34..40);

	app.update(|_| {
		state.pause_following_tail();
		state.scroll_by(px(-100.));
		state.splice(40..40, 1);
	});

	assert_eq!(scrolls(&mut app), [
		"ListScrollTo { node: NodeId(1), version: 4, row: 34, offset: -100.0 }"
	]);
}

#[test]
fn a_list_away_from_its_ends_scrolls_by_a_distance_from_where_it_is_as_rows_change() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(10.), Some(false));

	app.update(|_| {
		state.scroll_by(px(100.));
		state.splice(40..40, 1);
	});

	assert_eq!(scrolls(&mut app), [
		"ListScrollBy { node: NodeId(1), distance: 100.0 }"
	]);
}

#[test]
fn a_reset_list_scrolls_by_a_distance_from_the_end_it_starts_at() {
	let mut app = TestApp::new();
	let state = ListState::new(40, ListAlignment::Bottom, px(0.));
	open_state(&mut app, &state);
	app.list_at_start(LIST, 1, 34..40);

	app.update(|_| {
		state.reset(50);
		state.scroll_by(px(-100.));
		state.splice(50..50, 1);
	});

	assert_eq!(scrolls(&mut app), [
		"ListScrollToStart { node: NodeId(1), version: 3 }",
		"ListScrollBy { node: NodeId(1), distance: -100.0 }"
	]);
}

#[test]
fn scroll_by_nothing_asks_nothing() {
	let mut app = TestApp::new();
	let state = open(&mut app, 40);
	app.list_laid_out(LIST, 1, 4, viewport(), &rows(0.), Some(false));

	app.update(|_| state.scroll_by(Pixels::ZERO));

	assert_eq!(ops(&mut app), NO_OPS);
}

#[test]
fn a_uniform_list_handle_is_scrollable_and_at_its_end_as_the_host_last_told() {
	let mut app = TestApp::new();
	let handle = UniformListScrollHandle::new();
	let feed = Feed {
		handle: handle.clone(),
	};
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| feed))
			.expect("the app has no window yet");
	});
	app.take_batches();
	assert!(!handle.is_scrollable());
	assert_eq!(handle.is_scrolled_to_end(), None);

	app.list_laid_out(LIST, 1, 0, viewport(), &rows(0.), None);
	assert!(!handle.is_scrollable(), "the items fit in the list");

	app.list_laid_out(LIST, 1, 34, viewport(), &rows(0.), Some(true));
	assert!(handle.is_scrollable());
	assert_eq!(handle.is_scrolled_to_end(), Some(true));

	app.list_laid_out(LIST, 1, 10, viewport(), &rows(0.), Some(false));
	assert_eq!(handle.is_scrolled_to_end(), Some(false));
}
