//! A circular progress indicator strokes, with Compose's tokens and the theme's colors, its
//! progress clockwise from the top of a circle over a track the rest of the way, and tells
//! accessibility services its label and progress. An indeterminate one turns, grows and shrinks
//! its stroke with a value that it keeps through renders, and has no track and no progress.

use std::f32::consts::PI;

use gpui::android::{Repeat, TestApp};
use gpui::prelude::*;
use gpui::{App, div, px};
use gpui_android_components::CircularProgressIndicator;
use gpui_android_wire::{
	Batch, Command, DisplayList, Easing, LineCap, Mapping, Op, Paint, Prop, Rgba, Segment,
	ValueRange, ValueSource,
};

use crate::support;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);

#[derive(Debug)]
struct Stroke {
	color: Rgba,
	trim: (f32, f32),
	segments: Vec<Segment>,
}

fn strokes(bytes: &[u8]) -> Vec<Stroke> {
	let nodes = support::props(bytes);
	let mut lists = nodes.values().flatten().filter_map(|prop| match prop {
		Prop::DisplayList(list) => Some(list),
		_ => None,
	});
	let list = lists.next().expect("a node is a canvas");
	assert!(lists.next().is_none(), "one node is a canvas");
	drawn(list)
}

fn drawn(list: &DisplayList<'_>) -> Vec<Stroke> {
	let strokes = list.commands().map(|command| {
		let Command::Stroke {
			stroke,
			paint: Paint::Solid(color),
			segments,
			..
		} = command
		else {
			panic!("the indicator is drawn of solid strokes: {command:?}");
		};
		assert_eq!((stroke.width, stroke.cap), (4., LineCap::Round));
		Stroke {
			color,
			trim: (stroke.trim_start, stroke.trim_end),
			segments: segments.iter().collect(),
		}
	});
	strokes.collect()
}

fn around(gap: f32, width: f32) -> f32 {
	gap / (PI * width)
}

fn assert_trim(expected: (f32, f32), actual: (f32, f32)) {
	assert!(
		(expected.0 - actual.0).abs() < 1e-6 && (expected.1 - actual.1).abs() < 1e-6,
		"trimmed to {actual:?}, not {expected:?}"
	);
}

fn assert_circle(segments: &[Segment], width: f32) {
	let (middle, radius) = (width / 2., (width - 4.) / 2.);
	let mut ends = Vec::new();
	for segment in segments {
		match *segment {
			Segment::MoveTo { x, y } => ends.push((x, y)),
			Segment::CubicTo {
				control_a_x,
				control_a_y,
				control_b_x,
				control_b_y,
				x,
				y,
			} => {
				let &(from_x, from_y) = ends.last().expect("a curve follows where the path starts");
				let bulge = (
					(from_x + 3. * (control_a_x + control_b_x) + x) / 8.,
					(from_y + 3. * (control_a_y + control_b_y) + y) / 8.,
				);
				let from_middle = (bulge.0 - middle).hypot(bulge.1 - middle);
				assert!(
					(from_middle - radius).abs() < 0.01,
					"a curve bulges to {bulge:?}, not {radius} from the middle"
				);
				ends.push((x, y));
			}
			_ => panic!("a circle of curves: {segment:?}"),
		}
	}
	let top = (middle, middle - radius);
	assert_eq!((ends.first(), ends.last()), (Some(&top), Some(&top)));
	let at = |corner: (f32, f32)| ends.iter().position(|end| *end == corner);
	let corners = [
		(middle + radius, middle),
		(middle, middle + radius),
		(middle - radius, middle),
	]
	.map(at);
	assert!(
		corners.iter().all(Option::is_some) && corners.is_sorted(),
		"the circle passes its right, its bottom and its left in turn: {ends:?}"
	);
}

#[test]
fn a_determinate_indicator_strokes_its_progress_from_the_top_clockwise_and_its_track_apart_from_it()
{
	let (added, drawn) = support::sent(
		|| CircularProgressIndicator::determinate("upload", "Uploading", 0.25),
		(40., 40.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 40., 40.);
	for prop in [
		Prop::AccessibilityLabel("Uploading"),
		Prop::ValueRange(Some(ValueRange {
			min: 0.,
			max: 1.,
			value: 0.25,
		})),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
	let strokes = strokes(&drawn);
	let [track, progress] = &strokes[..] else {
		panic!("a track and then the progress: {strokes:?}");
	};
	// Each round cap reaches half the stroke's 4 dp past its end, so the 4 dp gap is 8 dp apart.
	let gap = around(8., 40.);
	assert_eq!(
		(track.color, progress.color),
		(SECONDARY_CONTAINER, PRIMARY)
	);
	assert_trim((0.25 + gap, 1. - gap), track.trim);
	assert_trim((0., 0.25), progress.trim);
	assert_circle(&progress.segments, 40.);
	assert_eq!(track.segments, progress.segments);
}

#[test]
fn a_progress_past_either_end_is_shown_and_told_as_that_end_and_one_that_is_not_a_number_as_0() {
	let gap = around(8., 40.);
	for (progress, shown, track) in [
		(-0.5, 0., (0., 1.)),
		(f32::NEG_INFINITY, 0., (0., 1.)),
		(f32::INFINITY, 1., (1. - gap, 1.)),
		(f32::NAN, 0., (0., 1.)),
		(1.5, 1., (1. - gap, 1.)),
	] {
		let (added, drawn) = support::sent(
			move || CircularProgressIndicator::determinate("load", "Loading", progress),
			(40., 40.),
		);
		let range = Prop::ValueRange(Some(ValueRange {
			min: 0.,
			max: 1.,
			value: shown,
		}));
		assert!(
			support::indicator(&added).contains(&range),
			"{progress} is told as {shown}"
		);
		let strokes = strokes(&drawn);
		assert_trim(track, strokes[0].trim);
		assert_trim((0., shown), strokes[1].trim);
	}
}

#[test]
fn where_less_than_two_gaps_are_left_the_track_covers_what_compose_s_negative_sweep_does() {
	let gap = around(8., 40.);
	for (progress, track) in [(0.9, (1. - gap, 0.9 + gap)), (0.95, (1. - gap, 1.))] {
		let (_, drawn) = support::sent(
			move || CircularProgressIndicator::determinate("load", "Loading", progress),
			(40., 40.),
		);
		assert_trim(track, strokes(&drawn)[0].trim);
	}
}

#[test]
fn the_app_s_style_sizes_the_indicator_and_its_circle_and_gap_go_by_its_width() {
	// As in Compose, the gap goes around a circle as wide as the indicator, and leaves the caps out
	// where the indicator is taller than wide.
	for (size, gap) in [
		((80., 80.), around(8., 80.)),
		((60., 40.), around(8., 60.)),
		((40., 60.), around(4., 40.)),
	] {
		let (added, drawn) = support::sent(
			move || {
				CircularProgressIndicator::determinate("load", "Loading", 0.5)
					.w(px(size.0))
					.h(px(size.1))
			},
			size,
		);
		support::assert_sized(&support::indicator(&added), size.0, size.1);
		let strokes = strokes(&drawn);
		assert_trim((0.5 + gap, 1. - gap), strokes[0].trim);
		assert_circle(&strokes[0].segments, size.0);
	}
}

#[test]
fn an_indeterminate_indicator_is_told_as_a_progress_indicator_with_no_progress() {
	let (added, _) = support::sent(
		|| CircularProgressIndicator::indeterminate("sync", "Syncing"),
		(40., 40.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 40., 40.);
	assert!(props.contains(&Prop::AccessibilityLabel("Syncing")));
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
}

#[test]
fn an_indeterminate_indicator_turns_and_grows_with_a_value_that_loops_every_six_seconds() {
	let (added, drawn_bytes) = support::sent(
		|| CircularProgressIndicator::indeterminate("sync", "Syncing"),
		(40., 40.),
	);
	let created = Batch::parse(&added).expect("the engine writes well-formed batches");
	let looping = created.ops().filter(|op| {
		matches!(op, Op::CreateValue {
			source: ValueSource::Looping {
				period: 6000.,
				repeat: Repeat::Restart,
			},
			..
		})
	});
	assert_eq!(looping.count(), 1, "one value loops every six seconds");

	// Compose's indicator starts at the right of the circle, and the turn adds Compose's global
	// rotation, linear over three turns a period, and its quarter turns, each linear over 300 ms.
	let turns = [
		(0., 90.),
		(0.05, 234.),
		(0.25, 450.),
		(0.3, 594.),
		(0.5, 810.),
		(0.55, 954.),
		(0.75, 1170.),
		(0.8, 1314.),
		(1., 1530.),
	];
	let rotations: Vec<Vec<(f32, f32)>> = support::bindings(&added)
		.into_iter()
		.filter_map(|(_, binding)| match binding.mapping {
			Mapping::Stops(stops) => Some(
				stops
					.iter()
					.map(|(at, prop)| match prop {
						Prop::Rotation(degrees) => (at, degrees),
						_ => panic!("the indicator is only turned: {prop:?}"),
					})
					.collect(),
			),
			_ => None,
		})
		.collect();
	assert_eq!(rotations, [turns.to_vec()]);

	let bound = support::bindings(&drawn_bytes);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	let Mapping::Drawings(drawings) = binding.mapping else {
		panic!("the canvas's drawing is bound: {binding:?}");
	};
	assert_eq!(drawings.start(), 0.);
	let shrinking = Easing {
		x1: 0.2,
		y1: 0.,
		x2: 0.,
		y2: 1.,
	};
	let linear = Easing {
		x1: 0.,
		y1: 0.,
		x2: 1.,
		y2: 1.,
	};
	let intervals: Vec<_> = drawings
		.intervals()
		.map(|interval| {
			let [from] = &drawn(&interval.from)[..] else {
				panic!("the indicator is one stroke, with no track");
			};
			let [to] = &drawn(&interval.to)[..] else {
				panic!("the indicator is one stroke, with no track");
			};
			assert_eq!((from.color, to.color), (PRIMARY, PRIMARY));
			assert_circle(&from.segments, 40.);
			(interval.easing, from.trim, to.trim, interval.end)
		})
		.collect();
	assert_eq!(intervals, [
		(linear, (0., 0.1), (0., 0.87), 0.5),
		(shrinking, (0., 0.87), (0., 0.1), 1.),
	]);
}

#[test]
fn indeterminate_indicators_with_two_ids_each_keep_a_value_of_their_own_through_renders() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.child(CircularProgressIndicator::indeterminate("sync", "Syncing"))
			.child(CircularProgressIndicator::indeterminate(
				"upload",
				"Uploading",
			))
			.into_any_element()
	});
	let created = support::ops(&mut app);
	let values = created.iter().filter(|op| op.starts_with("CreateValue"));
	assert_eq!(values.count(), 2, "{created:?}");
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
fn the_app_s_colors_and_stroke_width_draw_the_indicator_and_its_track() {
	let (_, drawn) = support::sent(
		|| {
			CircularProgressIndicator::determinate("upload", "Uploading", 0.25)
				.color(support::red())
				.track_color(support::blue())
				.stroke_width(px(8.))
		},
		(40., 40.),
	);
	let list = support::display_list(&drawn);
	assert_eq!(support::paints(&list), [support::BLUE, support::RED]);
	let trims: Vec<(f32, f32)> = list
		.commands()
		.map(|command| {
			let Command::Stroke { stroke, .. } = command else {
				panic!("the indicator is drawn of strokes: {command:?}");
			};
			assert_eq!(stroke.width, 8.);
			(stroke.trim_start, stroke.trim_end)
		})
		.collect();
	// Each round cap reaches half the stroke's 8 dp past its end, so the 4 dp gap is 12 dp apart.
	let gap = around(12., 40.);
	assert_trim((0.25 + gap, 1. - gap), trims[0]);
	assert_trim((0., 0.25), trims[1]);
}
