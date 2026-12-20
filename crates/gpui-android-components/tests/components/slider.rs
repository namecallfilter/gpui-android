//! A slider draws its track apart from its thumb, with Compose's sizes and the theme's colors, on a
//! canvas whose drawing the host moves with the slider's value, and narrows its thumb at once while
//! it is pressed. Its value follows a finger on the host, which tells the app each value it moves
//! to, and goes to the app's value when the drag ends. It tells accessibility services it is a
//! slider, its label, its range and its value to two decimals or as the app labels it, and takes
//! what they set, on the nearest stop. The app hears once the user has finished a change. One that
//! is disabled takes no touches, and one the app does not listen to is only drawn.

use std::cell::{Cell, RefCell};
use std::iter;
use std::rc::Rc;

use gpui::android::{DragEnded, NodeId, RangeAction, Role, TestApp};
use gpui::prelude::*;
use gpui::{App, div, px};
use gpui_android_components::Slider;
use gpui_android_wire::{
	Batch, Command, DisplayList, Drawings, Mapping, NodeKind, Op, Prop, Rgba, Timing, TimingKind,
	ValueId, ValueRange, ValueSource,
};

use crate::support::{self, frames};

pub(crate) const PRIMARY: Rgba = Rgba(0x6750_a4ff);
pub(crate) const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);
/// `on_surface` at 38%.
const DISABLED_ACTIVE: Rgba = Rgba(0x1d1b_2061);
/// `on_surface` at 12%.
const DISABLED_INACTIVE: Rgba = Rgba(0x1d1b_201f);
/// `on_surface` at 38% over `surface`.
const DISABLED_THUMB: Rgba = Rgba(0xa9a3_aaff);

const AT_ONCE: Timing = Timing {
	kind: TimingKind::Tween,
	duration: 0.,
	x1: 0.,
	y1: 0.,
	x2: 1.,
	y2: 1.,
	stiffness: 0.,
	damping_ratio: 0.,
	delay: 0.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shape {
	x: f32,
	y: f32,
	width: f32,
	height: f32,
	corners: [f32; 4],
	color: Rgba,
}

impl Shape {
	pub(crate) fn lerp(self, to: Self, moved: f32) -> Self {
		let lerp = |a: f32, b: f32| a + (b - a) * moved;
		Self {
			x: lerp(self.x, to.x),
			y: lerp(self.y, to.y),
			width: lerp(self.width, to.width),
			height: lerp(self.height, to.height),
			corners: [0, 1, 2, 3].map(|corner| lerp(self.corners[corner], to.corners[corner])),
			color: self.color,
		}
	}
}

pub(crate) fn bar(from: f32, to: f32, start: f32, end: f32, color: Rgba) -> Shape {
	Shape {
		x: from,
		y: 14.,
		width: to - from,
		height: 16.,
		corners: [start, end, end, start],
		color,
	}
}

pub(crate) fn dot(x: f32, color: Rgba) -> Shape {
	Shape {
		x: x - 2.,
		y: 20.,
		width: 4.,
		height: 4.,
		corners: [2.; 4],
		color,
	}
}

pub(crate) fn thumb(x: f32, width: f32, color: Rgba) -> Shape {
	Shape {
		x: x - width / 2.,
		y: 0.,
		width,
		height: 44.,
		corners: [width / 2.; 4],
		color,
	}
}

fn active(x: f32, color: Rgba) -> Shape {
	bar(2., x - 8., 8., 2., color)
}

fn inactive(x: f32, width: f32, track: Rgba, end: Rgba) -> [Shape; 2] {
	[
		bar(x + 8., width - 2., 2., 8., track),
		dot(width - 10., end),
	]
}

pub(crate) fn shapes(list: &DisplayList<'_>) -> Vec<Shape> {
	let shapes = list.commands().map(|command| {
		let Command::Quad(quad) = command else {
			panic!("a slider is drawn of quads: {command:?}");
		};
		let borders = [
			quad.border_top_width,
			quad.border_right_width,
			quad.border_bottom_width,
			quad.border_left_width,
		];
		assert_eq!(borders, [0.; 4], "a slider's quads have no border");
		Shape {
			x: quad.x,
			y: quad.y,
			width: quad.width,
			height: quad.height,
			corners: [
				quad.top_left_radius,
				quad.top_right_radius,
				quad.bottom_right_radius,
				quad.bottom_left_radius,
			],
			color: quad.background,
		}
	});
	shapes.collect()
}

pub(crate) fn alike(a: &[Shape], b: &[Shape]) -> bool {
	a.len() == b.len() && iter::zip(a, b).all(|(a, b)| a.color == b.color)
}

pub(crate) fn at(drawings: &Drawings<'_>, number: f32) -> Vec<Shape> {
	let mut start = drawings.start();
	let mut shown = None;
	let mut last = Vec::new();
	for interval in drawings.intervals() {
		let easing = interval.easing;
		assert_eq!(
			[easing.x1, easing.x2],
			[easing.y1, easing.y2],
			"the drawing moves straight"
		);
		let (from, to) = (shapes(&interval.from), shapes(&interval.to));
		assert!(
			alike(&from, &to),
			"the ends of an interval are the same shapes: {from:?} and {to:?}"
		);
		if shown.is_none() && number < interval.end {
			let moved = ((number - start) / (interval.end - start)).max(0.);
			let shapes = iter::zip(&from, &to).map(|(a, b)| a.lerp(*b, moved));
			shown = Some(shapes.collect());
		}
		start = interval.end;
		last = to;
	}
	shown.unwrap_or(last)
}

fn laid_out(slider: impl Fn() -> Slider + 'static, width: f32) -> (Vec<NodeId>, Vec<Vec<u8>>) {
	let mut app = TestApp::new();
	support::open(&mut app, move || slider().into_any_element());
	let canvases = canvases(&added(&mut app));
	for &canvas in &canvases {
		app.canvas_size(canvas, width, 44.);
	}
	(canvases, app.take_batches())
}

fn drawn(slider: impl Fn() -> Slider + 'static, width: f32, number: f32) -> Vec<Vec<Shape>> {
	let (canvases, sent) = laid_out(slider, width);
	let mut drawn: Vec<(NodeId, Vec<Shape>)> = sent
		.iter()
		.flat_map(|bytes| support::bindings(bytes))
		.filter_map(|(node, binding)| match binding.mapping {
			Mapping::Drawings(drawings) => Some((node, at(&drawings, number))),
			_ => None,
		})
		.collect();
	drawn.sort_by_key(|(node, _)| *node);
	assert_eq!(drawn.len(), canvases.len(), "each canvas is drawn");
	drawn.into_iter().map(|(_, shapes)| shapes).collect()
}

pub(crate) fn assert_shapes(actual: &[Shape], expected: &[Shape]) {
	let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
	let same = actual.len() == expected.len()
		&& iter::zip(actual, expected).all(|(a, b)| {
			a.color == b.color
				&& near(a.x, b.x)
				&& near(a.y, b.y)
				&& near(a.width, b.width)
				&& near(a.height, b.height)
				&& iter::zip(a.corners, b.corners).all(|(a, b)| near(a, b))
		});
	assert!(same, "drawn {actual:#?}, not {expected:#?}");
}

pub(crate) fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::new();
	support::open(&mut app, move || build().into_any_element());
	added(&mut app)
}

pub(crate) fn added(app: &mut TestApp) -> Vec<u8> {
	app.take_batches().remove(0)
}

fn listened(value: f32) -> Slider {
	Slider::new("volume", "Volume", value).on_change(|_, _, _| {})
}

fn balanced(value: f32) -> Slider {
	Slider::new("balance", "Balance", value)
		.range(-1.0..=1.)
		.on_change(|_, _, _| {})
}

fn stepped(value: f32) -> Slider {
	Slider::new("level", "Level", value)
		.range(0.0..=100.)
		.steps(4)
		.on_change(|_, _, _| {})
}

struct Listening {
	app: TestApp,
	value: Rc<Cell<f32>>,
	told: Rc<RefCell<Vec<f32>>>,
	node: NodeId,
	moved: ValueId,
	pressed: ValueId,
}

impl Listening {
	fn open(value: f32, takes: bool, slider: fn(f32) -> Slider) -> Self {
		let mut app = TestApp::new();
		let value = Rc::new(Cell::new(value));
		let told = Rc::new(RefCell::new(Vec::new()));
		support::open(&mut app, {
			let (value, told) = (Rc::clone(&value), Rc::clone(&told));
			move || {
				let (value, told) = (Rc::clone(&value), Rc::clone(&told));
				slider(value.get())
					.on_change(move |changed, _, cx| {
						told.borrow_mut().push(*changed);
						if takes {
							value.set(*changed);
						}
						cx.refresh_windows();
					})
					.into_any_element()
			}
		});
		let bytes = added(&mut app);
		let (node, _) = support::with_role(&bytes, Role::Slider);
		let created = created(&bytes);
		let made = |made: fn(&ValueSource) -> bool| {
			created
				.iter()
				.find_map(|&(value, _, ref source)| made(source).then_some(value))
		};
		let moved =
			made(|source| *source == ValueSource::Free).expect("the slider makes a free value");
		let pressed = made(|source| matches!(source, ValueSource::Pressed { .. }))
			.expect("the slider makes a pressed value");
		Self {
			app,
			value,
			told,
			node,
			moved,
			pressed,
		}
	}

	fn set(&mut self) -> Vec<f32> {
		let moved = self.moved;
		let mut set = Vec::new();
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			set.extend(batch.ops().filter_map(|op| match op {
				Op::SetValue { value, number } if value == moved => Some(number),
				_ => None,
			}));
		}
		set
	}

	fn told(&self) -> Vec<f32> {
		self.told.borrow().clone()
	}

	fn ask(&mut self, actions: impl IntoIterator<Item = RangeAction>) {
		for action in actions {
			self.app.range_action(self.node, action);
			self.app.take_batches();
		}
	}
}

pub(crate) fn created(bytes: &[u8]) -> Vec<(ValueId, f32, ValueSource)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let created = batch.ops().filter_map(|op| match op {
		Op::CreateValue {
			value,
			number,
			source,
		} => Some((value, number, source)),
		_ => None,
	});
	created.collect()
}

pub(crate) fn canvases(bytes: &[u8]) -> Vec<NodeId> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch
		.ops()
		.filter_map(|op| match op {
			Op::Create {
				node,
				kind: NodeKind::Canvas,
			} => Some(node),
			_ => None,
		})
		.collect()
}

fn drag(bytes: &[u8]) -> String {
	let (_, props) = support::with_role(bytes, Role::Slider);
	let drag = props.iter().find(|prop| matches!(prop, Prop::Drag(_)));
	format!("{:?}", drag.expect("the slider declares a drag"))
}

#[test]
fn a_slider_is_as_wide_as_its_parent_in_a_box_48_dp_tall_and_takes_touches_2_dp_in_from_its_ends() {
	let bytes = shown(|| div().w(px(320.)).child(listened(0.5)));
	let framed = frames(&bytes, 0.);
	let framed_at = |node: NodeId| framed[usize::try_from(node.0).expect("a node id is small") - 1];
	let (node, _) = support::with_role(&bytes, Role::Slider);
	assert_eq!(framed[1], [0., 0., 320., 48.], "the box");
	assert_eq!(framed[2], [0., 0., 320., 48.], "the slider in it");
	assert_eq!(framed_at(node), [2., 0., 316., 48.], "what takes touches");
	let canvases: Vec<[f32; 4]> = canvases(&bytes).into_iter().map(framed_at).collect();
	assert_eq!(canvases, [[0., 2., 320., 44.]; 2], "each canvas");

	let sized = frames(
		&shown(|| div().w(px(320.)).child(listened(0.5).w(px(200.)))),
		0.,
	);
	assert_eq!(
		sized[1],
		[0., 0., 200., 48.],
		"the app's style sizes the box"
	);
}

#[test]
fn a_slider_draws_its_track_apart_from_its_thumb_with_a_dot_at_its_end() {
	// The track is 396 dp long, from 2 dp in from each end, and the thumb's middle is the value's
	// fraction of it from its start.
	let [after, end] = inactive(200., 400., SECONDARY_CONTAINER, PRIMARY);
	let middle = drawn(|| listened(0.5), 400., 0.5);
	assert_shapes(&middle[0], &[
		after,
		end,
		active(200., PRIMARY),
		thumb(200., 4., PRIMARY),
	]);
	let quarter = drawn(|| listened(0.25), 400., 0.25);
	let [after, end] = inactive(101., 400., SECONDARY_CONTAINER, PRIMARY);
	assert_shapes(&quarter[0], &[
		after,
		end,
		active(101., PRIMARY),
		thumb(101., 4., PRIMARY),
	]);
	// Compose draws a part of the track only once it is more than 8 dp long.
	let [after, end] = inactive(2., 400., SECONDARY_CONTAINER, PRIMARY);
	assert_shapes(&drawn(|| listened(0.), 400., 0.)[0], &[
		after,
		end,
		thumb(2., 4., PRIMARY),
	]);
	let [after, end] = inactive(13.88, 400., SECONDARY_CONTAINER, PRIMARY);
	assert_shapes(&drawn(|| listened(0.03), 400., 0.03)[0], &[
		after,
		end,
		thumb(13.88, 4., PRIMARY),
	]);
	assert_shapes(&drawn(|| listened(0.97), 400., 0.97)[0], &[
		active(386.12, PRIMARY),
		thumb(386.12, 4., PRIMARY),
	]);
	assert_shapes(&drawn(|| listened(1.), 400., 1.)[0], &[
		active(398., PRIMARY),
		thumb(398., 4., PRIMARY),
	]);
}

#[test]
fn a_slider_with_no_room_draws_its_thumb_alone() {
	assert_shapes(&drawn(|| listened(0.5), 0., 0.5)[0], &[thumb(
		2., 4., PRIMARY,
	)]);
}

#[test]
fn a_slider_draws_the_same_at_the_same_fraction_of_any_range() {
	let assert_same = |actual: Vec<Vec<Shape>>, expected: Vec<Vec<Shape>>| {
		assert_eq!(actual.len(), expected.len(), "the canvases");
		for (actual, expected) in iter::zip(actual, expected) {
			assert_shapes(&actual, &expected);
		}
	};
	for fraction in [0., 0.031_25, 0.25, 0.5, 0.968_75, 1.] {
		assert_same(
			drawn(|| balanced(0.), 400., 2. * fraction - 1.),
			drawn(|| listened(0.), 400., fraction),
		);
	}
	for number in [0., 1., 10., 20., 42., 45., 99., 100.] {
		assert_same(
			drawn(|| stepped(140.).range(100.0..=200.), 400., number + 100.),
			drawn(|| stepped(40.), 400., number),
		);
	}
}

#[test]
fn a_slider_takes_a_value_outside_its_range_as_the_end_it_is_past_and_one_between_stops_as_the_nearest_stop()
 {
	for (slider, value, described) in [
		(listened(-1.), 0., "0.0"),
		(listened(2.), 1., "1.0"),
		(stepped(100. / 3.), 40., "40.0"),
		(stepped(30.), 20., "20.0"),
	] {
		let slider = RefCell::new(Some(slider));
		let bytes = shown(move || slider.borrow_mut().take().expect("shown once"));
		let thumb = created(&bytes)
			.into_iter()
			.find_map(|(_, number, source)| (source == ValueSource::Free).then_some(number));
		assert_eq!(thumb, Some(value), "where the thumb is");
		let (_, props) = support::with_role(&bytes, Role::Slider);
		let told = props.iter().find_map(|prop| match prop {
			Prop::ValueRange(Some(range)) => Some(range.value),
			_ => None,
		});
		assert_eq!(
			told,
			Some(value),
			"the value accessibility services are told"
		);
		assert!(
			props.contains(&Prop::StateDescription(described)),
			"{described} is not in {props:?}"
		);
	}
}

#[test]
fn a_slider_with_stops_has_its_thumb_and_a_dot_on_each_in_the_color_of_the_other_part_of_the_track()
{
	// Between the ends, the thumb and the stops are 8 dp in from the ends of the track, and there
	// is no dot on the last stop, where the track's own dot is. The dots are drawn over the track
	// and the thumb, on canvases after the two of the track.
	let stops = [10., 86., 162., 238., 314.];
	let [after, end] = inactive(162., 400., SECONDARY_CONTAINER, PRIMARY);
	let middle = drawn(|| stepped(40.), 400., 40.);
	assert_shapes(&middle[0], &[
		after,
		end,
		active(162., PRIMARY),
		thumb(162., 4., PRIMARY),
	]);
	assert_shapes(&middle[2..].concat(), &[
		dot(stops[0], SECONDARY_CONTAINER),
		dot(stops[1], SECONDARY_CONTAINER),
		dot(stops[3], PRIMARY),
		dot(stops[4], PRIMARY),
	]);
	// Between the start and the first stop, the track before the thumb is drawn once it is more
	// than 8 dp long, as it is elsewhere.
	let [after, end] = inactive(48., 400., SECONDARY_CONTAINER, PRIMARY);
	assert_shapes(&drawn(|| stepped(40.), 400., 10.)[0], &[
		after,
		end,
		active(48., PRIMARY),
		thumb(48., 4., PRIMARY),
	]);
	// Moving from one stop to the next, the thumb hides a dot until it is 8 dp past it.
	assert_shapes(&drawn(|| stepped(40.), 400., 42.)[2..].concat(), &[
		dot(stops[0], SECONDARY_CONTAINER),
		dot(stops[1], SECONDARY_CONTAINER),
		dot(stops[3], PRIMARY),
		dot(stops[4], PRIMARY),
	]);
	assert_shapes(&drawn(|| stepped(40.), 400., 45.)[2..].concat(), &[
		dot(stops[0], SECONDARY_CONTAINER),
		dot(stops[1], SECONDARY_CONTAINER),
		dot(stops[2], SECONDARY_CONTAINER),
		dot(stops[3], PRIMARY),
		dot(stops[4], PRIMARY),
	]);
	// At the ends, the thumb is at the end of the track, and hides the stop within 8 dp of it.
	let [after, end] = inactive(2., 400., SECONDARY_CONTAINER, PRIMARY);
	let start = drawn(|| stepped(0.), 400., 0.);
	assert_shapes(&start[0], &[after, end, thumb(2., 4., PRIMARY)]);
	assert_shapes(&start[2..].concat(), &[
		dot(stops[1], PRIMARY),
		dot(stops[2], PRIMARY),
		dot(stops[3], PRIMARY),
		dot(stops[4], PRIMARY),
	]);
	let end = drawn(|| stepped(100.), 400., 100.);
	assert_shapes(&end[0], &[active(398., PRIMARY), thumb(398., 4., PRIMARY)]);
	assert_shapes(&end[2..].concat(), &[
		dot(stops[0], SECONDARY_CONTAINER),
		dot(stops[1], SECONDARY_CONTAINER),
		dot(stops[2], SECONDARY_CONTAINER),
		dot(stops[3], SECONDARY_CONTAINER),
		dot(stops[4], SECONDARY_CONTAINER),
	]);
}

#[test]
fn the_drawings_that_a_slider_sends_grow_with_its_stops_not_with_their_square() {
	let quads = |steps: u16| -> usize {
		let (_, sent) = laid_out(move || stepped(40.).steps(steps), 400.);
		let count = |drawings: Drawings<'_>| -> usize {
			let ends = drawings
				.intervals()
				.map(|interval| [interval.from, interval.to]);
			ends.flatten().map(|list| list.commands().count()).sum()
		};
		let drawings = sent
			.iter()
			.flat_map(|bytes| support::bindings(bytes))
			.filter_map(|(_, binding)| match binding.mapping {
				Mapping::Drawings(drawings) => Some(count(drawings)),
				_ => None,
			});
		drawings.sum()
	};
	let (few, many) = (quads(9), quads(99));
	assert!(many < 12 * few, "{few} quads for 9 stops and {many} for 99");
}

#[test]
fn a_pressed_slider_narrows_its_thumb_to_2_dp_at_once() {
	let bytes = shown(|| listened(0.5));
	let (_, props) = support::with_role(&bytes, Role::Slider);
	let pressed: Vec<ValueId> = props
		.iter()
		.find_map(|prop| match prop {
			Prop::PressValues(values) => Some(values.iter().collect()),
			_ => None,
		})
		.expect("the slider presses a value");
	assert!(
		created(&bytes).contains(&(pressed[0], 0., ValueSource::Pressed {
			press: AT_ONCE,
			release: AT_ONCE
		})),
		"the slider is pressed and let go at once"
	);
	assert!(
		drag(&bytes).contains(&format!("presses: [{:?}]", pressed[0])),
		"a finger's drag presses the slider: {}",
		drag(&bytes)
	);
	let mut hidden: Vec<(NodeId, String)> = support::bindings(&bytes)
		.into_iter()
		.filter(|(_, binding)| binding.value == pressed[0])
		.map(|(node, binding)| (node, format!("{:?}", binding.mapping)))
		.collect();
	hidden.sort();
	let hidden: Vec<String> = hidden.into_iter().map(|(_, mapping)| mapping).collect();
	assert_eq!(hidden, ["HiddenAt(1.0)", "HiddenAt(0.0)"]);

	let [after, end] = inactive(200., 400., SECONDARY_CONTAINER, PRIMARY);
	let drawings = drawn(|| listened(0.5), 400., 0.5);
	assert_shapes(&drawings[1], &[
		after,
		end,
		active(200., PRIMARY),
		thumb(200., 2., PRIMARY),
	]);
}

#[test]
fn a_disabled_slider_is_drawn_in_on_surface_takes_no_touches_or_actions_and_is_told_disabled() {
	let bytes = shown(|| listened(0.5).disabled(true));
	let (_, props) = support::with_role(&bytes, Role::Slider);
	assert!(props.contains(&Prop::Disabled(true)), "{props:?}");
	assert!(
		!props.iter().any(|prop| matches!(
			prop,
			Prop::Drag(_) | Prop::PressValues(_) | Prop::Adjustable(true)
		)),
		"{props:?}"
	);
	let [after, end] = inactive(200., 400., DISABLED_INACTIVE, DISABLED_ACTIVE);
	assert_shapes(&drawn(|| listened(0.5).disabled(true), 400., 0.5)[0], &[
		after,
		end,
		active(200., DISABLED_ACTIVE),
		thumb(200., 4., DISABLED_THUMB),
	]);
	let disabled = || stepped(40.).disabled(true);
	let drawn = drawn(disabled, 400., 40.);
	let dots: Vec<Rgba> = drawn[1..]
		.concat()
		.iter()
		.map(|shape| shape.color)
		.collect();
	assert_eq!(dots, [
		DISABLED_INACTIVE,
		DISABLED_INACTIVE,
		DISABLED_ACTIVE,
		DISABLED_ACTIVE
	]);
}

#[test]
fn a_slider_is_told_a_slider_with_its_label_its_range_and_its_value_to_two_decimals() {
	for (slider, label, min, max, value, described) in [
		(listened(0.5), "Volume", 0., 1., 0.5, "0.5"),
		(listened(1.), "Volume", 0., 1., 1., "1.0"),
		(listened(1. / 3.), "Volume", 0., 1., 1. / 3., "0.33"),
		(stepped(40.), "Level", 0., 100., 40., "40.0"),
		(balanced(0.125), "Balance", -1., 1., 0.125, "0.13"),
		(balanced(-0.125), "Balance", -1., 1., -0.125, "-0.12"),
		(balanced(-0.003), "Balance", -1., 1., -0.003, "0.0"),
		(balanced(-0.), "Balance", -1., 1., -0., "0.0"),
	] {
		let slider = RefCell::new(Some(slider));
		let bytes = shown(move || slider.borrow_mut().take().expect("shown once"));
		let (_, props) = support::with_role(&bytes, Role::Slider);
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
fn a_slider_s_value_label_is_what_accessibility_services_read_as_its_value() {
	let bytes = shown(|| listened(0.4).value_label(|value| format!("{}%", value * 100.).into()));
	let (_, props) = support::with_role(&bytes, Role::Slider);
	assert!(props.contains(&Prop::StateDescription("40%")), "{props:?}");
}

#[test]
fn the_app_hears_that_the_user_has_finished_changing_the_value_after_its_last_change() {
	let heard = Rc::new(RefCell::new(Vec::new()));
	let mut app = TestApp::new();
	support::open(&mut app, {
		let heard = Rc::clone(&heard);
		move || {
			let (changed, finished) = (Rc::clone(&heard), Rc::clone(&heard));
			Slider::new("volume", "Volume", 0.3)
				.on_change(move |value, _, _| changed.borrow_mut().push(value.to_string()))
				.on_change_finished(move |_, _| finished.borrow_mut().push("finished".to_owned()))
				.into_any_element()
		}
	});
	let bytes = added(&mut app);
	let (node, _) = support::with_role(&bytes, Role::Slider);
	let moved = created(&bytes)
		.iter()
		.find_map(|&(value, _, ref source)| (*source == ValueSource::Free).then_some(value))
		.expect("the slider makes a free value");
	app.value_changed(moved, 0.6);
	app.value_changed(moved, 0.7);
	assert_eq!(*heard.borrow(), ["0.6", "0.7"]);
	app.drag_ended(moved, DragEnded::Settled {
		snap: None,
		number: 0.7,
	});
	assert_eq!(*heard.borrow(), ["0.6", "0.7", "finished"]);
	app.range_action(node, RangeAction::Set(0.2));
	assert_eq!(*heard.borrow(), [
		"0.6", "0.7", "finished", "0.2", "finished"
	]);
}

#[test]
fn a_finger_puts_a_slider_s_value_where_it_is_or_on_the_nearest_stop() {
	let continuous = drag(&shown(|| listened(0.5)));
	assert!(
		continuous.contains("kind: Position, axis: Horizontal")
			&& continuous
				.contains("min: 0.0, max: 1.0, travel_unit: OwnSize, travel: 1.0, snap_points: []"),
		"{continuous}"
	);
	let stops = drag(&shown(|| stepped(40.)));
	assert!(
		stops.contains("kind: Steps, axis: Horizontal")
			&& stops.contains("min: 0.0, max: 100.0, travel_unit: OwnSize, travel: 1.0, snap_points: [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]"),
		"{stops}"
	);
}

#[test]
fn the_app_is_told_each_value_that_a_finger_moves_a_slider_to_and_the_thumb_goes_to_the_app_s_value_when_the_drag_ends()
 {
	let mut taken = Listening::open(0.3, true, listened);
	taken.app.value_changed(taken.moved, 0.6);
	taken.app.value_changed(taken.moved, 0.7);
	taken.app.drag_ended(taken.moved, DragEnded::Settled {
		snap: None,
		number: 0.7,
	});
	assert_eq!(taken.told(), [0.6, 0.7]);
	assert_eq!(taken.value.get(), 0.7);
	assert_eq!(
		taken.set(),
		[] as [f32; 0],
		"the thumb is where the app's value is"
	);

	let mut kept = Listening::open(0.3, false, listened);
	kept.app.value_changed(kept.moved, 0.6);
	kept.app.value_changed(kept.moved, 0.7);
	assert_eq!(kept.told(), [0.6, 0.7]);
	assert_eq!(
		kept.set(),
		[] as [f32; 0],
		"the thumb follows the finger whatever the app's value is"
	);
	kept.app.drag_ended(kept.moved, DragEnded::Settled {
		snap: None,
		number: 0.7,
	});
	assert_eq!(kept.set(), [0.3], "the thumb goes to the app's value");
	assert_eq!(kept.told(), [0.6, 0.7], "and the app is not told of it");
}

#[test]
fn a_change_of_the_app_s_value_moves_the_thumb() {
	let mut app = Listening::open(0.3, true, listened);
	app.value.set(0.8);
	app.app.update(App::refresh_windows);
	assert_eq!(app.set(), [0.8]);
	assert_eq!(
		app.told(),
		[] as [f32; 0],
		"the app is not told of its own change"
	);
}

#[test]
fn a_change_of_the_app_s_value_while_a_finger_is_on_the_slider_moves_the_thumb_once_it_lifts() {
	let mut app = Listening::open(0.3, true, listened);
	app.app.value_changed(app.pressed, 1.);
	app.value.set(0.8);
	app.app.update(App::refresh_windows);
	assert_eq!(
		app.set(),
		[] as [f32; 0],
		"the host would have the app's value take the thumb from the finger"
	);
	app.app.value_changed(app.pressed, 0.);
	assert_eq!(app.set(), [0.8]);
}

#[test]
fn an_accessibility_service_sets_the_value_on_the_nearest_stop_and_moves_it_a_stop_or_a_twentieth()
{
	let mut level = Listening::open(40., true, stepped);
	level.ask([
		RangeAction::Set(26.),
		RangeAction::Set(30.),
		RangeAction::Increment,
		RangeAction::Set(500.),
		RangeAction::Increment,
		RangeAction::Decrement,
		RangeAction::Set(80.),
	]);
	// A value as near to two stops is put on the higher, and one at the slider's value or past
	// where it can go tells the app nothing.
	assert_eq!(level.told(), [20., 40., 60., 100., 80.]);

	let mut volume = Listening::open(0.5, true, listened);
	volume.ask([
		RangeAction::Increment,
		RangeAction::Decrement,
		RangeAction::Decrement,
		RangeAction::Set(0.123),
	]);
	assert_eq!(volume.told(), [0.55, 0.5, 0.45, 0.123]);

	// A twentieth or a stop is of the range's length, wherever the range starts.
	let moves = [
		RangeAction::Increment,
		RangeAction::Increment,
		RangeAction::Decrement,
	];
	let mut balance = Listening::open(0., true, balanced);
	balance.ask(moves);
	assert_eq!(balance.told(), [0.1, 0.2, 0.1]);
	let mut half = Listening::open(-100., true, |value| {
		Slider::new("half", "Half", value)
			.range(-100.0..=0.)
			.steps(1)
	});
	half.ask(moves);
	assert_eq!(half.told(), [-50., 0., -50.]);
}

#[test]
fn a_slider_the_app_does_not_listen_to_is_only_drawn() {
	let bytes = shown(|| Slider::new("volume", "Volume", 0.5));
	let props = support::props(&bytes);
	assert!(
		!props.values().flatten().any(|prop| matches!(
			prop,
			Prop::AccessibilityRole(_) | Prop::AccessibilityLabel(_) | Prop::Drag(_)
		)),
		"{props:?}"
	);
	let [after, end] = inactive(200., 400., SECONDARY_CONTAINER, PRIMARY);
	assert_shapes(
		&drawn(|| Slider::new("volume", "Volume", 0.5), 400., 0.5)[0],
		&[after, end, active(200., PRIMARY), thumb(200., 4., PRIMARY)],
	);
}
