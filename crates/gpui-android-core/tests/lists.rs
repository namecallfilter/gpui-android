//! A list is a node with no children: the host asks for the rows it shows, each row it is given
//! is a node of its own, and it says which of those it has let go of.

mod batches;

use std::ops::Range;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{mem, thread};

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Environment, Host, HostEvent, ListElement, NodeId, PointerPhase,
	ScrollConfig, ScrollSnap, TestApp, UniformListScrollHandleExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Application, Entity, MouseButton, Pixels, ScrollStrategy, UniformListScrollHandle,
	Window, WindowOptions, div, px, size, uniform_list,
};
use serde_json::json;

/// The list of every [`Feed`].
const LIST: NodeId = NodeId(1);

/// What a list was asked for that was asked for no rows.
const NO_ROWS: [&str; 0] = [];
/// What was submitted when no batch was.
const NO_BATCHES: [[&str; 0]; 0] = [];

/// Shows a list that is node 1 unless it is hidden, and keeps the rows that the list was asked
/// to render.
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is a way to render the list that a test turns on"
)]
struct Feed {
	hidden: bool,
	rows: usize,
	row_height: Option<Pixels>,
	horizontal: bool,
	lanes: u16,
	lane_gap: Pixels,
	content_padding: (Pixels, Pixels),
	content_padding_along: (Pixels, Pixels),
	item_gap: Pixels,
	scroll_config: ScrollConfig,
	snap: ScrollSnap,
	customized: bool,
	staggered: bool,
	paged: bool,
	sticky: Vec<usize>,
	full_span: Vec<usize>,
	handle: UniformListScrollHandle,
	label: &'static str,
	render_rows: fn(&Feed, Range<usize>, &mut Context<Feed>) -> Vec<AnyElement>,
	asked_for: Vec<String>,
	clicked: Vec<usize>,
	labels: Vec<Entity<Label>>,
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let render_rows = cx.processor(|feed: &mut Self, rows: Range<usize>, _, cx| {
			feed.asked_for.push(format!("{rows:?}"));
			(feed.render_rows)(feed, rows, cx)
		});
		let list = uniform_list("feed", self.rows, render_rows)
			.when_some(self.row_height, ListElement::row_height_estimate)
			.when(self.horizontal, ListElement::horizontal)
			.lanes(self.lanes)
			.lane_gap(self.lane_gap)
			.content_padding_across(self.content_padding.0, self.content_padding.1)
			.content_padding_along(self.content_padding_along.0, self.content_padding_along.1)
			.item_gap(self.item_gap)
			.scroll_config(self.scroll_config)
			.scroll_snap(self.snap)
			.when(self.customized, |list| {
				list.customize("fling", &json!({ "scale": 2 }))
			})
			.when(self.staggered, ListElement::staggered)
			.when(self.paged, ListElement::paged)
			.sticky_headers(self.sticky.iter().copied())
			.full_span_items(self.full_span.iter().copied())
			.track_scroll(&self.handle);
		div().children((!self.hidden).then_some(list))
	}
}

/// Shows its text, in a box of its own if it is boxed.
struct Label {
	text: &'static str,
	boxed: bool,
}

impl Render for Label {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		if self.boxed {
			div().child(self.text).into_any_element()
		} else {
			self.text.into_any_element()
		}
	}
}

/// Each row is a text that says the feed's label and which row it is.
fn texts(feed: &Feed, rows: Range<usize>, _: &mut Context<Feed>) -> Vec<AnyElement> {
	let text = |row| format!("{} {row}", feed.label).into_any_element();
	rows.map(text).collect()
}

/// Opens a window that shows a feed of `rows` rows, which `render_rows` renders.
fn open(
	app: &mut TestApp, rows: usize,
	render_rows: fn(&Feed, Range<usize>, &mut Context<Feed>) -> Vec<AnyElement>,
) -> Entity<Feed> {
	app.update(|cx| {
		let feed = cx.new(|_| Feed {
			hidden: false,
			rows,
			row_height: None,
			horizontal: false,
			lanes: 1,
			lane_gap: Pixels::ZERO,
			content_padding: (Pixels::ZERO, Pixels::ZERO),
			content_padding_along: (Pixels::ZERO, Pixels::ZERO),
			item_gap: Pixels::ZERO,
			scroll_config: ScrollConfig::default(),
			snap: ScrollSnap::None,
			customized: false,
			staggered: false,
			paged: false,
			sticky: Vec::new(),
			full_span: Vec::new(),
			handle: UniformListScrollHandle::new(),
			label: "row",
			render_rows,
			asked_for: Vec::new(),
			clicked: Vec::new(),
			labels: Vec::new(),
		});
		let root = feed.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		feed
	})
}

/// Changes the feed and has it rendered again.
fn change(app: &mut TestApp, feed: &Entity<Feed>, change: impl FnOnce(&mut Feed)) {
	app.update(|cx| {
		feed.update(cx, |feed, cx| {
			change(feed);
			cx.notify();
		});
	});
}

/// The rows that the list was asked to render since the last call.
fn asked_for(app: &mut TestApp, feed: &Entity<Feed>) -> Vec<String> {
	app.update(|cx| feed.update(cx, |feed, _| mem::take(&mut feed.asked_for)))
}

#[test]
fn a_list_tells_the_host_how_many_rows_it_has_and_renders_none_until_it_is_asked() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
}

#[test]
fn a_list_is_given_as_many_rows_of_the_height_the_app_estimates_as_fill_the_window_twice() {
	let mut app = TestApp::new();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(480.));
		environment
	});
	let feed = open(&mut app, 0, texts);
	app.take_batches();
	change(&mut app, &feed, |feed| feed.row_height = Some(px(96.)));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(RowHeightEstimate(96.0))] }",
	]]);

	change(&mut app, &feed, |feed| feed.rows = 100);

	assert_eq!(asked_for(&mut app, &feed), ["0..10"]);
	let batch = batches(&mut app).concat();
	assert_eq!(
		batch[1],
		"ListWanted { node: NodeId(1), start: 0, end: 10 }"
	);
}

#[test]
fn a_horizontal_list_in_lanes_is_given_as_many_rows_as_fill_the_width_of_the_window_twice_in_each()
{
	let mut app = TestApp::new();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(480.));
		environment
	});
	let feed = open(&mut app, 0, texts);
	app.take_batches();
	change(&mut app, &feed, |feed| {
		feed.row_height = Some(px(100.));
		feed.horizontal = true;
		feed.lanes = 3;
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(RowHeightEstimate(100.0)), \
		 Set(ListAxis(Horizontal)), Set(ListLanes(3))] }",
	]]);

	change(&mut app, &feed, |feed| feed.rows = 100);

	assert_eq!(
		asked_for(&mut app, &feed),
		["0..24"],
		"four rows of 100 dp fill the window's 400 dp in each of three lanes"
	);
}

#[test]
fn a_staggered_list_tells_the_host_to_stagger_its_lanes() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.lanes = 2;
		feed.staggered = true;
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListLanes(2)), Set(ListStaggered(true))] }",
	]]);
}

#[test]
fn lane_gap_and_content_padding_across_are_sent_and_reset_when_cleared() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.lanes = 3;
		feed.lane_gap = px(10.);
		feed.content_padding = (px(16.), px(12.));
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListLanes(3)), Set(ListLaneGap(10.0)), \
		 Set(ListContentPaddingStart(16.0)), Set(ListContentPaddingEnd(12.0))] }",
	]]);

	change(&mut app, &feed, |feed| {
		feed.lane_gap = Pixels::ZERO;
		feed.content_padding = (Pixels::ZERO, Pixels::ZERO);
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ListLaneGap), \
		 Reset(ListContentPaddingStart), Reset(ListContentPaddingEnd)] }",
	]]);
}

#[test]
#[should_panic = "a lane gap is finite and not negative"]
fn a_negative_lane_gap_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new()).lane_gap(px(-1.));
}

#[test]
#[should_panic = "cross-axis content padding is finite and not negative"]
fn a_negative_content_padding_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new())
		.content_padding_across(px(16.), px(-4.));
}

#[test]
#[should_panic = "a lane gap is finite and not negative"]
fn a_non_finite_lane_gap_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new()).lane_gap(px(f32::NAN));
}

#[test]
fn padding_along_an_item_gap_a_scroll_config_and_a_snap_are_sent_and_reset_when_cleared() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.content_padding_along = (px(8.), px(24.));
		feed.item_gap = px(6.);
		feed.scroll_config = ScrollConfig::default()
			.overscroll(false)
			.nested_scrolling(false);
		feed.snap = ScrollSnap::Center;
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListContentPaddingAlongStart(8.0)), \
		 Set(ListContentPaddingAlongEnd(24.0)), Set(ListItemGap(6.0)), Set(ListOverscroll(false)), \
		 Set(ListNestedScrolling(false)), Set(ListSnap(Center))] }",
	]]);

	change(&mut app, &feed, |feed| {
		feed.content_padding_along = (Pixels::ZERO, Pixels::ZERO);
		feed.item_gap = Pixels::ZERO;
		feed.scroll_config = ScrollConfig::default();
		feed.snap = ScrollSnap::None;
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ListContentPaddingAlongStart), \
		 Reset(ListContentPaddingAlongEnd), Reset(ListItemGap), Reset(ListOverscroll), \
		 Reset(ListNestedScrolling), Reset(ListSnap)] }",
	]]);
}

#[test]
#[should_panic = "main-axis content padding is finite and not negative"]
fn a_negative_content_padding_along_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new())
		.content_padding_along(px(-4.), px(16.));
}

#[test]
#[should_panic = "an item gap is finite and not negative"]
fn a_non_finite_item_gap_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new()).item_gap(px(f32::INFINITY));
}

#[test]
fn a_list_gives_its_view_to_the_customizers_it_names() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| feed.customized = true);

	assert_eq!(batches(&mut app), [[
		r#"SetProps { node: NodeId(1), props: [Set(ViewDecorators("{\"fling\":{\"scale\":2}}"))] }"#,
	]]);
}

#[test]
#[should_panic = "the arguments of a list customizer are a JSON object"]
fn a_list_customizer_with_arguments_that_are_not_an_object_panics() {
	let _ = uniform_list("feed", 0, |_, _, _| Vec::<AnyElement>::new()).customize("fling", &2);
}

#[test]
fn a_pager_tells_the_host_to_lay_each_row_out_at_the_size_of_the_list() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| feed.paged = true);

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListPaged(true))] }",
	]]);
}

#[test]
fn a_new_pager_is_given_twice_the_one_row_that_fills_it() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, texts);
	change(&mut app, &feed, |feed| feed.paged = true);
	asked_for(&mut app, &feed);

	change(&mut app, &feed, |feed| feed.rows = 100);

	assert_eq!(asked_for(&mut app, &feed), ["0..2"]);
}

#[test]
#[should_panic = "a pager is in one lane and has no sticky headers"]
fn a_pager_in_lanes_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.paged = true;
		feed.lanes = 2;
	});
}

#[test]
#[should_panic = "a pager settles on its pages and not as a scroll snap says"]
fn a_pager_that_snaps_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.paged = true;
		feed.snap = ScrollSnap::Start;
	});
}

#[test]
#[should_panic = "a pager has no gap between its items"]
fn a_pager_with_an_item_gap_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.paged = true;
		feed.item_gap = px(8.);
	});
}

#[test]
#[should_panic = "a pager has no padding along it"]
fn a_pager_with_padding_along_it_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.paged = true;
		feed.content_padding_along = (Pixels::ZERO, px(16.));
	});
}

#[test]
#[should_panic = "a pager is in one lane and has no sticky headers"]
fn a_pager_with_sticky_headers_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.paged = true;
		feed.sticky = vec![0];
	});
}

#[test]
fn each_row_that_the_host_asks_for_becomes_a_node_of_its_own() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.take_batches();

	app.list_range(LIST, 1, 0..3);

	assert_eq!(asked_for(&mut app, &feed), ["0..3"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row 0\"))] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"row 1\"))] }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row 2\"))] }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2), NodeId(3), NodeId(4)] }",
	]]);
}

#[test]
fn the_rows_that_the_host_has_are_rendered_again_with_the_view_that_shows_the_list() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..2);
	app.take_batches();
	asked_for(&mut app, &feed);

	change(&mut app, &feed, |feed| feed.label = "item");

	assert_eq!(asked_for(&mut app, &feed), ["0..2"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"item 0\"))] }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"item 1\"))] }",
	]]);
}

#[test]
fn the_host_keeps_the_rows_it_does_not_let_go_of_and_is_given_the_others_it_asks_for() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..2);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.list_range(LIST, 1, 1..4);
	assert_eq!(asked_for(&mut app, &feed), ["2..4"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row 2\"))] }",
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"row 3\"))] }",
		"ListRows { node: NodeId(1), start: 2, rows: [NodeId(4), NodeId(5)] }",
	]]);

	app.list_range(LIST, 1, 50..51);
	assert_eq!(
		asked_for(&mut app, &feed),
		["50..51"],
		"only the newly requested rows are rendered"
	);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"row 50\"))] }",
		"ListRows { node: NodeId(1), start: 50, rows: [NodeId(6)] }",
	]]);
}

#[test]
fn the_host_is_not_given_again_the_rows_it_asks_for_twice() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..2);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.list_range(LIST, 1, 0..2);

	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), NO_BATCHES);
}

#[test]
fn a_list_that_gets_another_number_of_rows_gains_or_loses_its_last() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &feed);

	change(&mut app, &feed, |feed| feed.rows = 2);
	assert_eq!(asked_for(&mut app, &feed), ["0..2"]);
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 2, start: 2, removed: 98, inserted: 0 }",
		"Delete { node: NodeId(4) }",
	]]);

	change(&mut app, &feed, |feed| feed.rows = 5);
	assert_eq!(
		asked_for(&mut app, &feed),
		["0..4"],
		"the host wanted the two rows before the ones that the list gained"
	);
	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 3, start: 2, removed: 0, inserted: 3 }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row 2\"))] }",
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"row 3\"))] }",
		"ListRows { node: NodeId(1), start: 2, rows: [NodeId(4), NodeId(5)] }",
	]]);
}

#[test]
fn of_the_rows_that_the_host_asked_for_before_it_ran_a_splice_those_before_the_splice_are_rendered()
{
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..3);
	app.hold_acknowledgements();
	change(&mut app, &feed, |feed| feed.rows = 50);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.list_range(LIST, 1, 48..53);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});

	assert_eq!(asked_for(&mut app, &feed), ["48..50"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"row 48\"))] }",
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"row 49\"))] }",
		"ListRows { node: NodeId(1), start: 48, rows: [NodeId(5), NodeId(6)] }",
	]]);
}

#[test]
fn a_list_that_gains_rows_while_the_host_applies_each_batch_is_given_the_rows_it_asks_for() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.hold_acknowledgements();
	change(&mut app, &feed, |feed| feed.rows = 101);
	app.take_batches();

	app.list_range(LIST, 1, 0..2);
	change(&mut app, &feed, |feed| feed.rows = 102);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});

	assert_eq!(batches(&mut app), [[
		"ListSplice { node: NodeId(1), version: 3, start: 101, removed: 0, inserted: 1 }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row 0\"))] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"row 1\"))] }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2), NodeId(3)] }",
	]]);
}

#[test]
fn a_row_that_the_host_lets_go_of_is_deleted_and_made_again_when_it_is_asked_for() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..3);
	app.list_range(LIST, 1, 1..3);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.release_row(LIST, NodeId(2));
	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), NO_BATCHES);

	app.list_range(LIST, 1, 0..3);
	assert_eq!(asked_for(&mut app, &feed), ["0..1"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"row 0\"))] }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(5)] }",
		"Delete { node: NodeId(2) }",
	]]);
}

#[test]
fn a_row_that_the_host_lets_go_of_before_it_runs_the_splice_that_removes_it_is_gone_already() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 3, texts);
	app.list_range(LIST, 1, 0..3);
	app.hold_acknowledgements();
	change(&mut app, &feed, |feed| feed.rows = 1);
	assert_eq!(batches(&mut app).last().expect("the list is spliced"), &[
		"ListSplice { node: NodeId(1), version: 2, start: 1, removed: 2, inserted: 0 }",
		"Delete { node: NodeId(3) }",
		"Delete { node: NodeId(4) }",
	]);

	// The test's host has run the splice, so it has no such row to let go of.
	app.send(HostEvent::RowReleased {
		attachment: AttachmentId(1),
		node: LIST,
		row: NodeId(4),
	});
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});

	assert_eq!(batches(&mut app), NO_BATCHES);
}

#[test]
fn a_row_whose_element_is_of_another_kind_gets_another_node() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..2);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.render_rows = |_, rows, _| {
			let row = |row| match row {
				0 => "row 0".into_any_element(),
				_ => div().into_any_element(),
			};
			rows.map(row).collect()
		};
	});

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(4), kind: Container }",
		"ListRows { node: NodeId(1), start: 1, rows: [NodeId(4)] }",
		"Delete { node: NodeId(3) }",
	]]);
}

#[test]
fn a_list_that_goes_takes_the_nodes_of_its_rows_with_it() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..2);
	app.take_batches();

	change(&mut app, &feed, |feed| feed.hidden = true);

	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
		"Delete { node: NodeId(2) }",
		"Delete { node: NodeId(3) }",
	]]);
}

#[test]
fn a_list_in_a_row_is_given_its_rows_by_the_view_that_shows_the_list_around_it() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, |_, rows, _| {
		let inner = |row| {
			uniform_list(("inner", row), 3, |rows, _, _| {
				rows.map(|_| "cell").collect()
			})
		};
		rows.map(|row| inner(row).into_any_element()).collect()
	});
	app.list_range(LIST, 1, 0..1);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.list_range(NodeId(2), 1, 1..2);

	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"cell\"))] }",
		"ListRows { node: NodeId(2), start: 1, rows: [NodeId(3)] }",
	]]);
}

#[test]
fn a_row_of_a_list_in_a_row_that_the_host_let_go_of_is_let_go_of_too() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, |_, rows, _| {
		let inner = |row| {
			uniform_list(("inner", row), 3, |rows, _, _| {
				rows.map(|_| "cell").collect()
			})
		};
		rows.map(|row| inner(row).into_any_element()).collect()
	});
	app.list_range(LIST, 1, 0..1);
	app.list_range(NodeId(2), 1, 0..2);
	app.hold_acknowledgements();
	app.list_range(NodeId(2), 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &feed);

	// The host lets go of the row before it runs the batch that gives the list in it a third
	// row, which it then has no use for.
	app.list_range(LIST, 1, 0..0);
	app.release_row(LIST, NodeId(2));
	app.release_row(NodeId(2), NodeId(5));
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(4),
	});

	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), NO_BATCHES);
	app.flush_deferred_deletes();
	assert_eq!(batches(&mut app), [[
		"Delete { node: NodeId(2) }",
		"Delete { node: NodeId(3) }",
		"Delete { node: NodeId(4) }",
		"Delete { node: NodeId(5) }",
	]]);
}

/// Each row is one of the feed's labels.
fn labels(feed: &Feed, rows: Range<usize>, _: &mut Context<Feed>) -> Vec<AnyElement> {
	let label = |row: usize| feed.labels[row].clone().into_any_element();
	rows.map(label).collect()
}

/// An app whose window shows a feed of two rows that are labels, which the host has asked for.
fn open_labels() -> (TestApp, Entity<Feed>) {
	let mut app = TestApp::new();
	let feed = open(&mut app, 0, labels);
	app.update(|cx| {
		let mut label = |text| cx.new(|_| Label { text, boxed: false });
		let labels = vec![label("first"), label("second")];
		feed.update(cx, |feed, cx| {
			feed.rows = labels.len();
			feed.labels = labels;
			cx.notify();
		});
	});
	app.list_range(LIST, 1, 0..2);
	app.take_batches();
	asked_for(&mut app, &feed);
	(app, feed)
}

#[test]
fn a_view_in_a_row_is_rendered_again_without_the_list() {
	let (mut app, feed) = open_labels();
	let second = app.update(|cx| feed.read(cx).labels[1].clone());

	app.update(|cx| {
		second.update(cx, |label, cx| {
			label.text = "last";
			cx.notify();
		});
	});

	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"last\"))] }"
	]]);
}

#[test]
fn a_view_in_a_row_that_renders_another_kind_of_element_gives_the_row_another_node() {
	let (mut app, feed) = open_labels();
	let second = app.update(|cx| feed.read(cx).labels[1].clone());

	app.update(|cx| {
		second.update(cx, |label, cx| {
			label.boxed = true;
			cx.notify();
		});
	});

	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(4), kind: Container }",
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"second\"))] }",
		"SetChildren { node: NodeId(4), children: [NodeId(5)] }",
		"ListRows { node: NodeId(1), start: 1, rows: [NodeId(4)] }",
		"Delete { node: NodeId(3) }",
	]]);
}

#[test]
fn a_row_that_shows_another_view_than_before_gets_another_node() {
	let (mut app, feed) = open_labels();

	app.update(|cx| {
		let third = cx.new(|_| Label {
			text: "third",
			boxed: false,
		});
		feed.update(cx, |feed, cx| {
			feed.labels[1] = third;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"third\"))] }",
		"ListRows { node: NodeId(1), start: 1, rows: [NodeId(4)] }",
		"Delete { node: NodeId(3) }",
	]]);
}

#[test]
fn a_click_on_a_row_runs_its_listener() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, |_, rows, cx| {
		let row = |row| {
			let clicked = cx.listener(move |feed: &mut Feed, _, _, _| feed.clicked.push(row));
			let row = div().id(("row", row)).on_click(clicked);
			row.into_any_element()
		};
		rows.map(row).collect()
	});
	app.list_range(LIST, 1, 4..6);

	app.click(NodeId(3));

	let clicked = app.update(|cx| feed.read(cx).clicked.clone());
	assert_eq!(clicked, [5]);
}

#[test]
fn a_host_that_attaches_later_is_given_the_rows_that_the_last_one_wanted() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_range(LIST, 1, 0..3);
	app.take_batches();
	asked_for(&mut app, &feed);

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"ListWanted { node: NodeId(1), start: 0, end: 3 }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row 0\"))] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"row 1\"))] }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row 2\"))] }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2), NodeId(3), NodeId(4)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
	assert_eq!(asked_for(&mut app, &feed), NO_ROWS);

	app.list_range(LIST, 1, 7..8);
	assert_eq!(asked_for(&mut app, &feed), ["7..8"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(5), kind: Text }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"row 7\"))] }",
		"ListRows { node: NodeId(1), start: 7, rows: [NodeId(5)] }",
	]]);
}

#[test]
fn a_host_that_attaches_later_is_told_to_scroll_the_list_to_where_it_was() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.list_scroll(LIST, 1, 40..52, 12.5);
	change(&mut app, &feed, |feed| feed.rows = 30);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: List }",
			"ListSplice { node: NodeId(1), version: 2, start: 0, removed: 0, inserted: 30 }",
			"ListScrollTo { node: NodeId(1), version: 3, row: 30, offset: 0.0 }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"the list lost the row it was at, and is at the end of the rows it has left"
	);
}

#[test]
#[should_panic(expected = "one element for each item it is asked for")]
fn a_list_that_renders_another_number_of_rows_than_it_is_asked_for_panics() {
	let mut app = TestApp::new();
	open(&mut app, 100, |_, _, _| Vec::new());

	app.list_range(LIST, 1, 0..3);
}

#[test]
#[should_panic(expected = "a list has at most `i32::MAX` rows")]
fn a_list_of_more_rows_than_a_host_can_count_panics() {
	let mut app = TestApp::new();
	open(&mut app, 1 << 31, texts);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad that is node 1 and a list that is node 2, which logs the rows it is asked to render. A
/// mouse down on the pad waits at the gate, so the test decides what is on the app's queue when
/// the app comes back to it.
struct GatedList {
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for GatedList {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|list, _, _, _| {
				list.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				list.gate.recv().expect("the test opens the gate");
			}),
		);
		let render_rows = cx.processor(|list: &mut Self, rows: Range<usize>, _, _| {
			list.log
				.send(format!("{rows:?}"))
				.expect("the test outlives the app");
			rows.map(|_| div()).collect()
		});
		div()
			.child(pad)
			.child(uniform_list("list", 100, render_rows))
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_rows_that_the_host_asked_for() {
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
				cx.new(|_| GatedList {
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
	let ask_for = |rows: Range<u32>| {
		send(HostEvent::ListRange {
			attachment: ATTACHMENT,
			node: NodeId(2),
			version: 1,
			start: rows.start,
			end: rows.end,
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
	ask_for(0..1);
	ask_for(0..2);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "0..2");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}

#[test]
fn a_list_reveals_the_row_that_its_handle_is_asked_to_scroll_to_where_the_strategy_says() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	let handle = app.update(|cx| feed.read(cx).handle.clone());
	app.take_batches();

	let strategies = [
		(ScrollStrategy::Top, "Start"),
		(ScrollStrategy::Center, "Center"),
		(ScrollStrategy::Bottom, "End"),
		(ScrollStrategy::Nearest, "Nearest"),
	];
	for (version, (strategy, at)) in (2..).zip(strategies) {
		app.update(|_| handle.scroll_to_item(40, strategy));
		assert_eq!(batches(&mut app), [[format!(
			"ListReveal {{ node: NodeId(1), version: {version}, row: 40, at: {at} }}"
		)]]);
	}

	app.update(|_| handle.scroll_to_item(usize::MAX, ScrollStrategy::Top));
	assert_eq!(
		batches(&mut app),
		[["ListReveal { node: NodeId(1), version: 6, row: 100, at: Start }"]],
		"an item past the last is the end of the list"
	);
	app.update(|_| handle.scroll_to_bottom());
	assert_eq!(batches(&mut app), [[
		"ListReveal { node: NodeId(1), version: 7, row: 100, at: End }"
	]]);
	change(&mut app, &feed, |_| {});
	assert_eq!(
		batches(&mut app),
		NO_BATCHES,
		"the list takes what it is asked once"
	);
}

#[test]
fn a_list_glides_to_the_row_that_its_handle_is_asked_to_animate_a_scroll_to() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	let handle = app.update(|cx| feed.read(cx).handle.clone());
	app.take_batches();

	app.update(|_| handle.animate_scroll_to_item(40, ScrollStrategy::Center));
	assert_eq!(batches(&mut app), [[
		"ListAnimateReveal { node: NodeId(1), version: 2, row: 40, at: Center }"
	]]);
	app.update(|_| handle.animate_scroll_to_bottom());
	assert_eq!(batches(&mut app), [[
		"ListAnimateReveal { node: NodeId(1), version: 3, row: 100, at: End }"
	]]);
	app.update(|_| handle.scroll_to_item(40, ScrollStrategy::Center));
	assert_eq!(
		batches(&mut app),
		[["ListReveal { node: NodeId(1), version: 4, row: 40, at: Center }"]],
		"a later jump jumps"
	);
}

#[test]
fn a_list_rendered_with_a_handle_that_was_asked_to_scroll_is_given_the_rows_it_will_show() {
	let mut app = TestApp::new();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(480.));
		environment
	});
	let feed = open(&mut app, 0, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.row_height = Some(px(96.));
		feed.rows = 100;
		feed.handle.scroll_to_item(60, ScrollStrategy::Bottom);
	});

	assert_eq!(
		asked_for(&mut app, &feed),
		["51..61"],
		"the rows that fill the window twice end at the row"
	);
	let batch = batches(&mut app).concat();
	assert_eq!(
		batch.last().map(String::as_str),
		Some("ListReveal { node: NodeId(1), version: 2, row: 60, at: End }")
	);
}

/// Shows two lists of 100 rows, nodes 1 and 12, that track one handle, and keeps the rows that
/// each was asked to render.
struct Twins {
	handle: UniformListScrollHandle,
	asked_for: Vec<String>,
}

impl Render for Twins {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let list = |id: &'static str| {
			let render_rows = cx.processor(move |twins: &mut Self, rows: Range<usize>, _, _| {
				twins.asked_for.push(format!("{id} {rows:?}"));
				let text = |row| format!("{id} {row}").into_any_element();
				rows.map(text).collect::<Vec<_>>()
			});
			uniform_list(id, 100, render_rows)
				.row_height_estimate(px(96.))
				.track_scroll(&self.handle)
		};
		div().child(list("first")).child(list("second"))
	}
}

#[test]
fn of_two_lists_that_track_one_handle_only_the_one_that_reveals_the_row_is_given_rows_for_it() {
	let mut app = TestApp::new();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(480.));
		environment
	});
	let twins = app.update(|cx| {
		let twins = cx.new(|_| Twins {
			handle: UniformListScrollHandle::new(),
			asked_for: Vec::new(),
		});
		let root = twins.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		twins
	});
	app.take_batches();
	let asked_for = |app: &mut TestApp| {
		app.update(|cx| twins.update(cx, |twins, _| mem::take(&mut twins.asked_for)))
	};

	app.update(|cx| {
		twins.update(cx, |twins, cx| {
			twins.handle.scroll_to_item(60, ScrollStrategy::Bottom);
			cx.notify();
		});
	});

	let batch = batches(&mut app).concat();
	let wanted = batch.iter().filter(|op| op.starts_with("ListWanted"));
	assert_eq!(wanted.collect::<Vec<_>>(), [
		"ListWanted { node: NodeId(1), start: 51, end: 61 }"
	]);
	assert_eq!(
		batch.last().map(String::as_str),
		Some("ListReveal { node: NodeId(1), version: 2, row: 60, at: End }")
	);
	asked_for(&mut app);
	app.list_range(NodeId(12), 1, 0..12);
	let asked = asked_for(&mut app);
	assert!(
		asked.iter().any(|rows| rows == "second 10..12"),
		"the other list is given the newly wanted rows its host asks for: {asked:?}"
	);
}

#[test]
fn a_host_that_asks_for_rows_in_a_section_is_given_its_header_with_them_and_keeps_it() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| feed.sticky = vec![0, 50]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListStickyHeaders([0, 50]))] }",
	]]);

	app.list_range(LIST, 1, 60..62);
	assert_eq!(asked_for(&mut app, &feed), ["50..51", "60..62"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row 50\"))] }",
		"ListRows { node: NodeId(1), start: 50, rows: [NodeId(2)] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"row 60\"))] }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row 61\"))] }",
		"ListRows { node: NodeId(1), start: 60, rows: [NodeId(3), NodeId(4)] }",
	]]);

	app.list_range(LIST, 1, 61..63);
	assert_eq!(
		asked_for(&mut app, &feed),
		["62..63"],
		"the header and rows that the host already holds are not re-rendered"
	);
	app.take_batches();

	app.list_range(LIST, 1, 50..52);
	assert_eq!(
		asked_for(&mut app, &feed),
		["51..52"],
		"a host that asks for rows from a held header on is given only the missing rows"
	);
}

#[test]
fn a_host_that_attaches_later_is_given_the_header_of_the_rows_that_the_last_one_wanted() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| feed.sticky = vec![0, 50]);
	app.list_range(LIST, 1, 60..61);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: List }",
		"SetProps { node: NodeId(1), props: [Set(ListStickyHeaders([0, 50]))] }",
		"ListSplice { node: NodeId(1), version: 1, start: 0, removed: 0, inserted: 100 }",
		"ListWanted { node: NodeId(1), start: 60, end: 61 }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row 50\"))] }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"row 60\"))] }",
		"ListRows { node: NodeId(1), start: 50, rows: [NodeId(2)] }",
		"ListRows { node: NodeId(1), start: 60, rows: [NodeId(3)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
#[should_panic = "the sticky headers of a list are in ascending order"]
fn sticky_headers_out_of_order_panic() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| feed.sticky = vec![50, 0]);
}

#[test]
fn a_list_tells_the_host_which_of_its_rows_take_a_line_of_its_lanes_to_themselves() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	app.take_batches();

	change(&mut app, &feed, |feed| {
		feed.lanes = 3;
		feed.full_span = vec![0, 50];
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ListLanes(3)), Set(ListFullSpanRows([0, 50]))] }",
	]]);
}

#[test]
#[should_panic = "the full span items of a list are in ascending order"]
fn full_span_items_out_of_order_panic() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| feed.full_span = vec![50, 0]);
}

#[test]
#[should_panic = "a list with sticky headers is vertical and not staggered"]
fn a_horizontal_list_with_sticky_headers_panics() {
	let mut app = TestApp::new();
	let feed = open(&mut app, 100, texts);
	change(&mut app, &feed, |feed| {
		feed.horizontal = true;
		feed.sticky = vec![0];
	});
}

#[test]
fn scrolling_a_list_renders_only_entering_rows_without_rerendering_the_enclosing_view() {
	struct ScrollFeed {
		view_renders: usize,
		asked_for: Vec<Range<usize>>,
	}

	impl Render for ScrollFeed {
		fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			self.view_renders += 1;
			div().child(uniform_list(
				"scroll-feed",
				100,
				cx.processor(|this, rows: Range<usize>, _, _| {
					this.asked_for.push(rows.clone());
					rows.map(|row| format!("row {row}")).collect::<Vec<_>>()
				}),
			))
		}
	}

	let mut app = TestApp::new();
	let feed = app.update(|cx| {
		let feed = cx.new(|_| ScrollFeed {
			view_renders: 0,
			asked_for: Vec::new(),
		});
		let root = feed.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		feed
	});
	app.list_range(LIST, 1, 0..10);
	app.take_batches();
	app.update(|cx| feed.update(cx, |feed, _| feed.asked_for.clear()));

	app.list_range(LIST, 1, 1..11);
	app.release_row(LIST, NodeId(2));
	app.list_range(LIST, 1, 2..11);

	let (view_renders, asked) = app.update(|cx| {
		let feed = feed.read(cx);
		(feed.view_renders, feed.asked_for.clone())
	});
	assert_eq!(
		view_renders, 1,
		"scrolling does not re-render the enclosing view"
	);
	assert_eq!(
		asked.len(),
		1,
		"shrinking and releasing do not render rows: {asked:?}"
	);
	assert_eq!(asked[0], 10..11);
	let sent = batches(&mut app);
	assert_eq!(
		sent.len(),
		1,
		"RowReleased and shrinking ListRange emit no extra batches"
	);
	assert_eq!(sent[0], [
		"Create { node: NodeId(12), kind: Text }",
		"SetProps { node: NodeId(12), props: [Set(Text(\"row 10\"))] }",
		"ListRows { node: NodeId(1), start: 10, rows: [NodeId(12)] }",
	]);
}

#[test]
fn delta_rendered_rows_keep_keyed_state_and_track_accessed_entities() {
	struct RowData {
		label: &'static str,
	}

	struct StatefulFeed {
		data: Entity<RowData>,
		states: Vec<(usize, Entity<u32>)>,
	}

	impl Render for StatefulFeed {
		fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			div().id("wrapper").child(uniform_list(
				"stateful",
				10,
				cx.processor(|this, rows: Range<usize>, window, cx| {
					rows.map(|row| {
						let counter = window.use_keyed_state(("row-state", row), cx, |_, _| 0u32);
						this.states.push((row, counter.clone()));
						let count = *counter.read(cx);
						let prefix = if row == 5 {
							this.data.read(cx).label
						} else {
							"item"
						};
						format!("{prefix} {row}: {count}")
					})
					.collect::<Vec<_>>()
				}),
			))
		}
	}

	let mut app = TestApp::new();
	let (feed, data) = app.update(|cx| {
		let data = cx.new(|_| RowData { label: "v1" });
		let feed = cx.new(|_| StatefulFeed {
			data: data.clone(),
			states: Vec::new(),
		});
		let root = feed.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(feed, data)
	});
	app.list_range(LIST, 1, 0..2);
	app.list_range(LIST, 1, 5..6);
	app.take_batches();

	let state_0 = app.update(|cx| {
		feed.read(cx)
			.states
			.iter()
			.find(|(row, _)| *row == 0)
			.expect("row 0 was rendered")
			.1
			.clone()
	});
	let state_5 = app.update(|cx| {
		feed.read(cx)
			.states
			.iter()
			.find(|(row, _)| *row == 5)
			.expect("row 5 was delta-rendered")
			.1
			.clone()
	});

	app.update(|cx| {
		state_5.update(cx, |count, cx| {
			*count = 7;
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(4), props: [Set(Text(\"v1 5: 7\"))] }",
	]]);

	// Row 0 kept its keyed state across row 5's delta render.
	let state_0_after = app.update(|cx| {
		feed.read(cx)
			.states
			.iter()
			.rev()
			.find(|(row, _)| *row == 0)
			.expect("row 0 was reconciled")
			.1
			.clone()
	});
	assert_eq!(state_0.entity_id(), state_0_after.entity_id());

	// Entity read only inside delta-rendered row 5 still invalidates the owner view.
	app.update(|cx| {
		data.update(cx, |data, cx| {
			data.label = "v2";
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(4), props: [Set(Text(\"v2 5: 7\"))] }",
	]]);
}

#[test]
fn delta_rendered_rows_route_clicks_and_mouse_up_outside_in_paint_order() {
	use std::cell::RefCell;
	use std::rc::Rc;

	use gpui::android::PointerPhase;
	use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};

	struct MouseFeed(Rc<RefCell<Vec<&'static str>>>);

	impl Render for MouseFeed {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			let log_rows = Rc::clone(&self.0);
			let log_tail = Rc::clone(&self.0);
			div()
				.child(uniform_list("rows", 5, move |rows, _, _| {
					let log_rows = Rc::clone(&log_rows);
					rows.map(|row| {
						let log_click = Rc::clone(&log_rows);
						let log_out = Rc::clone(&log_rows);
						div()
							.id(("r", row))
							.on_click(move |_, _, _| {
								log_click.borrow_mut().push(if row == 0 {
									"click-0"
								} else {
									"click-1"
								});
							})
							.on_mouse_up_out(gpui::MouseButton::Left, move |_, _, _| {
								log_out
									.borrow_mut()
									.push(if row == 0 { "out-0" } else { "out-1" });
							})
					})
					.collect::<Vec<_>>()
				}))
				.child(
					div().on_mouse_up_out(gpui::MouseButton::Left, move |_, _, _| {
						log_tail.borrow_mut().push("out-tail");
					}),
				)
		}
	}

	let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
	let log_for_rows = Rc::clone(&log);
	let mut app = TestApp::new();
	app.update(|cx| {
		let root = cx.new(|_| MouseFeed(Rc::clone(&log_for_rows)));
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
	});
	app.list_range(LIST, 1, 0..1);
	app.take_batches();

	// Hold ack while delta-rendering row 1 so an event on the prior batch must not hit row 1.
	app.hold_acknowledgements();
	app.list_range(LIST, 1, 0..2);
	app.pointer(None, PointerPhase::Up, 0., 0.);
	assert_eq!(*log.borrow(), ["out-0", "out-tail"]);
	log.borrow_mut().clear();

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(3),
	});
	app.click(NodeId(4));
	app.pointer(None, PointerPhase::Up, 0., 0.);
	assert_eq!(*log.borrow(), ["click-1", "out-0", "out-1", "out-tail"]);
}

#[test]
fn pending_row_deletes_flush_once_high_water_mark_is_reached() {
	let mut app = TestApp::new();
	let _feed = open(&mut app, 300, texts);
	app.list_range(LIST, 1, 0..260);
	app.list_range(LIST, 1, 260..260);
	app.take_batches();

	for id in 2..257u32 {
		app.release_row(LIST, NodeId(id));
	}
	assert_eq!(
		batches(&mut app),
		NO_BATCHES,
		"below high-water mark, deletes defer without stalling"
	);

	app.release_row(LIST, NodeId(257));
	let flushed = batches(&mut app);
	assert_eq!(
		flushed.len(),
		1,
		"hitting the high-water mark flushes in one batch"
	);
	assert_eq!(flushed[0].len(), 256);
}

#[test]
fn a_batch_that_re_renders_a_parent_and_delta_renders_a_list_never_reuses_a_deleted_node_id() {
	use std::collections::HashSet;

	struct InnerList;

	impl Render for InnerList {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			uniform_list("inner", 10, |rows, _, _| {
				rows.map(|row| format!("row {row}")).collect::<Vec<_>>()
			})
		}
	}

	struct Shell {
		show_header: bool,
		inner: Entity<InnerList>,
	}

	impl Render for Shell {
		fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			div()
				.when(self.show_header, |this| this.child("header"))
				.child(self.inner.clone())
		}
	}

	let mut app = TestApp::new();
	let shell = app.update(|cx| {
		let inner = cx.new(|_| InnerList);
		let shell = cx.new(|_| Shell {
			show_header: true,
			inner,
		});
		let root = shell.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		shell
	});
	// NodeId(0) = root div, NodeId(1) = "header", NodeId(2) = InnerList list.
	app.take_batches();
	app.hold_acknowledgements();

	// Put batch 2 in flight so the next update and list_range coalesce into one batch.
	app.list_range(NodeId(2), 1, 0..1);
	let _ = app.take_batches();

	// While batch 2 is in flight, drop the header in the parent view AND request a missing row
	// in the kept child list so both land in batch 3.
	app.update(|cx| {
		shell.update(cx, |shell, cx| {
			shell.show_header = false;
			cx.notify();
		});
	});
	app.list_range(NodeId(2), 1, 1..2);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});

	let raw_batches = app.take_batches();
	assert_eq!(raw_batches.len(), 1);
	let parsed = gpui_android_wire::Batch::parse(&raw_batches[0]).expect("valid batch");
	let mut created = HashSet::new();
	let mut deleted = HashSet::new();
	for op in parsed.ops() {
		match op {
			gpui_android_wire::Op::Create { node, .. } => {
				assert!(
					!deleted.contains(&node),
					"batch must not Create {node:?} after deleting it in the same batch"
				);
				created.insert(node);
			}
			gpui_android_wire::Op::Delete { node } => {
				assert!(
					!created.contains(&node),
					"batch must not Delete {node:?} that it also Created"
				);
				deleted.insert(node);
			}
			_ => {}
		}
	}
	assert!(!created.is_empty(), "delta row was created");
	assert!(!deleted.is_empty(), "parent header was deleted");
}
