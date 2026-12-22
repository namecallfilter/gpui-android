//! An element that scrolls is a view that the host scrolls: the app is told how far, and a handle
//! asks the host for another offset. The color of its scrollbar reaches the host too.

mod batches;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, Host, HostEvent, NodeId, PointerPhase, ScrollHandleExt,
	ScrollSnapElement, StyledExt, TestApp, Timing,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Application, Entity, MouseButton, ScrollHandle, Window, WindowOptions, div, point,
	px, rems, rgb,
};

/// Renders whatever `build` returns, and counts how often.
struct Scroller {
	build: fn(&Scroller) -> AnyElement,
	handle: ScrollHandle,
	renders: usize,
}

impl Render for Scroller {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		(self.build)(self)
	}
}

/// Opens a window that shows `build`'s tree.
fn open(app: &mut TestApp, build: fn(&Scroller) -> AnyElement) -> Entity<Scroller> {
	app.update(|cx| {
		let scroller = cx.new(|_| Scroller {
			build,
			handle: ScrollHandle::new(),
			renders: 0,
		});
		let root = scroller.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		scroller
	})
}

/// Makes `scroller` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, scroller: &Entity<Scroller>, build: fn(&Scroller) -> AnyElement) {
	app.update(|cx| {
		scroller.update(cx, |scroller, cx| {
			scroller.build = build;
			cx.notify();
		});
	});
}

fn handle(app: &mut TestApp, scroller: &Entity<Scroller>) -> ScrollHandle {
	app.update(|cx| scroller.read(cx).handle.clone())
}

fn renders(app: &mut TestApp, scroller: &Entity<Scroller>) -> usize {
	app.update(|cx| scroller.read(cx).renders)
}

/// A list that is node 1 and scrolls up and down, with a handle that tracks it.
fn tracked_list(scroller: &Scroller) -> AnyElement {
	let list = div()
		.id("list")
		.overflow_y_scroll()
		.track_scroll(&scroller.handle);
	div().child(list).into_any_element()
}

/// A list that is node 1 and scrolls up and down, with no handle.
fn untracked_list(_: &Scroller) -> AnyElement {
	let list = div().id("list").overflow_y_scroll();
	div().child(list).into_any_element()
}

#[test]
fn an_element_that_scrolls_is_a_node_that_scrolls_along_one_axis() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		div()
			.child(div().id("down").overflow_y_scroll().child("row"))
			.child(div().id("sideways").overflow_x_scroll())
			.child(div().id("both").overflow_scroll())
			.child(div().id("neither").overflow_hidden())
			.into_any_element()
	});

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll))] }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"row\"))] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"Create { node: NodeId(3), kind: ScrollX }",
		"SetProps { node: NodeId(3), props: [Set(OverflowX(Scroll))] }",
		"Create { node: NodeId(4), kind: ScrollY }",
		"SetProps { node: NodeId(4), props: [Set(OverflowX(Scroll)), Set(OverflowY(Scroll))] }",
		"Create { node: NodeId(5), kind: Container }",
		"SetProps { node: NodeId(5), props: [Set(OverflowX(Hidden)), Set(OverflowY(Hidden))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(3), NodeId(4), NodeId(5)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn the_room_for_an_elements_scroll_bar_reaches_the_host_in_dp() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		let list = div().id("list").overflow_y_scroll();
		list.scrollbar_width(rems(0.5)).into_any_element()
	});

	assert_eq!(
		batches(&mut app)[0][1],
		"SetProps { node: NodeId(0), props: [Set(OverflowY(Scroll)), Set(ScrollbarWidth(8.0))] }"
	);
}

#[test]
fn the_offsets_that_an_element_that_scrolls_sideways_settles_at_reach_the_host() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		div()
			.child(
				div()
					.id("sideways")
					.overflow_x_scroll()
					.snap_offsets([0., 120.5]),
			)
			.into_any_element()
	});

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: ScrollX }",
		"SetProps { node: NodeId(1), props: [Set(OverflowX(Scroll)), \
		 Set(ScrollSnapOffsets([0.0, 120.5]))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
#[should_panic(expected = "only an element that scrolls sideways and not up and down")]
fn an_element_that_scrolls_up_and_down_has_no_snap_offsets() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		div()
			.id("both")
			.overflow_scroll()
			.snap_offsets([0., 120.])
			.into_any_element()
	});
}

#[test]
#[should_panic(expected = "each above the one before")]
fn snap_offsets_are_in_ascending_order() {
	let _ = div().snap_offsets([120., 0.]);
}

#[test]
fn the_color_of_a_scrollbar_reaches_the_host_and_one_taken_away_is_reset() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, |_| {
		let list = div()
			.id("list")
			.overflow_y_scroll()
			.scrollbar_color(rgb(0xff_00_00));
		div().child(list).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll)), \
		 Set(ScrollbarColor(Some(Rgba(0xff0000ff))))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	show(&mut app, &scroller, untracked_list);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(ScrollbarColor)] }"
	]]);
}

#[test]
fn an_element_that_starts_to_scroll_gets_a_new_node() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, |_| {
		div()
			.child(div().id("list").child("row"))
			.into_any_element()
	});
	app.take_batches();

	show(&mut app, &scroller, |_| {
		let list = div().id("list").overflow_y_scroll().child("row");
		div().child(list).into_any_element()
	});

	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: ScrollY }",
		"SetProps { node: NodeId(3), props: [Set(OverflowY(Scroll))] }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"row\"))] }",
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(3)] }",
		"Delete { node: NodeId(1) }",
		"Delete { node: NodeId(2) }",
	]]);
}

#[test]
fn a_handle_has_the_offset_the_host_last_reported() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	assert_eq!(handle.offset(), point(px(0.), px(0.)));

	app.scroll(NodeId(1), 0., 120.);
	assert_eq!(
		handle.offset(),
		point(px(0.), px(-120.)),
		"the offset grows more negative as the element is scrolled down, as GPUI's does"
	);

	app.scroll(NodeId(1), 0., 40.);
	assert_eq!(handle.offset(), point(px(0.), px(-40.)));
}

#[test]
fn the_window_is_rendered_again_when_the_host_scrolls_an_element_that_a_handle_tracks() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	app.take_batches();
	assert_eq!(renders(&mut app, &scroller), 1);

	app.scroll(NodeId(1), 0., 120.);
	assert_eq!(
		renders(&mut app, &scroller),
		2,
		"what the view shows can depend on the handle's offset"
	);
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"the render changed no view"
	);

	app.scroll(NodeId(1), 0., 120.);
	assert_eq!(
		renders(&mut app, &scroller),
		2,
		"the handle already had the offset"
	);

	show(&mut app, &scroller, untracked_list);
	assert_eq!(renders(&mut app, &scroller), 3);
	app.scroll(NodeId(1), 0., 300.);
	assert_eq!(
		renders(&mut app, &scroller),
		3,
		"no app code can tell that an element with no handle was scrolled"
	);
}

#[test]
fn an_offset_that_a_handle_is_set_to_reaches_the_host_without_a_render() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.take_batches();

	app.update(|_| handle.set_offset(point(px(-10.), px(-300.))));
	assert_eq!(batches(&mut app), [[
		"ScrollTo { node: NodeId(1), x: 10.0, y: 300.0 }"
	]]);
	assert_eq!(renders(&mut app, &scroller), 1);
	assert_eq!(
		handle.offset(),
		point(px(-10.), px(-300.)),
		"the handle has the offset it was set to until the host reports where it stopped"
	);

	app.scroll(NodeId(1), 0., 250.);
	assert_eq!(handle.offset(), point(px(0.), px(-250.)));
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"the host is asked for an offset once"
	);
}

#[test]
fn scrolling_to_the_bottom_asks_the_host_for_the_end_of_the_element() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.scroll(NodeId(1), 40., 120.);
	app.take_batches();

	app.update(|_| handle.scroll_to_bottom());
	assert_eq!(
		batches(&mut app),
		[["ScrollTo { node: NodeId(1), x: 40.0, y: inf }"]],
		"the element stays where it is sideways"
	);
	assert_eq!(
		handle.offset(),
		point(px(-40.), px(-120.)),
		"only the host knows where the bottom is"
	);
}

/// The op that animates node 1's scroll to `y` with a spring of stiffness 700 and damping 0.9.
fn animated_to(y: f32) -> String {
	format!(
		"AnimateScrollTo {{ node: NodeId(1), x: 0.0, y: {y:?}, timing: Timing {{ kind: Spring, \
		 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 700.0, damping_ratio: 0.9, delay: 0.0 }} }}"
	)
}

#[test]
fn an_offset_that_a_handle_animates_to_reaches_the_host_with_its_timing() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.take_batches();

	app.update(|_| handle.animate_to(point(px(0.), px(-300.)), Timing::spring(700., 0.9)));
	assert_eq!(batches(&mut app), [[animated_to(300.)]]);
	assert_eq!(renders(&mut app, &scroller), 1);
	assert_eq!(
		handle.offset(),
		point(px(0.), px(0.)),
		"the handle has where the host last said the element is until it says it moved"
	);

	app.scroll(NodeId(1), 0., 120.);
	assert_eq!(handle.offset(), point(px(0.), px(-120.)));
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"the host is asked for the scroll once"
	);
}

#[test]
fn the_last_offset_that_a_handle_is_asked_for_in_a_turn_is_the_one_sent() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.take_batches();

	app.update(|_| {
		handle.animate_to(point(px(0.), px(-300.)), Timing::spring(700., 0.9));
		handle.set_offset(point(px(0.), px(-100.)));
	});
	assert_eq!(batches(&mut app), [[
		"ScrollTo { node: NodeId(1), x: 0.0, y: 100.0 }"
	]]);

	app.update(|_| {
		handle.set_offset(point(px(0.), px(-100.)));
		handle.animate_to(point(px(0.), px(-200.)), Timing::spring(700., 0.9));
	});
	assert_eq!(batches(&mut app), [[animated_to(200.)]]);
}

#[test]
fn a_host_that_attaches_before_the_last_one_glided_the_element_starts_it_where_that_one_had_it() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.update(|_| handle.animate_to(point(px(0.), px(-300.)), Timing::spring(700., 0.9)));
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
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll)), Set(ReportsScrollLayout(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn an_offset_waits_for_the_host_to_apply_the_batch_it_has() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.take_batches();
	app.hold_acknowledgements();

	app.update(|_| handle.set_offset(point(px(0.), px(-100.))));
	app.update(|_| handle.set_offset(point(px(0.), px(-200.))));
	assert_eq!(
		batches(&mut app),
		[["ScrollTo { node: NodeId(1), x: 0.0, y: 100.0 }"]],
		"the host has not applied the batch with the first offset"
	);

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	assert_eq!(batches(&mut app), [[
		"ScrollTo { node: NodeId(1), x: 0.0, y: 200.0 }"
	]]);
}

#[test]
fn an_offset_set_before_the_element_is_shown_goes_with_the_batch_that_shows_it() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, |_| div().into_any_element());
	let handle = handle(&mut app, &scroller);
	app.take_batches();

	app.update(|_| handle.set_offset(point(px(0.), px(-300.))));
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"no view is the handle's yet"
	);

	show(&mut app, &scroller, tracked_list);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll)), Set(ReportsScrollLayout(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"ScrollTo { node: NodeId(1), x: 0.0, y: 300.0 }",
	]]);
}

#[test]
fn an_element_that_is_shown_later_is_scrolled_to_what_its_handle_was_asked_for_last() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, |_| div().into_any_element());
	let handle = handle(&mut app, &scroller);
	app.take_batches();

	app.update(|_| {
		handle.set_offset(point(px(0.), px(-300.)));
		handle.scroll_to_bottom();
	});
	show(&mut app, &scroller, tracked_list);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll)), Set(ReportsScrollLayout(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"ScrollTo { node: NodeId(1), x: 0.0, y: inf }",
	]]);
}

#[test]
fn an_offset_that_the_host_was_sent_is_not_sent_again_by_a_render() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.update(|_| handle.set_offset(point(px(0.), px(-300.))));
	app.take_batches();

	show(&mut app, &scroller, tracked_list);
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"the host has not said where the element is, and is not asked again"
	);
}

#[test]
fn an_element_that_is_given_a_handle_is_scrolled_to_the_offset_of_the_handle() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	app.scroll(NodeId(1), 0., 120.);
	app.take_batches();

	show(&mut app, &scroller, |scroller| {
		let list = div()
			.id("other list")
			.overflow_y_scroll()
			.track_scroll(&scroller.handle);
		div().child(list).into_any_element()
	});
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(2), kind: ScrollY }",
			"SetProps { node: NodeId(2), props: [Set(OverflowY(Scroll)), Set(ReportsScrollLayout(true))] }",
			"SetChildren { node: NodeId(0), children: [NodeId(2)] }",
			"Delete { node: NodeId(1) }",
			"ScrollTo { node: NodeId(2), x: 0.0, y: 120.0 }",
		]],
		"the new view starts at the top, and the handle is where the old one was"
	);

	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	app.take_batches();
	show(&mut app, &scroller, |_| {
		let list = div()
			.id("list")
			.overflow_y_scroll()
			.track_scroll(&ScrollHandle::new());
		div().child(list).into_any_element()
	});
	assert_eq!(
		batches(&mut app),
		[[""; 0]; 0],
		"a view at the top is where a new handle is"
	);
}

#[test]
fn a_host_that_attaches_later_is_told_how_far_each_element_was_scrolled() {
	let mut app = TestApp::new();
	open(&mut app, |_| {
		div()
			.child("title")
			.child(div().id("list").overflow_y_scroll())
			.child(div().id("row").overflow_x_scroll())
			.into_any_element()
	});
	app.scroll(NodeId(2), 0., 80.);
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
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"title\"))] }",
		"Create { node: NodeId(2), kind: ScrollY }",
		"SetProps { node: NodeId(2), props: [Set(OverflowY(Scroll))] }",
		"ScrollTo { node: NodeId(2), x: 0.0, y: 80.0 }",
		"Create { node: NodeId(3), kind: ScrollX }",
		"SetProps { node: NodeId(3), props: [Set(OverflowX(Scroll))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2), NodeId(3)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_host_that_attaches_before_the_last_one_reported_an_offset_is_asked_for_it() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.update(|_| handle.set_offset(point(px(0.), px(-300.))));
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
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(OverflowY(Scroll)), Set(ReportsScrollLayout(true))] }",
		"ScrollTo { node: NodeId(1), x: 0.0, y: 300.0 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_click_made_before_the_host_applies_an_offset_runs_the_listeners_of_the_window() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, |scroller| {
		let clicked = scroller.handle.clone();
		let list = div()
			.id("list")
			.overflow_y_scroll()
			.track_scroll(&scroller.handle)
			.on_click(move |_, _, _| clicked.set_offset(point(px(0.), px(-200.))));
		div().child(list).into_any_element()
	});
	let handle = handle(&mut app, &scroller);
	app.take_batches();
	app.hold_acknowledgements();

	app.update(|_| handle.set_offset(point(px(0.), px(-100.))));
	app.click(NodeId(1));
	assert_eq!(
		handle.offset(),
		point(px(0.), px(-200.)),
		"a batch that only scrolls changes no node, so the host shows the window as it is"
	);
}

#[test]
fn a_scroll_that_a_host_reported_before_another_took_its_place_is_dropped() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});

	app.send(HostEvent::Scroll {
		attachment: AttachmentId(1),
		node: NodeId(1),
		x: 0.,
		y: 80.,
	});
	assert_eq!(handle.offset(), point(px(0.), px(0.)));
}

#[test]
fn a_scroll_of_a_view_that_the_last_batch_deleted_is_dropped() {
	let mut app = TestApp::new();
	let scroller = open(&mut app, tracked_list);
	let handle = handle(&mut app, &scroller);
	app.take_batches();
	app.hold_acknowledgements();

	show(&mut app, &scroller, |_| div().into_any_element());
	app.scroll(NodeId(1), 0., 120.);
	assert_eq!(
		handle.offset(),
		point(px(0.), px(0.)),
		"the handle tracks no element when the report comes"
	);
	assert_eq!(renders(&mut app, &scroller), 2);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// Two lists, nodes 2 and 3, and a pad that is node 1. Each render logs how far the lists are
/// scrolled. A mouse down on the pad waits at the gate, so the test decides what is on the app's
/// queue when the app comes back to it.
struct GatedLists {
	log: Sender<String>,
	gate: Receiver<()>,
	first: ScrollHandle,
	second: ScrollHandle,
}

impl Render for GatedLists {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scrolled = |handle: &ScrollHandle| f32::from(handle.offset().y);
		let entry = format!("{} and {}", scrolled(&self.first), scrolled(&self.second));
		self.log.send(entry).expect("the test outlives the app");
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|lists, _, _, _| {
				lists
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				lists.gate.recv().expect("the test opens the gate");
			}),
		);
		let list = |id, handle| div().id(id).overflow_y_scroll().track_scroll(handle);
		div()
			.child(pad)
			.child(list("first", &self.first))
			.child(list("second", &self.second))
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_of_the_scrolls_of_an_element_that_it_missed() {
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
				cx.new(|_| GatedLists {
					log: log_sender,
					gate,
					first: ScrollHandle::new(),
					second: ScrollHandle::new(),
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
	let scroll = |node, y| {
		send(HostEvent::Scroll {
			attachment: ATTACHMENT,
			node: NodeId(node),
			x: 0.,
			y,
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
	assert_eq!(logged(), "0 and 0");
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
	scroll(2, 1.);
	scroll(2, 2.);
	scroll(3, 7.);
	scroll(2, 3.);
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(
		logged(),
		"-3 and -7",
		"the app catches up to both elements' latest scrolls in one render"
	);

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
	assert!(
		log.try_recv().is_err(),
		"the app renders once for the scrolls it missed"
	);
}
