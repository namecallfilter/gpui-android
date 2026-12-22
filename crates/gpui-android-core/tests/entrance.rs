//! An entrance reaches the host as an op after the `SetProps` of the node that a render adds for
//! the element, with where each of its props that are drawn starts, and the host does the moving.

mod batches;
mod support;

use std::ops::Range;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, Edge, HostEvent, NodeId, StyledExt, TestApp, TransitionElement,
};
use gpui::prelude::*;
use gpui::{AnyElement, Div, Entity, Window, WindowOptions, div, px, uniform_list};

/// A card that fades in and rises as it enters. Its entrance pads it and leaves its rotation as it
/// is, neither of which an entrance moves.
fn card() -> Div {
	div()
		.opacity(0.9)
		.entrance(|style| style.opacity(0.).translate_y(px(20.)).rotate(0.).p_4())
}

fn empty() -> AnyElement {
	div().into_any_element()
}

fn with_card() -> AnyElement {
	div().child(card()).into_any_element()
}

fn ops(app: &mut TestApp) -> Vec<String> {
	batches(app).concat()
}

#[test]
fn an_element_that_a_render_adds_starts_each_prop_that_is_drawn_from_its_entrance() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();

	support::show(&mut app, &screen, with_card);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.9))] }",
		"Enter { node: NodeId(1), from: [Opacity(0.0), TranslateY(Dp(20.0))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);

	app.update(|cx| screen.update(cx, |_, cx| cx.notify()));
	assert_eq!(
		ops(&mut app),
		Vec::<String>::new(),
		"a render that keeps the node starts no entrance"
	);
}

#[test]
fn an_entrance_leaves_each_prop_it_does_not_set_where_the_element_has_it() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(div().rotate(45.).entrance(|style| style.scale(0.5)))
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Rotation(45.0))] }",
		"Enter { node: NodeId(1), from: [ScaleX(0.5), ScaleY(0.5)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);
}

#[test]
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
fn an_entrance_starts_the_gap_in_a_border_from_where_it_has_it_and_leaves_its_widths() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(
				div()
					.border_1()
					.border_overlay()
					.border_gap(Edge::Top, px(12.), px(40.))
					.entrance(|style| style.border_4().border_gap(Edge::Top, px(32.), px(0.))),
			)
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(BorderTopWidth(1.0)), Set(BorderRightWidth(1.0)), \
		 Set(BorderBottomWidth(1.0)), Set(BorderLeftWidth(1.0)), Set(BorderOverlay(true)), \
		 Set(BorderGapStart(12.0)), Set(BorderGapLength(40.0))] }",
		"Enter { node: NodeId(1), from: [BorderGapStart(32.0), BorderGapLength(0.0)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);
}

#[test]
fn an_entrance_that_moves_no_prop_that_is_drawn_sends_nothing() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(
				div()
					.opacity(0.9)
					.entrance(|style| style.opacity(0.9).p_4()),
			)
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.9))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);
}

#[test]
fn an_element_in_the_first_render_has_no_entrance() {
	let mut app = TestApp::new();
	support::open(&mut app, with_card);
	let ops = ops(&mut app);
	assert!(ops.iter().all(|op| !op.starts_with("Enter")), "{ops:?}");
}

#[test]
fn a_host_that_attaches_again_is_sent_no_entrance() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});

	support::show(&mut app, &screen, with_card);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let ops = ops(&mut app);
	assert!(
		ops.iter()
			.any(|op| op.starts_with("Create { node: NodeId(1)")),
		"{ops:?}"
	);
	assert!(ops.iter().all(|op| !op.starts_with("Enter")), "{ops:?}");
}

const LIST: NodeId = NodeId(1);

/// A list whose rows `row` renders, given whether they are `carded`.
struct Feed {
	carded: bool,
	row: fn(bool) -> AnyElement,
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let rows = cx.processor(|feed: &mut Self, rows: Range<usize>, _, _| {
			rows.map(|_| (feed.row)(feed.carded)).collect()
		});
		div().child(uniform_list("feed", 10, rows))
	}
}

/// A row that enters, with a card in it if it is `carded`.
fn holding(carded: bool) -> AnyElement {
	div()
		.entrance(|style| style.opacity(0.))
		.children(carded.then(card))
		.into_any_element()
}

/// A row that is a card if it is `carded`, and a text if not.
fn swapped(carded: bool) -> AnyElement {
	if carded {
		card().into_any_element()
	} else {
		"row".into_any_element()
	}
}

fn open_feed(app: &mut TestApp, carded: bool, row: fn(bool) -> AnyElement) -> Entity<Feed> {
	app.update(|cx| {
		let feed = cx.new(|_| Feed { carded, row });
		let root = feed.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		feed
	})
}

fn card_rows(app: &mut TestApp, feed: &Entity<Feed>) {
	app.update(|cx| {
		feed.update(cx, |feed, cx| {
			feed.carded = true;
			cx.notify();
		});
	});
}

#[test]
fn a_row_new_to_the_list_has_no_entrance_and_an_element_added_in_a_row_it_had_has() {
	let mut app = TestApp::new();
	let feed = open_feed(&mut app, false, holding);
	app.take_batches();

	app.list_range(LIST, 1, 0..1);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(2), kind: Container }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(2)] }",
	]);

	card_rows(&mut app, &feed);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Opacity(0.9))] }",
		"Enter { node: NodeId(3), from: [Opacity(0.0), TranslateY(Dp(20.0))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
	]);
}

#[test]
fn an_element_in_a_row_new_to_the_list_has_no_entrance() {
	let mut app = TestApp::new();
	open_feed(&mut app, true, holding);
	app.take_batches();

	app.list_range(LIST, 1, 0..1);
	let ops = ops(&mut app);
	assert!(
		ops.iter()
			.any(|op| op.starts_with("Create { node: NodeId(3)")),
		"{ops:?}"
	);
	assert!(ops.iter().all(|op| !op.starts_with("Enter")), "{ops:?}");
}

#[test]
fn a_node_that_replaces_one_the_list_had_for_its_row_enters() {
	let mut app = TestApp::new();
	let feed = open_feed(&mut app, false, swapped);
	app.list_range(LIST, 1, 0..1);
	app.take_batches();

	card_rows(&mut app, &feed);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Opacity(0.9))] }",
		"Enter { node: NodeId(3), from: [Opacity(0.0), TranslateY(Dp(20.0))] }",
		"ListRows { node: NodeId(1), start: 0, rows: [NodeId(3)] }",
		"Delete { node: NodeId(2) }",
	]);
}

#[test]
fn a_row_new_to_the_list_leaves_the_rows_after_it_to_enter() {
	let mut app = TestApp::new();
	let feed = open_feed(&mut app, false, holding);
	app.hold_acknowledgements();
	app.list_range(LIST, 1, 1..2);
	app.take_batches();

	// Both go out in one batch, once the host has applied the one that gave the list row 1.
	card_rows(&mut app, &feed);
	app.list_range(LIST, 1, 0..2);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	let ops = ops(&mut app);
	let entered: Vec<_> = ops.iter().filter(|op| op.starts_with("Enter")).collect();
	assert_eq!(
		entered,
		["Enter { node: NodeId(5), from: [Opacity(0.0), TranslateY(Dp(20.0))] }"],
		"only the card added in row 1 enters: {ops:#?}"
	);
	assert!(
		ops.iter()
			.any(|op| op == "SetChildren { node: NodeId(2), children: [NodeId(5)] }"),
		"{ops:#?}"
	);
}
