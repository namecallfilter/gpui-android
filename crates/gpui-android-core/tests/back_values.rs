//! A driven value that the system's back gesture moves is given to the host before the node of the
//! back handler that names it, and the app moves it with commands as it does a free one. A value
//! dropped with its handler goes after the handler's node, so that the host cancels the handler's
//! gesture first. A back says whether the gesture settled the value, which has the number the host
//! told it by then.

mod batches;

use batches::batches;
use gpui::android::{
	BackEvent, BackHandlingElement, DrivenValue, NodeId, TestApp, Timing, ValueId,
};
use gpui::prelude::*;
use gpui::{Entity, Window, WindowOptions, div, px};

/// Shows a page that handles back, while `page` says so, whose back gesture moves `value` if there
/// is one.
struct Screen {
	value: Option<Entity<DrivenValue>>,
	page: bool,
	/// Whether each back the page took settled its value, and the value's number then.
	heard: Vec<(bool, Option<f32>)>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let heard = cx.listener(|screen: &mut Self, event: &BackEvent, _, cx| {
			let number = screen.value.as_ref().map(|value| value.read(cx).number());
			screen.heard.push((event.settled, number));
		});
		div().when(self.page, |root| {
			let page = div().size(px(10.)).on_back(heard);
			root.child(match &self.value {
				Some(value) => page.back_value(value),
				None => page,
			})
		})
	}
}

fn open(
	app: &mut TestApp, make: impl FnOnce(&mut Context<DrivenValue>) -> DrivenValue,
) -> (Entity<Screen>, Entity<DrivenValue>) {
	app.update(|cx| {
		let value = cx.new(make);
		let screen = cx.new(|_| Screen {
			value: Some(value.clone()),
			page: true,
			heard: Vec::new(),
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(screen, value)
	})
}

fn back(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::back(Timing::spring(400., 1.), cx)
}

fn update(app: &mut TestApp, screen: &Entity<Screen>, change: impl FnOnce(&mut Screen)) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			change(screen);
			cx.notify();
		});
	});
}

const CREATE: &str = "CreateValue { value: ValueId(0), number: 0.0, source: Back { settle: Timing \
                      { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
                      stiffness: 400.0, damping_ratio: 1.0, delay: 0.0 } } }";

/// The node of the page.
const PAGE_NODE: NodeId = NodeId(1);

/// The end of the props of the page, which handles back first and names the value.
const PAGE: &str = "Set(BackHandler(Some(1))), Set(BackValue(Some(ValueId(0))))] }";

#[test]
fn a_value_is_given_to_the_host_before_the_back_handler_that_names_it() {
	let mut app = TestApp::new();
	let (_screen, _value) = open(&mut app, back);
	let ops = batches(&mut app).concat();
	let created = ops.iter().position(|op| op == CREATE);
	let named = ops
		.iter()
		.position(|op| op.starts_with("SetProps { node: NodeId(1),") && op.ends_with(PAGE));
	assert!(
		created.is_some() && created < named,
		"the value comes before the page that names it: {ops:?}"
	);
}

#[test]
fn the_app_sets_and_animates_a_back_value() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, back);
	batches(&mut app);

	app.update(|cx| {
		value.update(cx, |value, cx| value.set(0.5, cx));
	});
	assert_eq!(batches(&mut app).concat(), [
		"SetValue { value: ValueId(0), number: 0.5 }"
	]);

	let _settled = app.update(|cx| {
		value.update(cx, |value, cx| {
			value.animate_to(1., Timing::spring(400., 1.), cx)
		})
	});
	assert_eq!(batches(&mut app).concat(), [
		"AnimateValue { value: ValueId(0), token: 2, target: 1.0, timing: Timing { kind: Spring, \
		 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: \
		 1.0, delay: 0.0 } }"
	]);
}

#[test]
fn a_back_says_whether_it_settled_the_value_which_has_the_hosts_number_though_unobserved() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, back);
	batches(&mut app);

	app.back(PAGE_NODE, true);
	app.value_changed(ValueId(0), -1.);
	app.settled_back(PAGE_NODE);

	assert_eq!(app.update(|cx| screen.read(cx).heard.clone()), [
		(false, Some(0.)),
		(true, Some(-1.))
	]);
	let ops = batches(&mut app).concat();
	assert!(
		!ops.iter().any(|op| op.starts_with("ObserveValue")),
		"telling the app where a gesture settled the value does not observe it: {ops:?}"
	);
}

#[test]
fn a_value_dropped_with_its_handler_goes_after_the_handler_s_node() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, back);
	batches(&mut app);

	drop(value);
	update(&mut app, &screen, |screen| {
		screen.page = false;
		screen.value = None;
	});
	let ops = batches(&mut app).concat();
	let removed = ops.iter().position(|op| op == "Delete { node: NodeId(1) }");
	let deleted = ops
		.iter()
		.position(|op| op == "DeleteValue { value: ValueId(0) }");
	assert!(
		removed.is_some() && removed < deleted,
		"the host cancels the gesture of the handler, which goes first: {ops:?}"
	);
}

#[test]
#[should_panic(
	expected = "an element's back gesture moves only a value that `DrivenValue::back` made"
)]
fn an_element_whose_back_gesture_moves_a_value_that_is_not_back_linked_panics() {
	let mut app = TestApp::new();
	open(&mut app, |cx| DrivenValue::free(0., cx));
	batches(&mut app);
}

#[test]
#[should_panic(
	expected = "an element's back gesture moves a value only if the element has a back listener"
)]
fn an_element_with_no_back_listener_that_names_a_back_value_panics() {
	struct Bare(Entity<DrivenValue>);

	impl Render for Bare {
		fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
			div().back_value(&self.0)
		}
	}

	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(back);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Bare(value)))
			.expect("the app has no window yet");
	});
	batches(&mut app);
}
