//! A driven value that presses move is given to the host before the first node that presses it,
//! is named once by each node whose element presses it, which makes the node clickable, and goes
//! with its last handle.

mod batches;

use batches::batches;
use gpui::android::{
	AttachmentId, DrivenElement, DrivenValue, HostEvent, RippleElement, TestApp, Timing, ValueId,
};
use gpui::prelude::*;
use gpui::{Entity, Window, WindowOptions, div, px, rgba};

/// Shows two boxes in a group, of which the first `pressing` press the value, each twice. If
/// `grouped`, the group is a click target, and the boxes that press the value also give a ripple
/// to show while it is pressed.
struct Screen {
	value: Option<Entity<DrivenValue>>,
	pressing: usize,
	grouped: bool,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let boxes = div().children((0..2).map(|index| {
			let button = div().size(px(10.));
			match &self.value {
				Some(value) if index < self.pressing => button
					.presses(value)
					.presses(value)
					.when(self.grouped, |button| {
						button.group_ripple("boxes", rgba(0x0000_0080))
					}),
				_ => button,
			}
		}));
		let boxes = boxes.id("boxes").group("boxes");
		boxes.when(self.grouped, |boxes| boxes.on_click(|_, _, _| {}))
	}
}

fn open(
	app: &mut TestApp, make: impl FnOnce(&mut Context<DrivenValue>) -> DrivenValue, pressing: usize,
) -> (Entity<Screen>, Entity<DrivenValue>) {
	app.update(|cx| {
		let value = cx.new(make);
		let screen = cx.new(|_| Screen {
			value: Some(value.clone()),
			pressing,
			grouped: false,
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(screen, value)
	})
}

fn pressed(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::pressed(Timing::spring(400., 1.), Timing::spring(200., 0.5), cx)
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
fn a_value_is_given_to_the_host_before_the_nodes_that_press_it_and_goes_with_its_last_handle() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, pressed, 0);
	let unpressed = batches(&mut app).concat();
	assert!(
		unpressed.iter().all(|op| !op.contains("Value")),
		"no node presses the value: {unpressed:?}"
	);

	update(&mut app, &screen, |screen| screen.pressing = 2);
	let pressing = "props: [Set(Clickable(true)), Set(PressValues([ValueId(0)]))] }";
	assert_eq!(batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.0, source: Pressed { press: Timing { kind: \
		 Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, \
		 damping_ratio: 1.0, delay: 0.0 }, release: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, \
		 x2: 0.0, y2: 0.0, stiffness: 200.0, damping_ratio: 0.5, delay: 0.0 } } }",
		&format!("SetProps {{ node: NodeId(1), {pressing}"),
		&format!("SetProps {{ node: NodeId(2), {pressing}"),
	]);

	update(&mut app, &screen, |screen| screen.pressing = 1);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(2), props: [Reset(Clickable), Reset(PressValues)] }",
	]);

	drop(value);
	update(&mut app, &screen, |screen| screen.value = None);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(Clickable), Reset(PressValues)] }",
		"DeleteValue { value: ValueId(0) }",
	]);
}

#[test]
fn a_node_that_presses_a_value_stays_clickable_and_shows_its_own_press_and_not_its_group_s() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, pressed, 0);
	batches(&mut app);

	update(&mut app, &screen, |screen| {
		screen.pressing = 1;
		screen.grouped = true;
	});
	let ops = batches(&mut app).concat();
	assert_eq!(
		ops.last().map(String::as_str),
		Some(
			"SetProps { node: NodeId(1), props: [Set(Clickable(true)), Set(PressValues([ValueId(0)]))] }"
		),
		"{ops:?}"
	);
}

#[test]
fn another_host_is_given_the_value_before_the_node_that_presses_it() {
	let mut app = TestApp::new();
	let (_screen, _value) = open(&mut app, pressed, 1);
	batches(&mut app);
	app.value_changed(ValueId(0), 1.);
	batches(&mut app);

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops[0].starts_with("CreateValue { value: ValueId(0), number: 1.0, source: Pressed {"),
		"the value comes first, at the app's number, which the host does not start it at: {ops:?}"
	);
	assert!(
		ops.iter()
			.any(|op| op.starts_with("SetProps { node: NodeId(1)")
				&& op.ends_with("Set(Clickable(true)), Set(PressValues([ValueId(0)]))] }")),
		"the node presses the value again: {ops:?}"
	);
}

#[test]
#[should_panic(
	expected = "an element, a drag or a list presses only a value that `DrivenValue::pressed` made"
)]
fn an_element_that_presses_a_value_that_presses_do_not_move_panics() {
	let mut app = TestApp::new();
	open(&mut app, |cx| DrivenValue::free(0., cx), 1);
	batches(&mut app);
}

#[test]
#[should_panic(expected = "only the host moves a value that is not free")]
fn the_app_does_not_set_a_value_that_presses_move() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, pressed, 1);
	app.update(|cx| value.update(cx, |value, cx| value.set(1., cx)));
}
