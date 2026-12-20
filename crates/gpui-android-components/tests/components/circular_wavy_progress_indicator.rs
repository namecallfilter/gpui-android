//! A wavy circular progress indicator strokes, with Compose's tokens and the theme's colors, its
//! progress clockwise from the top of a circle as a ring of waves, over a track the rest of the
//! way, and tells accessibility services its label and progress. The waves move back around it by
//! a wave a second with a value that loops, and rise and fall with the progress with another. An
//! indeterminate one turns, grows and shrinks as a straight one does.

use std::f32::consts::PI;

use gpui::android::{Repeat, TestApp};
use gpui::prelude::*;
use gpui::{App, px};
use gpui_android_components::CircularWavyProgressIndicator;
use gpui_android_wire::{
	Batch, Command, DisplayList, DrawingGrid, LineCap, Mapping, Op, Paint, Prop, Rgba, Segment,
	ValueId, ValueRange, ValueSource,
};

use crate::support;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);

#[derive(Debug)]
struct Stroke {
	color: Rgba,
	trim: (f32, f32),
	ends: Vec<(f32, f32)>,
	bulges: Vec<(f32, f32)>,
	box_size: (f32, f32),
}

fn drawn(list: &DisplayList<'_>) -> [Stroke; 2] {
	let strokes: Vec<Stroke> = list
		.commands()
		.map(|command| {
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
			let (mut ends, mut bulges, mut points) = (Vec::new(), Vec::new(), Vec::new());
			for segment in segments.iter() {
				match segment {
					Segment::MoveTo { x, y } => ends.push((x, y)),
					Segment::CubicTo {
						control_a_x,
						control_a_y,
						control_b_x,
						control_b_y,
						x,
						y,
					} => {
						let &(from_x, from_y) =
							ends.last().expect("a curve follows where the path starts");
						bulges.push((
							(from_x + 3. * (control_a_x + control_b_x) + x) / 8.,
							(from_y + 3. * (control_a_y + control_b_y) + y) / 8.,
						));
						ends.push((x, y));
						points.extend([(control_a_x, control_a_y), (control_b_x, control_b_y)]);
					}
					Segment::Close => {}
					_ => panic!("an outline of curves: {segment:?}"),
				}
			}
			points.extend(&ends);
			let (low, high) = points.iter().fold(
				(
					(f32::INFINITY, f32::INFINITY),
					(f32::NEG_INFINITY, f32::NEG_INFINITY),
				),
				|(low, high), &(x, y)| {
					((low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y)))
				},
			);
			Stroke {
				color,
				trim: (stroke.trim_start, stroke.trim_end),
				ends,
				bulges,
				box_size: (high.0 - low.0, high.1 - low.1),
			}
		})
		.collect();
	let Ok([track, waves]) = <[Stroke; 2]>::try_from(strokes) else {
		panic!("a track and then the waves");
	};
	assert_eq!((track.color, waves.color), (SECONDARY_CONTAINER, PRIMARY));
	[track, waves]
}

fn grid(bytes: &[u8]) -> (ValueId, DrawingGrid<'_>) {
	let bound = support::bindings(bytes);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	let Mapping::DrawingGrid(grid) = binding.mapping else {
		panic!("the canvas follows two values: {binding:?}");
	};
	(binding.value, grid)
}

fn corners(grid: &DrawingGrid<'_>, cell: usize) -> [[Stroke; 2]; 4] {
	let corners = grid.cells().nth(cell).expect("the grid has the cell");
	corners.map(|list| drawn(&list))
}

fn created(bytes: &[u8]) -> Vec<(ValueId, ValueSource, f32)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let values = batch.ops().filter_map(|op| match op {
		Op::CreateValue {
			value,
			source,
			number,
		} => Some((value, source, number)),
		_ => None,
	});
	values.collect()
}

fn assert_trim(expected: (f32, f32), actual: (f32, f32)) {
	assert!(
		(expected.0 - actual.0).abs() < 1e-5 && (expected.1 - actual.1).abs() < 1e-5,
		"trimmed to {actual:?}, not {expected:?}"
	);
}

fn polar(ends: &[(f32, f32)], width: f32) -> Vec<(f32, f32)> {
	let middle = width / 2.;
	let polar = ends.iter().map(|&(x, y)| {
		let (right, up) = (x - middle, middle - y);
		(right.hypot(up), right.atan2(up) / (2. * PI))
	});
	polar.collect()
}

fn wave_turns(width: f32) -> f32 {
	let (_, drawn) = support::sent(
		move || {
			CircularWavyProgressIndicator::determinate("upload", "Uploading", 0.5).size(px(width))
		},
		(width, width),
	);
	let (_, grid) = grid(&drawn);
	let last = grid.cells().len() - 1;
	let [_, [_, moved], ..] = corners(&grid, last);
	let [(_, turns)] = polar(&moved.ends[..1], width)[..] else {
		panic!("the waves start somewhere");
	};
	-turns
}

#[test]
fn a_determinate_indicator_strokes_its_progress_as_waves_from_the_top_and_its_track_apart_from_it()
{
	let (added, drawn) = support::sent(
		|| CircularWavyProgressIndicator::determinate("upload", "Uploading", 0.5),
		(48., 48.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 48., 48.);
	for prop in [
		Prop::AccessibilityLabel("Uploading"),
		Prop::ValueRange(Some(ValueRange {
			min: 0.,
			max: 1.,
			value: 0.5,
		})),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
	let (phase, grid) = grid(&drawn);
	let values = created(&added);
	let second = ValueSource::Looping {
		period: 1000.,
		repeat: Repeat::Restart,
	};
	assert!(
		values.contains(&(phase, second, 0.))
			&& values.contains(&(grid.across, ValueSource::Free, 1.)),
		"the waves move with a value that loops every second, and are as tall as a free value has \
		 them, at their full height halfway: {values:?}"
	);
	assert_eq!(grid.along_stops().numbers().collect::<Vec<_>>(), [
		0., 0.25, 0.5, 0.75, 1.
	]);
	assert_eq!(grid.across_stops().numbers().collect::<Vec<_>>(), [0., 1.]);

	// Each round cap reaches half the stroke's 4 dp past its end, so the 4 dp gap is 8 dp apart.
	let gap = 8. / (PI * 44.);
	let [[track, flat], _, [_, tall], _] = corners(&grid, 0);
	assert_trim((0.5 + gap, 1. - gap), track.trim);
	// As in Compose, the box around the circle's points and control points is as wide as the
	// middle of the stroke, which leaves the circle a little narrower.
	assert!(
		(track.box_size.0.max(track.box_size.1) - 44.).abs() < 1e-3,
		"{:?}",
		track.box_size
	);
	let circle = polar(&track.ends, 48.);
	let radius = circle[0].0;
	assert!((21.4..22.).contains(&radius), "{radius}");
	assert!(
		circle.iter().all(|end| (end.0 - radius).abs() < 1e-3),
		"the track is a circle: {circle:?}"
	);
	assert!(
		circle[0].1.abs() < 1e-6,
		"the track starts at the top: {circle:?}"
	);
	// The waves are the outline drawn twice over, so half of the way along it is once around.
	assert_trim((0., 0.25), flat.trim);
	let flat = polar(&flat.ends, 48.);
	assert!(
		flat[0].1.abs() < 1e-5,
		"the waves start at the top: {flat:?}"
	);
	assert!(
		flat.iter().all(|end| (end.0 - radius).abs() < 1e-3),
		"flat waves are the track's circle: {flat:?}"
	);
	let bulges = polar(&tall.bulges, 48.);
	let tall = polar(&tall.ends, 48.);
	assert!(
		tall[0].1.abs() < 1e-5,
		"the waves start at the top: {tall:?}"
	);
	let (nearest, farthest) = tall
		.iter()
		.chain(&bulges)
		.fold((f32::INFINITY, 0_f32), |(near, far), (radius, _)| {
			(near.min(*radius), far.max(*radius))
		});
	// The star of Compose's waves reaches in a quarter of the way, and its rounded points and the
	// rounding between them leave its waves about 2.5 dp tall, out to the circle.
	assert!(
		(farthest - radius).abs() < 0.1 && (2.3..2.7).contains(&(farthest - nearest)),
		"the waves at their full height go from {nearest} to {farthest} dp from the middle"
	);
}

#[test]
fn the_waves_move_back_around_by_a_wave_a_second_of_which_there_are_as_many_as_are_15_dp_long() {
	let (_, drawn) = support::sent(
		|| CircularWavyProgressIndicator::determinate("upload", "Uploading", 0.5),
		(48., 48.),
	);
	let (_, grid) = grid(&drawn);
	// Each quarter of a wave is drawn, and the host moves straight between them.
	for (cell, phase) in [(0, 0.), (1, 0.25), (2, 0.5), (3, 0.75)] {
		let [[_, waves], ..] = corners(&grid, cell);
		let moved = phase / 9.;
		assert_trim((moved / 2., f32::midpoint(0.5, moved)), waves.trim);
		let [(radius, turns)] = polar(&waves.ends[..1], 48.)[..] else {
			panic!("the waves start somewhere");
		};
		assert!(
			(radius - 21.45).abs() < 0.01 && (turns + moved).abs() < 1e-5,
			"at {phase} the waves start on the circle {moved} of a turn back from the top, not \
			 {turns} at {radius}"
		);
	}
	// About 15 dp a wave around the middle of the stroke, and at least 5.
	for (width, waves) in [(48., 9.), (96., 19.), (24., 5.)] {
		let turns = wave_turns(width);
		assert!(
			(turns - 1. / waves).abs() < 1e-5,
			"{waves} waves around {width} dp, not {}",
			1. / turns
		);
	}
}

#[test]
fn an_indeterminate_indicator_turns_and_grows_as_a_straight_one_does_with_waves_that_move() {
	let (added, drawn) = support::sent(
		|| CircularWavyProgressIndicator::indeterminate("sync", "Syncing"),
		(48., 48.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 48., 48.);
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
	let rotations: Vec<(f32, f32)> = support::bindings(&added)
		.into_iter()
		.filter_map(|(_, binding)| match binding.mapping {
			Mapping::Stops(stops) => Some(
				stops
					.iter()
					.map(|(at, prop)| match prop {
						Prop::Rotation(degrees) => (at, degrees),
						_ => panic!("the indicator is only turned: {prop:?}"),
					})
					.collect::<Vec<_>>(),
			),
			_ => None,
		})
		.flatten()
		.collect();
	assert_eq!(
		(rotations.first(), rotations.last()),
		(Some(&(0., 90.)), Some(&(1., 1530.))),
		"the indicator turns as a straight one does: {rotations:?}"
	);

	let (turning, grid) = grid(&drawn);
	let values = created(&added);
	let looping = |period: f32| ValueSource::Looping {
		period,
		repeat: Repeat::Restart,
	};
	assert!(
		values.contains(&(turning, looping(6000.), 0.))
			&& values.contains(&(grid.across, looping(1000.), 0.)),
		"the indicator turns over six seconds and its waves move a wave a second: {values:?}"
	);
	assert_eq!(grid.along_stops().numbers().collect::<Vec<_>>(), [
		0., 0.5, 1.
	]);
	// A tenth of the way around at the start, 87 % halfway, with the track apart from it.
	let gap = 8. / (PI * 44.);
	for (cell, sweep) in [(0, 0.1), (4, 0.87)] {
		let [[track, waves], ..] = corners(&grid, cell);
		assert_trim((sweep + gap, 1. - gap), track.trim);
		assert_trim((0., sweep / 2.), waves.trim);
	}
}

#[test]
fn indicators_keep_their_values_through_renders() {
	for build in [
		|| CircularWavyProgressIndicator::indeterminate("sync", "Syncing"),
		|| CircularWavyProgressIndicator::determinate("upload", "Uploading", 0.5),
	] {
		let mut app = TestApp::new();
		support::open(&mut app, move || build().into_any_element());
		let created = support::ops(&mut app);
		let values = created.iter().filter(|op| op.starts_with("CreateValue"));
		assert_eq!(values.count(), 2, "{created:?}");
		assert!(
			!created.iter().any(|op| op.starts_with("ObserveValue")),
			"the app is not told of each frame of the values: {created:?}"
		);
		app.update(App::refresh_windows);
		let rendered = support::ops(&mut app);
		assert!(
			!rendered.iter().any(|op| op.contains("Value {")),
			"the indicator keeps its values: {rendered:?}"
		);
	}
}

#[test]
fn the_app_s_colors_draw_the_indicator_and_its_track() {
	let (_, drawn) = support::sent(
		|| {
			CircularWavyProgressIndicator::determinate("upload", "Uploading", 0.5)
				.color(support::red())
				.track_color(support::blue())
		},
		(48., 48.),
	);
	let (_, grid) = grid(&drawn);
	let [corner, ..] = grid.cells().next().expect("the grid has a cell");
	assert_eq!(support::paints(&corner), [support::BLUE, support::RED]);
}
