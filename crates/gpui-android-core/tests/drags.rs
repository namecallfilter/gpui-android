//! A drag that an element declares is its node's `Drag` prop, which names a free value that the
//! host is given first. Where a drag ended reaches app code through the value, never a node.

mod batches;

use batches::batches;
use gpui::android::{
	AttachmentId, Drag, DragBound, DragEnded, DragReleased, DragStarted, DrivenElement,
	DrivenValue, HostEvent, NodeId, TestApp, Timing, ValueId,
};
use gpui::prelude::*;
use gpui::{Axis, Entity, ListAlignment, ListState, Window, WindowOptions, div, list, px};

/// The list of the [`Screen`], after its box.
const LIST: NodeId = NodeId(2);

/// Shows a box that declares `drag` of the first value if there is one, and a list whose row `i`
/// drags value `i + 1` along the other axis, and keeps which values' drags started and were let
/// go, with whether the value was dragging as it told of it, and where each value's drags ended.
struct Screen {
	values: Vec<Entity<DrivenValue>>,
	drag: Option<fn(&Entity<DrivenValue>) -> Drag>,
	rows: ListState,
	started: Vec<(usize, bool)>,
	released: Vec<(usize, DragReleased, bool)>,
	ended: Vec<(usize, DragEnded)>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let mut dragged = div().size(px(10.));
		if let Some(drag) = self.drag {
			dragged = dragged.drag(drag(&self.values[0]));
		}
		let row = cx.processor(|screen: &mut Self, item: usize, _, _| {
			let value = &screen.values[item + 1];
			div()
				.size(px(10.))
				.drag(Drag::new(Axis::Horizontal, value))
				.into_any_element()
		});
		div().child(dragged).child(list(self.rows.clone(), row))
	}
}

/// Opens a window that shows a screen of three free values at 0, with two rows, whose box
/// declares the drag that `drag` makes, if any.
fn open(app: &mut TestApp, drag: Option<fn(&Entity<DrivenValue>) -> Drag>) -> Entity<Screen> {
	let screen = app.update(|cx| {
		let screen = cx.new(|cx| {
			let values: Vec<_> = (0..3)
				.map(|_| cx.new(|cx| DrivenValue::free(0., cx)))
				.collect();
			for (index, value) in values.iter().enumerate() {
				cx.subscribe(
					value,
					move |screen: &mut Screen, _, ended: &DragEnded, _| {
						screen.ended.push((index, *ended));
					},
				)
				.detach();
				cx.subscribe(
					value,
					move |screen: &mut Screen, value, _: &DragStarted, cx| {
						screen.started.push((index, value.read(cx).is_dragging()));
					},
				)
				.detach();
				cx.subscribe(
					value,
					move |screen: &mut Screen, value, released: &DragReleased, cx| {
						let dragging = value.read(cx).is_dragging();
						screen.released.push((index, *released, dragging));
					},
				)
				.detach();
			}
			Screen {
				values,
				drag,
				rows: ListState::new(2, ListAlignment::Top, px(0.)),
				started: Vec::new(),
				released: Vec::new(),
				ended: Vec::new(),
			}
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	});
	app.take_batches();
	screen
}

fn vertical(value: &Entity<DrivenValue>) -> Drag {
	Drag::new(Axis::Vertical, value)
}

fn update(app: &mut TestApp, screen: &Entity<Screen>, change: impl FnOnce(&mut Screen)) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			change(screen);
			cx.notify();
		});
	});
}

fn ended(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<(usize, DragEnded)> {
	app.update(|cx| screen.read(cx).ended.clone())
}

fn number(app: &mut TestApp, screen: &Entity<Screen>, index: usize) -> f32 {
	app.update(|cx| screen.read(cx).values[index].read(cx).number())
}

fn is_dragging(app: &mut TestApp, screen: &Entity<Screen>, index: usize) -> bool {
	app.update(|cx| screen.read(cx).values[index].read(cx).is_dragging())
}

#[test]
fn a_drag_is_given_to_the_host_after_its_value_and_is_reset_when_the_element_stops_dragging() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);

	update(&mut app, &screen, |screen| screen.drag = Some(vertical));
	assert_eq!(batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }",
		"SetProps { node: NodeId(1), props: [Set(Drag(Some(Drag { kind: Movement, axis: Vertical, \
		 value: ValueId(0), min: 0.0, max: 1.0, travel_unit: OwnSize, travel: 1.0, snap_points: \
		 [], settle: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
		 stiffness: 700.0, damping_ratio: 0.9, delay: 0.0 }, scrolls_content_at: Never, presses: [], \
		 velocity_threshold: None, positional_threshold: None, coast: None, after_long_press: \
		 false })))] }",
	]);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| {
			Drag::position(Axis::Vertical, value)
				.bounds(-1.0..=1.)
				.travel(px(-200.))
				.snap_points([-1., 0., 1.])
				.settle(Timing::spring(400., 1.))
		});
	});
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Set(Drag(Some(Drag { kind: Position, axis: Vertical, \
		 value: ValueId(0), min: -1.0, max: 1.0, travel_unit: Dp, travel: -200.0, snap_points: \
		 [-1.0, 0.0, 1.0], settle: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: \
		 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 1.0, delay: 0.0 }, scrolls_content_at: Never, presses: \
		 [], velocity_threshold: None, positional_threshold: None, coast: None, after_long_press: \
		 false })))] }",
	]);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| vertical(value).scrolls_content_at(DragBound::End));
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(
			|op| op.contains("Drag { kind: Movement") && op.contains("scrolls_content_at: End")
		),
		"{ops:?}"
	);

	update(&mut app, &screen, |screen| screen.drag = None);
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(Drag)] }",
	]);
}

#[test]
fn a_drag_may_keep_its_value_at_one_number() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| vertical(value).bounds(0.5..=0.5));
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains("min: 0.5, max: 0.5")),
		"{ops:?}"
	);
}

#[test]
fn a_drag_that_settles_moves_its_value_and_reaches_it_after_its_row_shows_another_item() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);
	app.list_range(LIST, 1, 0..1);
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op
			.contains("Set(Drag(Some(Drag { kind: Movement, axis: Horizontal, value: ValueId(1)")),
		"row 0 drags value 1: {ops:?}"
	);

	// The finger lifts from row 0 once the list shows row 1 in its place.
	app.list_range(LIST, 1, 1..2);
	app.take_batches();
	let settled = DragEnded::Settled {
		snap: None,
		number: 0.75,
	};
	app.drag_ended(ValueId(1), settled);
	assert_eq!(ended(&mut app, &screen), [(1, settled)]);
	assert_eq!(number(&mut app, &screen, 1), 0.75);
	assert_eq!(number(&mut app, &screen, 2), 0.);
}

#[test]
fn a_drag_that_a_command_cancels_leaves_the_value_at_the_command_s_number() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	app.update(|cx| {
		let value = screen.read(cx).values[0].clone();
		value.update(cx, |value, cx| value.set(0.25, cx));
	});
	app.drag_ended(ValueId(0), DragEnded::Cancelled(0.6));
	assert_eq!(ended(&mut app, &screen), [(0, DragEnded::Cancelled(0.6))]);
	assert_eq!(number(&mut app, &screen, 0), 0.25);
}

#[test]
fn a_drag_that_settled_before_the_host_had_a_command_leaves_the_value_at_the_command_s_number() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	app.hold_acknowledgements();
	app.update(|cx| {
		let value = screen.read(cx).values[0].clone();
		value.update(cx, |value, cx| value.set(0.25, cx));
	});
	let settled = DragEnded::Settled {
		snap: Some(1),
		number: 1.,
	};
	app.drag_ended(ValueId(0), settled);
	assert_eq!(ended(&mut app, &screen), [(0, settled)]);
	assert_eq!(number(&mut app, &screen, 0), 0.25);
}

#[test]
fn a_drag_that_settles_as_the_host_detaches_keeps_the_value_where_it_settled() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	let settled = DragEnded::Settled {
		snap: None,
		number: 0.5,
	};
	app.drag_ended(ValueId(0), settled);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(ended(&mut app, &screen), [(0, settled)]);
	assert_eq!(number(&mut app, &screen, 0), 0.5);
}

#[test]
fn a_value_is_dragging_from_the_start_of_its_drag_until_its_end() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	assert!(!is_dragging(&mut app, &screen, 0));

	app.drag_started(ValueId(0));
	assert_eq!(app.update(|cx| screen.read(cx).started.clone()), [(
		0, true
	)]);
	assert!(is_dragging(&mut app, &screen, 0));

	let settled = DragEnded::Settled {
		snap: None,
		number: 0.5,
	};
	app.drag_ended(ValueId(0), settled);
	assert_eq!(ended(&mut app, &screen), [(0, settled)]);
	assert!(!is_dragging(&mut app, &screen, 0));
}

#[test]
fn a_value_tells_where_the_finger_let_it_go_and_is_dragging_until_it_comes_to_rest() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	app.drag_started(ValueId(0));

	let released = DragReleased {
		snap: Some(1),
		target: 1.,
		velocity: 2.5,
		cancelled: false,
	};
	app.drag_released(ValueId(0), released);
	assert_eq!(app.update(|cx| screen.read(cx).released.clone()), [(
		0, released, true
	)]);
	assert_eq!(ended(&mut app, &screen), []);
	assert_eq!(number(&mut app, &screen, 0), 0.);

	let settled = DragEnded::Settled {
		snap: Some(1),
		number: 1.,
	};
	app.drag_ended(ValueId(0), settled);
	assert_eq!(ended(&mut app, &screen), [(0, settled)]);
	assert!(!is_dragging(&mut app, &screen, 0));
}

#[test]
fn a_drag_that_is_cancelled_leaves_its_value_not_dragging() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	app.drag_started(ValueId(0));
	app.drag_ended(ValueId(0), DragEnded::Cancelled(0.25));
	assert!(!is_dragging(&mut app, &screen, 0));
}

#[test]
fn a_drag_whose_end_the_host_did_not_tell_of_ends_cancelled_as_the_host_detaches() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Some(vertical));
	app.drag_started(ValueId(0));
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert!(!is_dragging(&mut app, &screen, 0));
	assert_eq!(ended(&mut app, &screen), [(0, DragEnded::Cancelled(0.))]);
}

/// Shows whether a finger drags the value that it drags.
struct Dragged {
	value: Entity<DrivenValue>,
}

impl Render for Dragged {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let shown = if self.value.read(cx).is_dragging() {
			"Dragging"
		} else {
			"Still"
		};
		div().drag(vertical(&self.value)).child(shown)
	}
}

#[test]
fn a_view_that_reads_whether_a_value_is_dragging_renders_again_as_the_drag_starts_and_ends() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|cx| Dragged {
				value: cx.new(|cx| DrivenValue::free(0., cx)),
			})
		})
		.expect("the app has no window yet");
	});
	app.take_batches();

	app.drag_started(ValueId(0));
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains(r#"Text("Dragging")"#)),
		"{ops:?}"
	);

	app.drag_ended(ValueId(0), DragEnded::Cancelled(0.));
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains(r#"Text("Still")"#)),
		"{ops:?}"
	);
}

#[test]
#[should_panic(expected = "an element drags only a value that `DrivenValue::free` made")]
fn an_element_that_drags_a_value_that_is_not_free_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx
			.new(|cx| DrivenValue::pressed(Timing::spring(400., 1.), Timing::spring(400., 1.), cx));
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Dragging(Drag::new(Axis::Vertical, &value)))
		})
		.expect("the app has no window yet");
	});
}

#[test]
fn a_drag_in_steps_follows_position_and_its_steps_are_its_snap_points() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| Drag::steps(Axis::Horizontal, value, [0., 0.5, 1.]));
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains(
			"Drag { kind: Steps, axis: Horizontal, value: ValueId(0), min: 0.0, max: 1.0, \
			 travel_unit: OwnSize, travel: 1.0, snap_points: [0.0, 0.5, 1.0]"
		)),
		"{ops:?}"
	);
}

#[test]
fn a_drag_s_thresholds_reach_the_host_in_dp() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| {
			vertical(value)
				.velocity_threshold(125.)
				.positional_threshold(px(56.))
		});
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter()
			.any(|op| op
				.contains("velocity_threshold: Some(125.0), positional_threshold: Some(56.0),")),
		"{ops:?}"
	);
}

#[test]
fn a_drag_s_coast_reaches_the_host_as_its_friction() {
	let mut app = TestApp::new();
	let screen = open(&mut app, None);

	update(&mut app, &screen, |screen| {
		screen.drag = Some(|value| vertical(value).bounds(-2.0..=2.).coast(0.5));
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op
			.contains("min: -2.0, max: 2.0, travel_unit: OwnSize, travel: 1.0, snap_points: []")
			&& op.contains("positional_threshold: None, coast: Some(0.5), ")),
		"{ops:?}"
	);
}

/// Panics as `threshold` gives a threshold to a drag along the vertical axis that `drag` makes.
fn give_threshold(drag: fn(&Entity<DrivenValue>) -> Drag, threshold: fn(Drag) -> Drag) {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let _ = threshold(drag(&value));
	});
}

#[test]
#[should_panic(
	expected = "only a drag that follows the finger's movement has a velocity threshold"
)]
fn a_position_drag_with_a_velocity_threshold_panics() {
	give_threshold(
		|value| Drag::position(Axis::Vertical, value),
		|drag| drag.velocity_threshold(125.),
	);
}

#[test]
#[should_panic(
	expected = "only a drag that follows the finger's movement has a positional threshold"
)]
fn a_drag_in_steps_with_a_positional_threshold_panics() {
	give_threshold(
		|value| Drag::steps(Axis::Vertical, value, [0., 1.]),
		|drag| drag.positional_threshold(px(56.)),
	);
}

#[test]
#[should_panic(expected = "a drag's velocity threshold is a finite number above 0")]
fn a_drag_with_a_velocity_threshold_of_0_panics() {
	give_threshold(vertical, |drag| drag.velocity_threshold(0.));
}

#[test]
#[should_panic(expected = "a drag's velocity threshold is a finite number above 0")]
fn a_drag_with_an_infinite_velocity_threshold_panics() {
	give_threshold(vertical, |drag| drag.velocity_threshold(f32::INFINITY));
}

#[test]
#[should_panic(expected = "a drag's positional threshold is a finite length above 0")]
fn a_drag_with_a_positional_threshold_of_0_panics() {
	give_threshold(vertical, |drag| drag.positional_threshold(px(0.)));
}

#[test]
#[should_panic(expected = "a drag's positional threshold is a finite length above 0")]
fn a_drag_with_a_negative_positional_threshold_panics() {
	give_threshold(vertical, |drag| drag.positional_threshold(px(-56.)));
}

#[test]
#[should_panic(expected = "a drag's positional threshold is a finite length above 0")]
fn a_drag_with_a_positional_threshold_that_is_not_a_number_panics() {
	give_threshold(vertical, |drag| drag.positional_threshold(px(f32::NAN)));
}

#[test]
fn a_drag_names_the_values_it_presses_once_the_host_has_them() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let pressed = cx
			.new(|cx| DrivenValue::pressed(Timing::spring(400., 1.), Timing::spring(400., 1.), cx));
		let drag = vertical(&value).presses(&pressed).presses(&pressed);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
	let ops = batches(&mut app).concat();
	let created = ops
		.iter()
		.position(|op| op.starts_with("CreateValue { value: ValueId(1)") && op.contains("Pressed"));
	let named = ops
		.iter()
		.position(|op| op.contains("scrolls_content_at: Never, presses: [ValueId(1)], "));
	assert!(
		matches!((created, named), (Some(created), Some(named)) if created < named),
		"the host is given the value that the drag presses before the drag names it, once: {ops:#?}"
	);
}

#[test]
#[should_panic(
	expected = "an element, a drag or a list presses only a value that `DrivenValue::pressed` made"
)]
fn a_drag_that_presses_a_value_that_presses_do_not_move_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = vertical(&value).presses(&value);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
}

#[test]
#[should_panic(expected = "a drag in steps has at least one step")]
fn an_element_whose_drag_in_steps_has_none_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = Drag::steps(Axis::Horizontal, &value, []);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
}

#[test]
#[should_panic(expected = "a drag's snap points are within its bounds")]
fn an_element_whose_drag_snaps_outside_its_bounds_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = Drag::new(Axis::Vertical, &value).snap_points([0., 2.]);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
}

#[test]
#[should_panic(expected = "a drag that coasts has no snap points")]
fn an_element_whose_drag_coasts_and_snaps_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = Drag::new(Axis::Vertical, &value)
			.coast(1.)
			.snap_points([0., 1.]);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
}

#[test]
#[should_panic(expected = "only a drag that follows the finger's movement coasts")]
fn a_position_drag_that_coasts_panics() {
	give_threshold(
		|value| Drag::position(Axis::Vertical, value),
		|drag| drag.coast(1.),
	);
}

#[test]
#[should_panic(expected = "a drag's coast has a friction that is a finite number above 0")]
fn a_drag_that_coasts_with_no_friction_panics() {
	give_threshold(vertical, |drag| drag.coast(0.));
}

#[test]
#[should_panic(expected = "a drag's travel is a finite length that is not 0")]
fn a_drag_with_no_travel_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let _ = Drag::new(Axis::Vertical, &value).travel(px(0.));
	});
}

#[test]
#[should_panic(expected = "a drag's snap points are finite numbers, each above the one before")]
fn a_drag_whose_snap_points_are_out_of_order_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let _ = Drag::new(Axis::Vertical, &value).snap_points([1., 0.]);
	});
}

#[test]
#[should_panic(expected = "a drag's snap points are finite numbers, each above the one before")]
fn a_drag_with_a_snap_point_twice_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let _ = Drag::new(Axis::Vertical, &value).snap_points([0., 0.]);
	});
}

#[test]
#[should_panic(expected = "a drag's bounds are finite numbers, the start no more than the end")]
fn a_drag_whose_bounds_end_before_they_start_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let _ = Drag::new(Axis::Vertical, &value).bounds(1.0..=0.);
	});
}

#[test]
#[should_panic(
	expected = "a drag has content scroll at a bound only on an element around the content"
)]
fn an_element_that_scrolls_and_has_content_scroll_at_a_bound_of_its_drag_panics() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = vertical(&value).scrolls_content_at(DragBound::Start);
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Scrolling(drag))
		})
		.expect("the app has no window yet");
	});
}

#[test]
fn a_horizontal_drag_lets_content_scroll_at_a_bound() {
	let mut app = TestApp::new();
	let opened = app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let drag = Drag::new(Axis::Horizontal, &value).scrolls_content_at(DragBound::Start);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
	});
	opened.expect("the app has no window yet");
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter()
			.any(|op| op.contains("axis: Horizontal") && op.contains("scrolls_content_at: Start")),
		"{ops:?}"
	);
}

#[test]
fn a_drag_and_the_one_across_it_are_given_to_the_host_after_the_values_of_both() {
	let mut app = TestApp::new();
	let opened = app.update(|cx| {
		let [x, y] = [0., 0.5].map(|number| cx.new(|cx| DrivenValue::free(number, cx)));
		let spring = Timing::spring(400., 1.);
		let pressed = cx.new(|cx| DrivenValue::pressed(spring, spring, cx));
		let drag = Drag::new(Axis::Horizontal, &x).across(vertical(&y).presses(&pressed));
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
	});
	opened.expect("the app has no window yet");
	let ops = batches(&mut app).concat();
	let set = ops
		.iter()
		.position(|op| {
			op.contains("Set(Drag(Some(Drag { kind: Movement, axis: Horizontal, value: ValueId(0)")
				&& op.contains(
					"Set(DragAcross(Some(Drag { kind: Movement, axis: Vertical, value: ValueId(1)",
				)
				&& op.contains("presses: [ValueId(2)]")
		})
		.unwrap_or_else(|| panic!("the box declares both drags: {ops:?}"));
	let created = ops[..set]
		.iter()
		.filter(|op| op.starts_with("CreateValue"))
		.count();
	assert_eq!(created, 3, "{ops:?}");
}

/// Shows a box with the drag that `drag` makes of two values.
fn show_both(drag: fn(&Entity<DrivenValue>, &Entity<DrivenValue>) -> Drag) {
	let mut app = TestApp::new();
	app.update(|cx| {
		let [x, y] = [0., 0.].map(|number| cx.new(|cx| DrivenValue::free(number, cx)));
		let drag = drag(&x, &y);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
}

#[test]
#[should_panic(expected = "a drag across another is along the other axis")]
fn a_drag_across_another_along_the_same_axis_panics() {
	show_both(|x, y| vertical(x).across(vertical(y)));
}

#[test]
#[should_panic(expected = "a drag and the one across it move different values")]
fn a_drag_across_another_of_the_same_value_panics() {
	show_both(|x, _| vertical(x).across(Drag::new(Axis::Horizontal, x)));
}

#[test]
#[should_panic(expected = "a drag with one across it has no content scroll at a bound")]
fn an_element_whose_drag_has_content_scroll_and_another_across_it_panics() {
	show_both(|x, y| {
		Drag::new(Axis::Horizontal, x).across(vertical(y).scrolls_content_at(DragBound::Start))
	});
}

#[test]
fn a_drag_that_starts_after_a_long_press_has_the_one_across_it_start_with_it() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let [x, y] = [0., 0.].map(|number| cx.new(|cx| DrivenValue::free(number, cx)));
		let drag = Drag::new(Axis::Horizontal, &x)
			.after_long_press()
			.across(vertical(&y));
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Dragging(drag)))
			.expect("the app has no window yet");
	});
	let ops = batches(&mut app).concat();
	assert!(
		ops.iter()
			.any(|op| op.matches("after_long_press: true").count() == 2),
		"{ops:?}"
	);
}

#[test]
#[should_panic(expected = "the drag across another starts with it")]
fn a_drag_across_another_that_starts_after_a_long_press_of_its_own_panics() {
	show_both(|x, y| Drag::new(Axis::Horizontal, x).across(vertical(y).after_long_press()));
}

#[test]
#[should_panic(expected = "a drag that starts after a long press has no content scroll at a bound")]
fn a_drag_that_starts_after_a_long_press_and_has_content_scroll_panics() {
	show_both(|x, _| {
		vertical(x)
			.after_long_press()
			.scrolls_content_at(DragBound::Start)
	});
}

/// Shows a box that declares a drag.
struct Dragging(Drag);

impl Render for Dragging {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().size(px(10.)).drag(self.0.clone())
	}
}

/// Shows a box that scrolls up and down and declares a drag.
struct Scrolling(Drag);

impl Render for Scrolling {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("scrolling")
			.size(px(10.))
			.overflow_y_scroll()
			.drag(self.0.clone())
	}
}
