//! A driven value that an element's scrolls move is given to the host before the node that names
//! it, is named by that node while the element tracks its handle or shows its list state, and
//! goes with the handle or state.

mod batches;

use batches::batches;
use gpui::android::{AttachmentId, DrivenValue, FrameHandle, HostEvent, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	Axis, Entity, ListAlignment, ListState, ScrollHandle, Window, WindowOptions, div, list, point,
	px,
};

const CREATE_OFFSET: &str =
	"CreateValue { value: ValueId(0), number: 0.0, source: ScrollOffset { axis: Vertical } }";
const CREATE_MOVEMENT: &str = "CreateValue { value: ValueId(1), number: 0.0, source: \
                               ScrollMovement { axis: Vertical, min: 0.0, max: 56.0 } }";

/// Shows an element that scrolls, which tracks the handle while `tracked`, and a list of the
/// state, if there is one.
struct Screen {
	handle: Option<ScrollHandle>,
	tracked: bool,
	list: Option<ListState>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let scroller = div().id("scroller").overflow_y_scroll().h(px(100.));
		let scroller = match &self.handle {
			Some(handle) if self.tracked => scroller.track_scroll(handle),
			_ => scroller,
		};
		let log = self.list.clone().map(|state| {
			list(state, |item, _, _| {
				format!("item {item}").into_any_element()
			})
		});
		div().child(scroller).children(log)
	}
}

fn open(app: &mut TestApp, screen: Screen) -> Entity<Screen> {
	app.update(|cx| {
		let screen = cx.new(|_| screen);
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	})
}

/// Opens a screen whose element that scrolls moves an offset value and a movement value while
/// it is `tracked`.
fn open_scroller(app: &mut TestApp, tracked: bool) -> (Entity<Screen>, [Entity<DrivenValue>; 2]) {
	let handle = ScrollHandle::new();
	let values = app.update(|cx| {
		[
			cx.new(|cx| DrivenValue::scroll_offset(&handle, Axis::Vertical, cx)),
			cx.new(|cx| DrivenValue::scroll_movement(&handle, Axis::Vertical, 0.0..=56.0, cx)),
		]
	});
	let screen = Screen {
		handle: Some(handle),
		tracked,
		list: None,
	};
	(open(app, screen), values)
}

fn update(app: &mut TestApp, screen: &Entity<Screen>, change: impl FnOnce(&mut Screen)) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			change(screen);
			cx.notify();
		});
	});
}

#[test]
fn values_that_an_element_s_scrolls_move_are_given_to_the_host_before_its_node_names_them() {
	let mut app = TestApp::new();
	let (screen, _values) = open_scroller(&mut app, false);
	let untracked = batches(&mut app).concat();
	assert!(
		untracked.iter().all(|op| !op.contains("Value")),
		"no node names the values: {untracked:?}"
	);

	update(&mut app, &screen, |screen| screen.tracked = true);
	assert_eq!(batches(&mut app).concat(), [
		CREATE_OFFSET,
		CREATE_MOVEMENT,
		"SetProps { node: NodeId(1), props: [Set(ScrollValues([ValueId(0), ValueId(1)])), Set(ReportsScrollLayout(true))] }",
	]);
}

#[test]
fn a_list_s_scrolls_move_the_values_of_its_state() {
	let mut app = TestApp::new();
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	let _values = app.update(|cx| {
		[
			cx.new(|cx| DrivenValue::list_offset(&state, cx)),
			cx.new(|cx| DrivenValue::list_movement(&state, -8.0..=0.0, cx)),
		]
	});
	open(&mut app, Screen {
		handle: None,
		tracked: false,
		list: Some(state),
	});
	let ops = batches(&mut app).concat();
	let create = ops
		.iter()
		.position(|op| op.starts_with("CreateValue"))
		.expect("the values are given to the host");
	assert_eq!(ops[create..create + 2], [
		CREATE_OFFSET,
		"CreateValue { value: ValueId(1), number: -8.0, source: ScrollMovement { axis: Vertical, \
		 min: -8.0, max: 0.0 } }"
	]);
	let named = ops
		.iter()
		.position(|op| op.contains("Set(ScrollValues([ValueId(0), ValueId(1)]))"))
		.expect("the list names the values");
	assert!(ops[named].starts_with("SetProps { node: NodeId(2)"));
	assert!(create < named, "{ops:?}");
}

#[test]
fn a_list_movement_can_range_up_to_a_frame_s_length() {
	let mut app = TestApp::new();
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	let _value = app.update(|cx| {
		let header = FrameHandle::new(cx);
		let travel = header.height().times(-1.) + px(8.);
		cx.new(|cx| DrivenValue::list_movement(&state, travel, cx))
	});
	open(&mut app, Screen {
		handle: None,
		tracked: false,
		list: Some(state),
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.contains(
			&"CreateValue { value: ValueId(0), number: 0.0, source: ScrollMovementToFrame { \
			  axis: Vertical, frame: FrameId(0), quantity: Height, scale: -1.0, offset: 8.0 } }"
				.to_owned()
		),
		"{ops:?}"
	);
}

#[test]
fn a_value_made_after_its_element_was_shown_is_named_with_no_notify_of_the_view_that_shows_it() {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	let state = ListState::new(3, ListAlignment::Top, px(0.));
	open(&mut app, Screen {
		handle: Some(handle.clone()),
		tracked: true,
		list: Some(state.clone()),
	});
	app.take_batches();

	let _offset =
		app.update(|cx| cx.new(|cx| DrivenValue::scroll_offset(&handle, Axis::Vertical, cx)));
	assert_eq!(batches(&mut app).concat(), [
		CREATE_OFFSET,
		"SetProps { node: NodeId(1), props: [Set(ScrollValues([ValueId(0)]))] }",
	]);

	let _movement =
		app.update(|cx| cx.new(|cx| DrivenValue::list_movement(&state, -8.0..=0.0, cx)));
	assert_eq!(batches(&mut app).concat(), [
		"CreateValue { value: ValueId(1), number: -8.0, source: ScrollMovement { axis: Vertical, \
		 min: -8.0, max: 0.0 } }",
		"SetProps { node: NodeId(2), props: [Set(ScrollValues([ValueId(1)]))] }",
	]);
}

#[test]
fn a_node_names_the_values_only_while_its_element_tracks_their_handle() {
	let mut app = TestApp::new();
	let (screen, values) = open_scroller(&mut app, true);
	app.take_batches();

	update(&mut app, &screen, |screen| screen.tracked = false);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(ScrollValues), Reset(ReportsScrollLayout)] }"
	]);

	update(&mut app, &screen, |screen| screen.tracked = true);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Set(ScrollValues([ValueId(0), ValueId(1)])), \
		 Set(ReportsScrollLayout(true))] }"
	]);

	drop(values);
	update(&mut app, &screen, |screen| screen.handle = None);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(ScrollValues), Reset(ReportsScrollLayout)] }",
		"DeleteValue { value: ValueId(0) }",
		"DeleteValue { value: ValueId(1) }",
	]);
}

#[test]
fn another_host_has_a_movement_value_at_the_last_number_the_app_had_and_the_scroll_where_it_was() {
	let mut app = TestApp::new();
	let _scroller = open_scroller(&mut app, true);
	app.take_batches();
	app.scroll(NodeId(1), 0., 80.);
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
		CREATE_OFFSET,
		CREATE_MOVEMENT,
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: ScrollY }",
		"SetProps { node: NodeId(1), props: [Set(Height(Dp(100.0))), \
		 Set(ScrollValues([ValueId(0), ValueId(1)])), Set(OverflowY(Hidden)), \
		 Set(ReportsScrollLayout(true))] }",
		"ScrollTo { node: NodeId(1), x: 0.0, y: 80.0 }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
#[should_panic = "only the host moves a value that is not free"]
fn setting_a_value_that_scrolls_move_panics() {
	let mut app = TestApp::new();
	let (_screen, [offset, _]) = open_scroller(&mut app, true);
	app.update(|cx| offset.update(cx, |offset, cx| offset.set(1., cx)));
}

#[test]
#[should_panic = "a scroll moves a value in a range of finite numbers, from the lower to the higher"]
fn a_movement_range_out_of_order_is_refused_where_the_value_is_made() {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	app.update(|cx| {
		cx.new(|cx| DrivenValue::scroll_movement(&handle, Axis::Vertical, 1.0..=0.0, cx))
	});
}

#[test]
fn an_offset_value_starts_at_how_far_its_handle_is_scrolled() {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	handle.set_offset(point(px(0.), px(-30.)));
	let offset =
		app.update(|cx| cx.new(|cx| DrivenValue::scroll_offset(&handle, Axis::Vertical, cx)));
	assert_eq!(app.update(|cx| offset.read(cx).number()), 30.);
}

/// An element that tracks the handle and does not scroll.
struct Still(ScrollHandle);

impl Render for Still {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().id("still").h(px(100.)).track_scroll(&self.0)
	}
}

#[test]
fn an_element_that_does_not_scroll_names_no_values_of_the_handle_it_tracks() {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	let _offset =
		app.update(|cx| cx.new(|cx| DrivenValue::scroll_offset(&handle, Axis::Vertical, cx)));
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Still(handle)))
			.expect("the app has no window yet");
	});
	let ops = batches(&mut app).concat();
	assert!(ops.iter().all(|op| !op.contains("Value")), "{ops:?}");
}
