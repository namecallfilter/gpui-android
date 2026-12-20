//! A loading indicator fills, in the theme's colors, Material's shapes and the morphs between them,
//! as large as Compose draws them and in the middle of the indicator, and tells accessibility
//! services its label and progress. A determinate one morphs from a circle into a soft burst and
//! turns back as its progress grows, which a driven one has the host do as its value moves, with
//! no render of the app. An indeterminate one morphs through seven shapes and turns,
//! on values that loop on the host, which it keeps through renders.

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::rc::Rc;

use gpui::android::{DrivenValue, NodeId, Repeat, TestApp};
use gpui::prelude::*;
use gpui::{App, Bounds, Entity, PathBuilder, black, canvas, div, point, px, size};
use gpui_android_components::{LoadingIndicator, MaterialShape, Morph, RoundedPolygon};
use gpui_android_wire::{
	Batch, Command, DisplayList, Easing, Mapping, NodeKind, Op, Paint, Prop, Rgba, Segment,
	ValueId, ValueRange, ValueSource,
};

use crate::support;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const PRIMARY_CONTAINER: Rgba = Rgba(0xeadd_ffff);
const ON_PRIMARY_CONTAINER: Rgba = Rgba(0x2100_5dff);

const SHAPES: [MaterialShape; 7] = [
	MaterialShape::SoftBurst,
	MaterialShape::Cookie9Sided,
	MaterialShape::Pentagon,
	MaterialShape::Pill,
	MaterialShape::Sunny,
	MaterialShape::Cookie4Sided,
	MaterialShape::Oval,
];

/// When the spring of each of an indeterminate indicator's steps, of a stiffness of 200 and a
/// damping ratio of 0.6, overshoots the most, in seconds, how far it has gone then, and when
/// Compose ends it, once the bound of its swings is within 0.1 of its end.
const PEAK: f32 = 0.277_68;
const OVERSHOOT: f32 = 1.094_78;
const SPRING_END: f32 = 0.297_66;

fn spring(seconds: f32) -> f32 {
	let (decay, swing) = (0.6 * 200_f32.sqrt(), 0.8 * 200_f32.sqrt());
	let angle = swing * seconds;
	1. - (-decay * seconds).exp() * (angle.cos() + decay / swing * angle.sin())
}

fn compose_scale<'a>(polygons: impl IntoIterator<Item = &'a RoundedPolygon>) -> f32 {
	let mut scale = 1_f32;
	for polygon in polygons {
		let (bounds, turning) = (polygon.control_bounds().size, polygon.max_bounds().size);
		scale = scale.min((bounds.width / turning.width).max(bounds.height / turning.height));
	}
	scale * 38. / 48.
}

fn turned_circle() -> RoundedPolygon {
	let (sin, cos) = (PI / 10.).sin_cos();
	MaterialShape::Circle.polygon().transformed(|vertex| {
		point(
			vertex.x * cos - vertex.y * sin,
			vertex.x * sin + vertex.y * cos,
		)
	})
}

fn determinate_morph() -> (Morph, f32) {
	let circle = turned_circle();
	let soft_burst = MaterialShape::SoftBurst.polygon();
	let scale = compose_scale([&circle, &soft_burst]);
	(Morph::new(circle.normalized(), soft_burst), scale)
}

fn fills(list: &DisplayList<'_>) -> Vec<(Rgba, Vec<Segment>)> {
	let fills = list.commands().map(|command| {
		let Command::Fill {
			paint: Paint::Solid(color),
			segments,
			..
		} = command
		else {
			panic!("the indicator is drawn of solid fills: {command:?}");
		};
		(color, segments.iter().collect())
	});
	fills.collect()
}

fn filled(bytes: &[u8]) -> (Rgba, Vec<Segment>) {
	let nodes = support::props(bytes);
	let mut lists = nodes.values().flatten().filter_map(|prop| match prop {
		Prop::DisplayList(list) => Some(list),
		_ => None,
	});
	let list = lists.next().expect("a node is a canvas");
	assert!(lists.next().is_none(), "one node is a canvas");
	filled_list(list)
}

fn reference(morph: &Morph, progress: f32, scale: f32) -> Vec<Segment> {
	let morph = morph.clone();
	let (_, drawn) = support::sent(
		move || {
			let morph = morph.clone();
			canvas(
				|_, _, _| (),
				move |bounds, (), window, _| {
					let side = 48. * scale;
					let mut builder = PathBuilder::fill();
					let square = Bounds::centered_at(bounds.center(), size(px(side), px(side)));
					morph.add_to(progress, &mut builder, square);
					let path = builder
						.build()
						.expect("Material's shapes have finite points");
					window.paint_path(path, black());
				},
			)
			.size_full()
		},
		(48., 48.),
	);
	filled(&drawn).1
}

fn assert_outline(actual: &[Segment], expected: &[Segment]) {
	let numbers = |segment: &Segment| match *segment {
		Segment::MoveTo { x, y } | Segment::LineTo { x, y } => vec![x, y],
		Segment::Close => Vec::new(),
		Segment::CubicTo {
			control_a_x,
			control_a_y,
			control_b_x,
			control_b_y,
			x,
			y,
		} => vec![control_a_x, control_a_y, control_b_x, control_b_y, x, y],
		Segment::QuadTo { .. } => panic!("a shape's outline is of lines and curves: {segment:?}"),
	};
	let close = actual.len() == expected.len()
		&& actual.iter().zip(expected).all(|(actual, expected)| {
			let (actual, expected) = (numbers(actual), numbers(expected));
			actual.len() == expected.len()
				&& actual
					.iter()
					.zip(&expected)
					.all(|(a, e)| (a - e).abs() < 1e-4)
		});
	assert!(close, "the outline is {actual:?}, not {expected:?}");
}

fn loops(bytes: &[u8]) -> Vec<(ValueId, f32)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let loops = batch.ops().filter_map(|op| match op {
		Op::CreateValue {
			value,
			source: ValueSource::Looping {
				period,
				repeat: Repeat::Restart,
			},
			..
		} => Some((value, period)),
		_ => None,
	});
	loops.collect()
}

fn looping_every(loops: &[(ValueId, f32)], period: f32) -> ValueId {
	let mut every = loops
		.iter()
		.filter(|(_, each)| (each - period).abs() < 1e-3);
	let (value, _) = every.next().expect("a value loops in the period");
	assert!(every.next().is_none(), "one value loops in the period");
	*value
}

const LINEAR: Easing = Easing {
	x1: 0.,
	y1: 0.,
	x2: 1.,
	y2: 1.,
};

#[test]
fn a_determinate_indicator_is_told_as_a_progress_indicator_with_its_progress() {
	for (progress, shown) in [(0.25, 0.25), (1.5, 1.), (f32::NAN, 0.)] {
		let (added, _) = support::sent(
			move || LoadingIndicator::determinate("refresh", "Refreshing", progress),
			(48., 48.),
		);
		let props = support::indicator(&added);
		support::assert_sized(&props, 48., 48.);
		assert!(props.contains(&Prop::AccessibilityLabel("Refreshing")));
		let range = Prop::ValueRange(Some(ValueRange {
			min: 0.,
			max: 1.,
			value: shown,
		}));
		assert!(props.contains(&range), "{progress} is told as {shown}");
	}
}

#[test]
fn the_app_s_style_sizes_the_indicator() {
	let (added, _) = support::sent(
		|| {
			LoadingIndicator::determinate("refresh", "Refreshing", 0.5)
				.w(px(96.))
				.h(px(64.))
		},
		(96., 64.),
	);
	support::assert_sized(&support::indicator(&added), 96., 64.);
}

#[test]
fn a_determinate_indicator_fills_a_turned_circle_morphing_into_a_soft_burst_and_turns_back() {
	let (morph, scale) = determinate_morph();
	for (progress, shown) in [(0., 0.), (0.5, 0.5), (1., 1.), (1.5, 1.), (-0.5, 0.)] {
		let (added, drawn) = support::sent(
			move || LoadingIndicator::determinate("refresh", "Refreshing", progress),
			(48., 48.),
		);
		let (color, outline) = filled(&drawn);
		assert_eq!(color, PRIMARY);
		assert_outline(&outline, &reference(&morph, shown, scale));
		let turned = support::props(&added)
			.into_values()
			.flatten()
			.filter(|prop| matches!(prop, Prop::Rotation(degrees) if *degrees != 0.))
			.collect::<Vec<_>>();
		if shown > 0. {
			assert_eq!(turned, [Prop::Rotation(-180. * shown)]);
		} else {
			assert!(turned.is_empty(), "{turned:?}");
		}
	}
}

/// An app that shows an indicator driven by a free value, the batches that add it and draw its
/// canvas, and how many times its view has rendered.
struct Driven {
	app: TestApp,
	value: Entity<DrivenValue>,
	renders: Rc<Cell<u32>>,
	added: Vec<u8>,
	drawn: Vec<u8>,
}

impl Driven {
	fn shown() -> Self {
		let mut app = TestApp::new();
		let value = app.update(|cx| cx.new(|cx| DrivenValue::free(0., cx)));
		let renders = Rc::new(Cell::new(0));
		let (shown, rendered) = (value.clone(), Rc::clone(&renders));
		support::open(&mut app, move || {
			rendered.set(rendered.get() + 1);
			LoadingIndicator::driven("pull", "Refreshing", &shown).into_any_element()
		});
		let added = support::batch(&mut app);
		let batch = Batch::parse(&added).expect("the engine writes well-formed batches");
		let canvas = batch.ops().find_map(|op| match op {
			Op::Create {
				node,
				kind: NodeKind::Canvas,
			} => Some(node),
			_ => None,
		});
		app.canvas_size(canvas.expect("a node is a canvas"), 48., 48.);
		let drawn = support::batch(&mut app);
		Self {
			app,
			value,
			renders,
			added,
			drawn,
		}
	}

	fn value_id(&self) -> ValueId {
		let batch = Batch::parse(&self.added).expect("the engine writes well-formed batches");
		let mut created = batch.ops().filter_map(|op| match op {
			Op::CreateValue {
				value,
				source: ValueSource::Free,
				..
			} => Some(value),
			_ => None,
		});
		let value = created.next().expect("the app's value is created");
		assert!(created.next().is_none(), "one value is created");
		value
	}
}

#[test]
fn a_driven_indicator_is_told_as_a_progress_indicator_with_no_progress() {
	let driven = Driven::shown();
	let props = support::indicator(&driven.added);
	support::assert_sized(&props, 48., 48.);
	assert!(props.contains(&Prop::AccessibilityLabel("Refreshing")));
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
}

#[test]
fn a_driven_indicator_morphs_a_turned_circle_into_a_soft_burst_and_turns_back_as_its_value_goes_from_0_to_1()
 {
	let driven = Driven::shown();
	let value = driven.value_id();

	let bound = support::bindings(&driven.drawn);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	assert_eq!(binding.value, value);
	let Mapping::Drawings(drawings) = binding.mapping else {
		panic!("the canvas's drawing is bound: {binding:?}");
	};
	// Outside its stops the host draws the one at the nearer stop.
	assert_eq!(drawings.start(), 0.);
	let intervals: Vec<_> = drawings.intervals().collect();
	let [interval] = &intervals[..] else {
		panic!("the drawing moves from 0 to 1: {intervals:?}");
	};
	assert_eq!((interval.easing, interval.end), (LINEAR, 1.));
	let (morph, scale) = determinate_morph();
	for (list, progress) in [(&interval.from, 0.), (&interval.to, 1.)] {
		let (color, outline) = filled_list(list);
		assert_eq!(color, PRIMARY);
		assert_outline(&outline, &reference(&morph, progress, scale));
	}

	let turned: Vec<_> = support::bindings(&driven.added)
		.into_iter()
		.filter_map(|(_, binding)| match binding.mapping {
			Mapping::Stops(stops) => Some((binding.value, stops.iter().collect::<Vec<_>>())),
			_ => None,
		})
		.collect();
	// Outside its stops a bound prop is as at the nearer stop.
	assert_eq!(turned, [(value, vec![
		(0., Prop::Rotation(0.)),
		(1., Prop::Rotation(-180.))
	])]);
}

#[test]
fn the_host_moves_a_driven_indicator_with_no_render_of_the_app() {
	let mut driven = Driven::shown();
	let value = driven.value_id();
	for bytes in [&driven.added, &driven.drawn] {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		assert!(
			!batch
				.ops()
				.any(|op| matches!(op, Op::ObserveValue { observed: true, .. })),
			"the app is not told of each frame of the value, which would render it each frame"
		);
	}
	let renders = driven.renders.get();

	driven
		.app
		.update(|cx| driven.value.update(cx, |value, cx| value.set(0.6, cx)));
	assert_eq!(support::ops(&mut driven.app), [format!(
		"SetValue {{ value: {value:?}, number: 0.6 }}"
	)]);
	driven.app.value_changed(value, 0.3);
	assert_eq!(support::ops(&mut driven.app), [] as [String; 0]);
	assert_eq!(driven.renders.get(), renders, "the view does not render");
}

#[test]
fn an_indeterminate_indicator_is_told_as_a_progress_indicator_with_no_progress() {
	let (added, _) = support::sent(
		|| LoadingIndicator::indeterminate("sync", "Syncing"),
		(48., 48.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 48., 48.);
	assert!(props.contains(&Prop::AccessibilityLabel("Syncing")));
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
}

#[test]
fn an_indeterminate_indicator_morphs_through_seven_shapes_on_a_spring_a_step_every_650_ms() {
	let (added, drawn) = support::sent(
		|| LoadingIndicator::indeterminate("sync", "Syncing"),
		(48., 48.),
	);
	let morphing = looping_every(&loops(&added), 7. * 650.);

	let bound = support::bindings(&drawn);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	assert_eq!(binding.value, morphing);
	let Mapping::Drawings(drawings) = binding.mapping else {
		panic!("the canvas's drawing is bound: {binding:?}");
	};
	assert_eq!(drawings.start(), 0.);

	let polygons = SHAPES.map(MaterialShape::polygon);
	let scale = compose_scale(&polygons);
	let rising = Easing {
		x1: 0.24,
		y1: 0.,
		x2: 0.41,
		y2: 1.,
	};
	let mut expected = Vec::new();
	for (step, shape) in (0_u8..).zip(&polygons) {
		let next = &polygons[usize::from(step + 1) % polygons.len()];
		let morph = Morph::new(shape.clone(), next.clone());
		let at = |seconds: f32| (f32::from(step) + seconds / 0.65) / 7.;
		let [start, peak, end] =
			[0., OVERSHOOT, 1.].map(|progress| reference(&morph, progress, scale));
		expected.push((rising, start, peak.clone(), at(PEAK)));
		expected.push((LINEAR, peak, end.clone(), at(SPRING_END)));
		// It waits in the shape that the morph ends in until the next step.
		expected.push((LINEAR, end.clone(), end, at(0.65)));
	}
	let intervals: Vec<_> = drawings.intervals().collect();
	assert_eq!(intervals.len(), expected.len(), "{intervals:?}");
	for (interval, (easing, from, to, end)) in intervals.iter().zip(expected) {
		let ((from_color, drawn_from), (to_color, drawn_to)) =
			(filled_list(&interval.from), filled_list(&interval.to));
		assert_eq!((from_color, to_color), (PRIMARY, PRIMARY));
		assert_eq!(interval.easing, easing);
		assert!(
			(interval.end - end).abs() < 1e-4,
			"an interval ends at {}, not {end}",
			interval.end
		);
		assert_outline(&drawn_from, &from);
		assert_outline(&drawn_to, &to);
	}
}

fn filled_list(list: &DisplayList<'_>) -> (Rgba, Vec<Segment>) {
	let one: Result<[_; 1], _> = fills(list).try_into();
	let Ok([fill]) = one else {
		panic!("the indicator fills one shape");
	};
	fill
}

#[test]
fn an_indeterminate_indicator_turns_a_quarter_turn_with_each_morph_and_all_the_way_around() {
	let (added, _) = support::sent(
		|| LoadingIndicator::indeterminate("sync", "Syncing"),
		(48., 48.),
	);
	let loops = loops(&added);
	let (stepping, turning) = (
		looping_every(&loops, 4. * 650.),
		looping_every(&loops, 4666.),
	);
	let rotations: Vec<_> = support::bindings(&added)
		.into_iter()
		.filter_map(|(_, binding)| {
			let Mapping::Stops(stops) = binding.mapping else {
				return None;
			};
			let stops: Vec<(f32, f32)> = stops
				.iter()
				.map(|(at, prop)| match prop {
					Prop::Rotation(degrees) => (at, degrees),
					_ => panic!("the indicator is only turned: {prop:?}"),
				})
				.collect();
			Some((binding.value, stops))
		})
		.collect();
	let [(first, first_stops), (second, second_stops)] = &rotations[..] else {
		panic!("two views turn: {rotations:?}");
	};
	assert_eq!(
		(*first, &first_stops[..]),
		(turning, &[(0., 0.), (1., 360.)][..])
	);
	assert_eq!(*second, stepping);

	// Each step turns a quarter turn on as the spring goes, from a quarter turn on at first: past
	// it as the spring overshoots, back as Compose ends the spring, and still until the next step.
	let at = |step: f32, seconds: f32| (step + seconds / 0.65) / 4.;
	let degrees = |at: f32| match second_stops.iter().position(|(stop, _)| *stop > at) {
		Some(above) => {
			let ((from_at, from), (to_at, to)) = (second_stops[above - 1], second_stops[above]);
			from + (to - from) * (at - from_at) / (to_at - from_at)
		}
		None => second_stops.last().expect("a binding has stops").1,
	};
	assert!(
		second_stops.is_sorted_by(|a, b| a.0 < b.0),
		"{second_stops:?}"
	);
	assert_eq!(second_stops.first(), Some(&(0., 90.)));
	assert_eq!(second_stops.last(), Some(&(1., 450.)));
	for step in 0_u8..4 {
		let from = 90. * f32::from(step + 1);
		let step = f32::from(step);
		for seconds in [0.05, 0.1, 0.15, 0.2, 0.25, PEAK] {
			let expected = from + 90. * spring(seconds);
			let turned = degrees(at(step, seconds));
			assert!(
				(turned - expected).abs() < 0.5,
				"turned {turned}, not {expected}, {seconds} s into step {step}"
			);
		}
		for seconds in [0.3, 0.4, 0.65] {
			let turned = degrees(at(step, seconds));
			assert!(
				(turned - (from + 90.)).abs() < 1e-3,
				"turned {turned}, not {}, {seconds} s into step {step}",
				from + 90.
			);
		}
	}
}

#[test]
fn an_indeterminate_indicator_follows_each_of_its_values_from_the_batch_that_adds_it_in_nested_views()
 {
	let (added, _) = support::sent(
		|| LoadingIndicator::indeterminate("sync", "Syncing"),
		(48., 48.),
	);
	let loops = loops(&added);
	assert_eq!(loops.len(), 3, "{loops:?}");
	let bound: HashMap<ValueId, NodeId> = support::bindings(&added)
		.into_iter()
		.map(|(node, binding)| (binding.value, node))
		.collect();
	let follows = |period: f32| bound[&looping_every(&loops, period)];
	let (morphs, steps, turns) = (follows(7. * 650.), follows(4. * 650.), follows(4666.));

	let batch = Batch::parse(&added).expect("the engine writes well-formed batches");
	let children = support::children(batch.ops());
	let canvas = batch.ops().find_map(|op| match op {
		Op::Create {
			node,
			kind: NodeKind::Canvas,
		} => Some(node),
		_ => None,
	});
	assert_eq!(Some(morphs), canvas, "the canvas follows the morphs");
	assert_eq!(
		children[&steps],
		[morphs],
		"the quarter turns hold the canvas"
	);
	assert_eq!(
		children[&turns],
		[steps],
		"the steady turn holds the quarter turns"
	);
}

#[test]
fn a_contained_indicator_is_drawn_on_a_circle_in_the_primary_container_color() {
	let (added, drawn) = support::sent(
		|| LoadingIndicator::determinate("refresh", "Refreshing", 0.5).contained(),
		(48., 48.),
	);
	let props = support::indicator(&added);
	assert!(
		props.contains(&Prop::Background(PRIMARY_CONTAINER)),
		"{props:?}"
	);
	let radius = props.iter().find_map(|prop| match prop {
		Prop::TopLeftRadius(radius) => Some(*radius),
		_ => None,
	});
	assert!(
		radius.is_some_and(|radius| radius >= 24.),
		"a corner of {radius:?}"
	);
	assert_eq!(filled(&drawn).0, ON_PRIMARY_CONTAINER);

	let (_, drawn) = support::sent(
		|| LoadingIndicator::indeterminate("sync", "Syncing").contained(),
		(48., 48.),
	);
	let bound = support::bindings(&drawn);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	let Mapping::Drawings(drawings) = binding.mapping else {
		panic!("the canvas's drawing is bound: {binding:?}");
	};
	for interval in drawings.intervals() {
		assert_eq!(filled_list(&interval.from).0, ON_PRIMARY_CONTAINER);
	}
}

#[test]
fn indeterminate_indicators_with_two_ids_each_keep_their_motion_through_renders() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.child(LoadingIndicator::indeterminate("sync", "Syncing"))
			.child(LoadingIndicator::indeterminate("upload", "Uploading"))
			.into_any_element()
	});
	let added = support::batch(&mut app);
	let batch = Batch::parse(&added).expect("the engine writes well-formed batches");
	let mut created: Vec<String> = Vec::new();
	for op in batch.ops() {
		if let Op::Create {
			node,
			kind: NodeKind::Canvas,
		} = op
		{
			app.canvas_size(node, 48., 48.);
		}
		created.push(format!("{op:?}"));
	}
	// The value that morphs an indicator is made with the drawing of its canvas.
	created.extend(support::ops(&mut app));
	let values = created.iter().filter(|op| op.starts_with("CreateValue"));
	assert_eq!(values.count(), 6, "{created:?}");
	assert!(
		!created.iter().any(|op| op.starts_with("ObserveValue")),
		"the app is not told of each frame of the values, which would render it each frame: \
		 {created:?}"
	);

	app.update(App::refresh_windows);
	let rendered = support::ops(&mut app);
	assert!(
		!rendered.iter().any(|op| op.contains("Value {")),
		"the indicators keep their values: {rendered:?}"
	);
}

#[test]
fn the_app_s_colors_draw_the_indicator_and_its_container() {
	let (_, drawn) = support::sent(
		|| LoadingIndicator::determinate("refresh", "Refreshing", 0.5).color(support::red()),
		(48., 48.),
	);
	assert_eq!(filled(&drawn).0, support::RED);

	let (added, drawn) = support::sent(
		|| {
			LoadingIndicator::determinate("refresh", "Refreshing", 0.5)
				.container_color(support::blue())
		},
		(48., 48.),
	);
	let props = support::indicator(&added);
	assert!(
		props.contains(&Prop::Background(support::BLUE)),
		"a container color draws the indicator contained: {props:?}"
	);
	assert_eq!(filled(&drawn).0, ON_PRIMARY_CONTAINER);
}
