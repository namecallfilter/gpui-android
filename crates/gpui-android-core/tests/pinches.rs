//! A pinch that an element declares is its node's `Pinch` prop, which names the free values it moves,
//! that the host is given first. Where it ended reaches app code through each value, as a drag's end
//! does.

mod batches;

use std::time::Duration;

use batches::batches;
use gpui::android::{DrivenElement, DrivenValue, Pinch, Repeat, TestApp};
use gpui::prelude::*;
use gpui::{Entity, Window, WindowOptions, div, px};

/// A box that declares a pinch, if it has one.
struct Pinching(Option<Pinch>);

impl Render for Pinching {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.size(px(10.))
			.when_some(self.0.clone(), DrivenElement::pinch)
	}
}

/// Opens a window that shows a box with the pinch that `pinch` makes of four free values.
fn open(
	app: &mut TestApp, pinch: impl FnOnce(&[Entity<DrivenValue>; 4]) -> Pinch,
) -> Entity<Pinching> {
	app.update(|cx| {
		let values = [1., 0., 0., 0.].map(|number| cx.new(|cx| DrivenValue::free(number, cx)));
		let pinching = cx.new(|_| Pinching(Some(pinch(&values))));
		let root = pinching.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		pinching
	})
}

fn set(app: &mut TestApp, pinching: &Entity<Pinching>, pinch: Option<Pinch>) {
	app.update(|cx| {
		pinching.update(cx, |pinching, cx| {
			pinching.0 = pinch;
			cx.notify();
		});
	});
}

#[test]
fn a_pinch_is_given_to_the_host_after_its_values_and_is_reset_when_the_element_stops_pinching() {
	let mut app = TestApp::new();
	let pinching = open(&mut app, |[scale, rotation, x, y]| {
		Pinch::new()
			.scale(scale, 0.5..=4.)
			.rotate(rotation)
			.pan(x, y)
	});
	let ops = batches(&mut app).concat();
	let set_pinch = ops
		.iter()
		.position(|op| {
			op.contains(
				"Set(Pinch(Some(Pinch { scale: Some(ValueId(0)), min_scale: 0.5, max_scale: 4.0, \
				 rotation: Some(ValueId(1)), pan_x: Some(ValueId(2)), pan_y: Some(ValueId(3)), \
				 min_pan_x: -inf, max_pan_x: inf, min_pan_y: -inf, max_pan_y: inf, coast: None })))",
			)
		})
		.unwrap_or_else(|| panic!("the box declares the pinch: {ops:?}"));
	let created = ops[..set_pinch]
		.iter()
		.filter(|op| op.starts_with("CreateValue"))
		.count();
	assert_eq!(created, 4, "{ops:?}");

	set(&mut app, &pinching, None);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Pinch)] }",
		"DeleteValue { value: ValueId(0) }",
		"DeleteValue { value: ValueId(1) }",
		"DeleteValue { value: ValueId(2) }",
		"DeleteValue { value: ValueId(3) }",
	]);
}

#[test]
fn a_pinch_that_only_rotates_names_one_value_and_keeps_the_scale() {
	let mut app = TestApp::new();
	open(&mut app, |[_, rotation, ..]| Pinch::new().rotate(rotation));
	let ops = batches(&mut app).concat().join(" ");
	assert!(
		ops.contains(
			"Pinch { scale: None, min_scale: 1.0, max_scale: 1.0, rotation: Some(ValueId(1)), \
			 pan_x: None, pan_y: None, min_pan_x: -inf, max_pan_x: inf, min_pan_y: -inf, \
			 max_pan_y: inf, coast: None }"
		),
		"{ops}"
	);
}

#[test]
fn a_pinch_that_pans_gives_the_host_the_bounds_of_its_pan_and_how_it_coasts() {
	let mut app = TestApp::new();
	open(&mut app, |[_, _, x, y]| {
		Pinch::new()
			.pan(x, y)
			.pan_bounds(-100.0..=100.0, 0.0..=50.0)
			.coast(1.5)
	});
	let ops = batches(&mut app).concat().join(" ");
	assert!(
		ops.contains(
			"pan_x: Some(ValueId(2)), pan_y: Some(ValueId(3)), min_pan_x: -100.0, max_pan_x: \
			 100.0, min_pan_y: 0.0, max_pan_y: 50.0, coast: Some(1.5) }"
		),
		"{ops}"
	);
}

#[test]
#[should_panic(expected = "only a pinch that pans has pan bounds or coasts")]
fn a_pinch_that_coasts_without_panning_panics() {
	open(&mut TestApp::new(), |[scale, ..]| {
		Pinch::new().scale(scale, 0.5..=2.).coast(1.)
	});
}

#[test]
#[should_panic(
	expected = "a pinch's pan is kept between two numbers, from the lower to the higher"
)]
fn a_pinch_whose_pan_bounds_are_reversed_panics() {
	let _ = Pinch::new().pan_bounds(10.0..=0.0, 0.0..=1.0);
}

#[test]
#[should_panic(expected = "a pinch scales, rotates or pans its element")]
fn a_pinch_that_moves_nothing_panics() {
	open(&mut TestApp::new(), |_| Pinch::new());
}

#[test]
#[should_panic(expected = "a pinch moves a different value for each thing it does")]
fn a_pinch_that_moves_a_value_twice_panics() {
	open(&mut TestApp::new(), |[x, ..]| Pinch::new().pan(x, x));
}

#[test]
#[should_panic(expected = "a pinch moves only values that `DrivenValue::free` made")]
fn a_pinch_of_a_value_that_is_not_free_panics() {
	let mut app = TestApp::new();
	let second = Duration::from_secs(1);
	let looping = app.update(|cx| cx.new(|cx| DrivenValue::looping(second, Repeat::Restart, cx)));
	open(&mut app, |_| Pinch::new().rotate(&looping));
}

#[test]
#[should_panic(expected = "a pinch's scale is kept between finite numbers above 0")]
fn a_pinch_that_scales_to_nothing_panics() {
	open(&mut TestApp::new(), |[scale, ..]| {
		Pinch::new().scale(scale, 0.0..=1.)
	});
}
