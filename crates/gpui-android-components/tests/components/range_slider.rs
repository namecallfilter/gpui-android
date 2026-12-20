//! A range slider draws a slider's track with a thumb at each end of its value and the part between
//! them in the primary color, on canvases whose drawings the host moves with the thumbs' values. A
//! finger moves the thumb on its side of the middle between the two, no further than the other, and
//! accessibility services are told that each thumb is a slider whose range ends at the other,
//! labelled as the app labels it. The app hears once the user has finished moving a thumb.

use std::cell::{Cell, RefCell};
use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::android::{DragEnded, NodeId, RangeAction, Role, TestApp};
use gpui::prelude::*;
use gpui::{div, px};
use gpui_android_components::RangeSlider;
use gpui_android_wire::{DrawingGrid, Mapping, Prop, ValueId, ValueRange, ValueSource};

use crate::slider::{
	PRIMARY, SECONDARY_CONTAINER, Shape, added, alike, assert_shapes, at, bar, canvases, created,
	dot, shapes, shown, thumb,
};
use crate::support;

fn at_grid(grid: &DrawingGrid<'_>, along: f32, across: f32) -> Vec<Shape> {
	for easing in grid
		.along_stops()
		.easings()
		.chain(grid.across_stops().easings())
	{
		assert_eq!(
			[easing.x1, easing.x2],
			[easing.y1, easing.y2],
			"the drawing moves straight"
		);
	}
	let cell = |stops: Vec<f32>, number: f32| {
		let last = stops.len() - 2;
		let cell = stops[1..]
			.iter()
			.position(|end| number < *end)
			.unwrap_or(last);
		let moved = ((number - stops[cell]) / (stops[cell + 1] - stops[cell])).clamp(0., 1.);
		(cell, moved)
	};
	let across_stops: Vec<f32> = grid.across_stops().numbers().collect();
	let across_cells = across_stops.len() - 1;
	let (along_cell, along_moved) = cell(grid.along_stops().numbers().collect(), along);
	let (across_cell, across_moved) = cell(across_stops, across);
	let corners = grid
		.cells()
		.nth(along_cell * across_cells + across_cell)
		.expect("the grid has a cell between each two neighboring stops");
	let [first, along_end, across_end, both_ends] = corners.map(|list| shapes(&list));
	let alike_all = [&along_end, &across_end, &both_ends]
		.iter()
		.all(|corner| alike(&first, corner));
	assert!(
		alike_all,
		"the corners of a cell are the same shapes: {first:?}, {along_end:?}, {across_end:?} and \
		 {both_ends:?}"
	);
	let moved = |from: &[Shape], to: &[Shape]| -> Vec<Shape> {
		from.iter()
			.zip(to)
			.map(|(a, b)| a.lerp(*b, along_moved))
			.collect()
	};
	let (before, after) = (moved(&first, &along_end), moved(&across_end, &both_ends));
	before
		.iter()
		.zip(&after)
		.map(|(a, b)| a.lerp(*b, across_moved))
		.collect()
}

fn thumbs(bytes: &[u8]) -> [ValueId; 2] {
	let free: Vec<ValueId> = created(bytes)
		.into_iter()
		.filter_map(|(value, _, source)| (source == ValueSource::Free).then_some(value))
		.collect();
	free.try_into()
		.expect("a range slider makes a free value for each thumb")
}

fn drawn(
	slider: impl Fn() -> RangeSlider + 'static, range: RangeInclusive<f32>, start: f32, end: f32,
) -> Vec<Vec<Shape>> {
	let mut app = TestApp::new();
	support::open(&mut app, move || slider().into_any_element());
	let bytes = added(&mut app);
	let [start_value, end_value] = thumbs(&bytes);
	let end_number = range.end() - end;
	let canvases = canvases(&bytes);
	for &canvas in &canvases {
		app.canvas_size(canvas, 400., 44.);
	}
	let sent = app.take_batches();
	let mut drawn: Vec<(NodeId, Vec<Shape>)> = sent
		.iter()
		.flat_map(|bytes| support::bindings(bytes))
		.filter_map(|(node, binding)| match binding.mapping {
			Mapping::Drawings(drawings) if binding.value == start_value => {
				Some((node, at(&drawings, start)))
			}
			Mapping::Drawings(drawings) if binding.value == end_value => {
				Some((node, at(&drawings, end_number)))
			}
			Mapping::DrawingGrid(grid) => {
				assert_eq!(
					[binding.value, grid.across],
					[start_value, end_value],
					"a grid follows the start thumb along and the end thumb across"
				);
				Some((node, at_grid(&grid, start, end_number)))
			}
			_ => None,
		})
		.collect();
	drawn.sort_by_key(|(node, _)| *node);
	assert_eq!(drawn.len(), canvases.len(), "each canvas is drawn");
	drawn.into_iter().map(|(_, shapes)| shapes).collect()
}

fn told(bytes: &[u8]) -> [Vec<Prop<'_>>; 2] {
	let props = support::props(bytes);
	let labelled = |label: &str| {
		let mut nodes = props
			.values()
			.filter(|props| props.contains(&Prop::AccessibilityLabel(label)));
		let node = nodes
			.next()
			.unwrap_or_else(|| panic!("nothing is labelled {label}"));
		assert!(nodes.next().is_none(), "one node is labelled {label}");
		assert!(
			node.contains(&Prop::AccessibilityRole(Some(Role::Slider))),
			"{label} is a slider: {node:?}"
		);
		node.clone()
	};
	[labelled("Range start"), labelled("Range end")]
}

fn drags(bytes: &[u8]) -> Vec<(NodeId, String)> {
	let mut drags: Vec<(NodeId, String)> = support::props(bytes)
		.into_iter()
		.filter_map(|(node, props)| {
			let drag = props.iter().find(|prop| matches!(prop, Prop::Drag(_)))?;
			Some((node, format!("{drag:?}")))
		})
		.collect();
	drags.sort();
	drags
}

fn price(value: RangeInclusive<f32>) -> RangeSlider {
	RangeSlider::new("price", value)
		.range(0.0..=100.)
		.on_change(|_, _, _| {})
}

fn rating(value: RangeInclusive<f32>) -> RangeSlider {
	RangeSlider::new("rating", value)
		.range(0.0..=10.)
		.steps(4)
		.on_change(|_, _, _| {})
}

struct Listening {
	app: TestApp,
	told: Rc<RefCell<Vec<RangeInclusive<f32>>>>,
	nodes: [NodeId; 2],
	values: [ValueId; 2],
}

impl Listening {
	fn open(value: RangeInclusive<f32>, slider: fn(RangeInclusive<f32>) -> RangeSlider) -> Self {
		let mut app = TestApp::new();
		let value = Rc::new(RefCell::new(value));
		let told = Rc::new(RefCell::new(Vec::new()));
		support::open(&mut app, {
			let told = Rc::clone(&told);
			move || {
				let (value, told) = (Rc::clone(&value), Rc::clone(&told));
				let shown = value.borrow().clone();
				slider(shown)
					.on_change(move |changed, _, cx| {
						told.borrow_mut().push(changed.clone());
						*value.borrow_mut() = changed.clone();
						cx.refresh_windows();
					})
					.into_any_element()
			}
		});
		let bytes = added(&mut app);
		let nodes = ["Range start", "Range end"].map(|label| {
			let props = support::props(&bytes);
			let node = props
				.iter()
				.find(|(_, props)| props.contains(&Prop::AccessibilityLabel(label)));
			*node.expect("each thumb is labelled").0
		});
		let values = thumbs(&bytes);
		Self {
			app,
			told,
			nodes,
			values,
		}
	}

	fn ask(&mut self, start: bool, actions: impl IntoIterator<Item = RangeAction>) {
		let node = self.nodes[usize::from(!start)];
		for action in actions {
			self.app.range_action(node, action);
			self.app.take_batches();
		}
	}

	fn told(&self) -> Vec<RangeInclusive<f32>> {
		self.told.borrow().clone()
	}
}

#[test]
fn a_range_slider_draws_its_track_between_its_thumbs_in_the_primary_color() {
	// The track is 396 dp long, from 2 dp in from each end, and each thumb's middle is its value's
	// fraction of it from its start. The thumbs are drawn wide and narrow, each on its own canvas,
	// after the track's.
	let drawn = drawn(|| price(20.0..=80.), 0.0..=100., 20., 80.);
	assert_shapes(&drawn[0], &[
		bar(2., 73.2, 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(89.2, 310.8, 2., 2., PRIMARY),
		bar(326.8, 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	assert_shapes(&drawn[1..].concat(), &[
		thumb(81.2, 4., PRIMARY),
		thumb(81.2, 2., PRIMARY),
		thumb(318.8, 4., PRIMARY),
		thumb(318.8, 2., PRIMARY),
	]);
}

#[test]
fn a_range_slider_leaves_out_the_track_between_its_thumbs_once_it_is_2_dp_long_or_less() {
	// A finger moves one thumb while the other is at the app's value. The track between them is
	// left out once the thumbs are 18 dp apart or less, with 6 dp either side of each: at 76 and
	// 80 they are 15.84 dp apart.
	let track =
		|start: f32, end: f32| drawn(|| price(20.0..=80.), 0.0..=100., start, end).remove(0);
	assert_shapes(&track(70., 80.), &[
		bar(2., 271.2, 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(287.2, 310.8, 2., 2., PRIMARY),
		bar(326.8, 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	assert_shapes(&track(76., 80.), &[
		bar(2., 294.96, 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(326.8, 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	assert_shapes(&track(20., 24.), &[
		bar(2., 73.2, 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(105.04, 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	let together = drawn(|| price(50.0..=50.), 0.0..=100., 50., 50.);
	assert_shapes(&together[0], &[
		bar(2., 192., 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(208., 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
}

#[test]
fn a_range_slider_with_stops_has_a_dot_on_each_between_its_ends_in_the_color_of_the_other_part_of_the_track()
 {
	// The stops are 8 dp in from the ends of the track, as a slider's are, and the thumbs on them.
	// A thumb hides the dot within 8 dp of it.
	let drawn = drawn(|| rating(2.0..=6.), 0.0..=10., 2., 6.);
	assert_shapes(&drawn[0], &[
		bar(2., 78., 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(94., 230., 2., 2., PRIMARY),
		bar(246., 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	assert_shapes(&drawn[1..5].concat(), &[
		dot(162., SECONDARY_CONTAINER),
		dot(314., PRIMARY),
	]);
	assert_shapes(&drawn[5..].concat(), &[
		thumb(86., 4., PRIMARY),
		thumb(86., 2., PRIMARY),
		thumb(238., 4., PRIMARY),
		thumb(238., 2., PRIMARY),
	]);
}

#[test]
fn each_thumb_is_told_a_slider_labelled_range_start_or_range_end_whose_range_ends_at_the_other() {
	let bytes = shown(|| price(20.0..=80.));
	let [start, end] = told(&bytes);
	for (props, label, min, max, value, described) in [
		(&start, "Range start", 0., 80., 20., "20.0"),
		(&end, "Range end", 20., 100., 80., "80.0"),
	] {
		for prop in [
			Prop::AccessibilityLabel(label),
			Prop::ValueRange(Some(ValueRange { min, max, value })),
			Prop::StateDescription(described),
			Prop::Adjustable(true),
		] {
			assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
		}
	}
}

#[test]
fn the_app_s_labels_name_the_thumbs_and_its_value_label_reads_their_values() {
	let bytes = shown(|| {
		price(20.0..=80.)
			.labels("Lowest price", "Highest price")
			.value_label(|value| format!("${value}").into())
	});
	let props = support::props(&bytes);
	for (label, described) in [("Lowest price", "$20"), ("Highest price", "$80")] {
		let thumb = props
			.values()
			.find(|props| props.contains(&Prop::AccessibilityLabel(label)))
			.unwrap_or_else(|| panic!("nothing is labelled {label}"));
		assert!(
			thumb.contains(&Prop::StateDescription(described)),
			"{thumb:?}"
		);
	}
}

#[test]
fn the_app_hears_once_the_user_has_finished_moving_a_thumb() {
	let finished = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	support::open(&mut app, {
		let finished = Rc::clone(&finished);
		move || {
			let finished = Rc::clone(&finished);
			price(20.0..=80.)
				.on_change_finished(move |_, _| finished.set(finished.get() + 1))
				.into_any_element()
		}
	});
	let bytes = added(&mut app);
	let [start, _] = thumbs(&bytes);
	app.value_changed(start, 30.);
	assert_eq!(finished.get(), 0, "a thumb that a finger moves is not done");
	app.drag_ended(start, DragEnded::Settled {
		snap: None,
		number: 30.,
	});
	assert_eq!(finished.get(), 1);
	let props = support::props(&bytes);
	let (&end, _) = props
		.iter()
		.find(|(_, props)| props.contains(&Prop::AccessibilityLabel("Range end")))
		.expect("the end thumb is labelled");
	app.range_action(end, RangeAction::Decrement);
	assert_eq!(finished.get(), 2);
}

#[test]
fn a_range_slider_takes_values_past_its_range_as_its_ends_a_start_above_its_end_as_its_end_and_values_between_stops_as_the_nearest()
 {
	for (slider, start, end) in [
		(price(-5.0..=150.), 0., 100.),
		(price(90.0..=30.), 30., 30.),
		(rating(3.0..=7.), 2., 6.),
	] {
		let slider = RefCell::new(Some(slider));
		let bytes = shown(move || slider.borrow_mut().take().expect("shown once"));
		let told = told(&bytes).map(|props| {
			props.iter().find_map(|prop| match prop {
				Prop::ValueRange(Some(range)) => Some(range.value),
				_ => None,
			})
		});
		assert_eq!(told, [Some(start), Some(end)]);
	}
}

#[test]
fn a_finger_moves_the_thumb_on_its_side_of_the_middle_between_them_no_further_than_the_other() {
	let bytes = shown(|| div().w(px(400.)).child(price(25.0..=100.)));
	let [start, end] = thumbs(&bytes);
	let declared = drags(&bytes);
	let [(start_touch, start_drag), (end_touch, end_drag)] = &declared[..] else {
		panic!("a range slider declares a drag for each thumb: {declared:?}");
	};
	// The start thumb's touch takes the 396 dp of the track up to the middle between the thumbs,
	// and the end thumb's the rest. The end thumb's value runs from the end of the range, the
	// right end of the track, up to where the start thumb is.
	let frames = support::node_frames(&[&bytes], 0., []);
	assert_eq!(frames[start_touch], [0., 0., 248., 48.]);
	assert_eq!(frames[end_touch], [248., 0., 148., 48.]);
	for (drag, value, expected) in [
		(
			start_drag,
			start,
			"min: 0.0, max: 100.0, travel_unit: OwnSize, travel: 1.6, snap_points: []",
		),
		(
			end_drag,
			end,
			"min: 0.0, max: 75.0, travel_unit: OwnSize, travel: -2.0, snap_points: []",
		),
	] {
		let expected = format!("kind: Position, axis: Horizontal, value: {value:?}, {expected}");
		assert!(drag.contains(&expected), "{drag} does not have {expected}");
	}

	let stepped = drags(&shown(|| rating(4.0..=6.)));
	let [(_, start_drag), (_, end_drag)] = &stepped[..] else {
		panic!("a range slider declares a drag for each thumb: {stepped:?}");
	};
	for (drag, travel) in [(start_drag, "1.2"), (end_drag, "-1.2")] {
		let expected = format!(
			"min: 0.0, max: 6.0, travel_unit: OwnSize, travel: {travel}, snap_points: [0.0, 2.0, \
			 4.0, 6.0]"
		);
		assert!(
			drag.contains("kind: Steps, axis: Horizontal") && drag.contains(&expected),
			"{drag} does not have {expected}"
		);
	}
}

#[test]
fn a_range_slider_with_stops_takes_touches_on_a_range_of_decimals() {
	let bytes = shown(|| {
		RangeSlider::new("zoom", 0.2..=0.8)
			.range(0.2..=0.8)
			.steps(2)
			.on_change(|_, _, _| {})
	});
	assert_eq!(
		drags(&bytes).len(),
		2,
		"a range slider declares a drag for each thumb"
	);
}

#[test]
fn the_app_is_told_the_range_with_the_thumb_that_a_finger_moves_where_it_is() {
	let mut slider = Listening::open(20.0..=80., price);
	let [start, end] = slider.values;
	slider.app.value_changed(start, 30.);
	slider.app.value_changed(end, 10.);
	assert_eq!(slider.told(), [30.0..=80., 30.0..=90.]);
}

#[test]
fn an_accessibility_service_moves_a_thumb_a_stop_or_a_twentieth_of_its_range_no_further_than_the_other()
 {
	// Each thumb's range ends at the other, and one asked to go past it goes to it. One asked to
	// go where it is tells the app nothing.
	let mut continuous = Listening::open(20.0..=40., |value| price(value).range(0.0..=80.));
	continuous.ask(true, [RangeAction::Increment, RangeAction::Set(1000.)]);
	continuous.ask(false, [RangeAction::Decrement, RangeAction::Increment]);
	assert_eq!(continuous.told(), [22.0..=40., 40.0..=40., 40.0..=42.]);

	let mut stepped = Listening::open(4.0..=6., rating);
	stepped.ask(true, [RangeAction::Increment, RangeAction::Increment]);
	stepped.ask(false, [RangeAction::Decrement, RangeAction::Increment]);
	stepped.ask(true, [RangeAction::Set(2.6)]);
	stepped.ask(false, [RangeAction::Set(1.)]);
	assert_eq!(stepped.told(), [6.0..=6., 6.0..=8., 2.0..=8., 2.0..=2.]);
}

#[test]
fn a_disabled_range_slider_takes_no_touches_or_actions_and_is_told_disabled() {
	let bytes = shown(|| price(20.0..=80.).disabled(true));
	for props in told(&bytes) {
		assert!(props.contains(&Prop::Disabled(true)), "{props:?}");
	}
	let props = support::props(&bytes);
	assert!(
		!props.values().flatten().any(|prop| matches!(
			prop,
			Prop::Drag(_) | Prop::PressValues(_) | Prop::Adjustable(true)
		)),
		"{props:?}"
	);
}

#[test]
fn a_range_slider_the_app_does_not_listen_to_is_only_drawn() {
	let bytes = shown(|| RangeSlider::new("price", 0.2..=0.8));
	let props = support::props(&bytes);
	assert!(
		!props.values().flatten().any(|prop| matches!(
			prop,
			Prop::AccessibilityRole(_) | Prop::AccessibilityLabel(_) | Prop::Drag(_)
		)),
		"{props:?}"
	);
	let drawn = drawn(|| RangeSlider::new("price", 0.2..=0.8), 0.0..=1., 0.2, 0.8);
	assert_shapes(&drawn[0], &[
		bar(2., 73.2, 8., 2., SECONDARY_CONTAINER),
		dot(10., PRIMARY),
		bar(89.2, 310.8, 2., 2., PRIMARY),
		bar(326.8, 398., 2., 8., SECONDARY_CONTAINER),
		dot(390., PRIMARY),
	]);
	assert_shapes(&drawn[1..].concat(), &[
		thumb(81.2, 4., PRIMARY),
		thumb(318.8, 4., PRIMARY),
	]);
}
