//! A wavy linear progress indicator strokes, with Compose's tokens and the theme's colors, its
//! progress as a wave from the start over a track the rest of the way to a stop at its end, and
//! tells accessibility services its label and progress. The wave moves back by a wavelength a
//! second with a value that loops, and rises and falls with the progress with another. An
//! indeterminate one moves two wavy lines across it, over a track around them.

use std::cell::Cell;
use std::mem::{self, Discriminant};
use std::rc::Rc;

use gpui::android::{Environment, LayoutDirection, Repeat, TestApp};
use gpui::prelude::*;
use gpui::{App, div, px};
use gpui_android_components::LinearWavyProgressIndicator;
use gpui_android_wire::{
	Batch, Brush, Command, DisplayList, DrawingGrid, Easing, LineCap, Mapping, Op, Prop, Rgba,
	Segment, ValueId, ValueRange, ValueSource,
};

use crate::support;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);

#[derive(Debug, Clone, PartialEq)]
enum Mark {
	Line {
		color: Rgba,
		from: f32,
		to: f32,
		trim: (f32, f32),
	},
	Wave {
		from: f32,
		reach: f32,
		trim: (f32, f32),
	},
	Stop {
		x: f32,
		radius: f32,
	},
}

fn marks(list: &DisplayList<'_>) -> Vec<Mark> {
	let middle = list.height() / 2.;
	let marks = list.commands().map(|command| match command {
		Command::Stroke {
			stroke,
			brush: Brush::Solid(color),
			segments,
			..
		} => {
			assert_eq!((stroke.width, stroke.cap), (4., LineCap::Round));
			let trim = (stroke.trim_start, stroke.trim_end);
			let segments: Vec<Segment> = segments.iter().collect();
			match segments[..] {
				[
					Segment::MoveTo { x: from, y },
					Segment::LineTo { x: to, y: end },
				] => {
					assert_eq!((y, end), (middle, middle), "a line goes along the middle");
					Mark::Line {
						color,
						from,
						to,
						trim,
					}
				}
				[Segment::MoveTo { x: from, y }, ..] => {
					assert_eq!(y, middle, "a wave starts on the middle");
					assert_eq!(color, PRIMARY, "a wave is the indicator's");
					Mark::Wave {
						from,
						reach: reach(&segments[1..], middle),
						trim,
					}
				}
				_ => panic!("a stroke is a line or a wave: {segments:?}"),
			}
		}
		Command::Fill {
			brush: Brush::Solid(color),
			segments,
			..
		} => {
			assert_eq!(color, PRIMARY, "the stop is the indicator's");
			let xs = segments.iter().filter_map(|segment| match segment {
				Segment::MoveTo { x, .. } | Segment::CubicTo { x, .. } => Some(x),
				_ => None,
			});
			let (left, right) = xs.fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), x| {
				(left.min(x), right.max(x))
			});
			Mark::Stop {
				x: f32::midpoint(left, right),
				radius: (right - left) / 2.,
			}
		}
		_ => panic!("the indicator is drawn of solid strokes and fills: {command:?}"),
	});
	marks.collect()
}

fn reach(segments: &[Segment], middle: f32) -> f32 {
	let mut reaches = segments.iter().enumerate().map(|(index, segment)| {
		let Segment::QuadTo { control_y, y, .. } = *segment else {
			panic!("a wave is of quadratic curves: {segment:?}");
		};
		assert_eq!(y, middle, "each curve ends on the middle");
		let side = if index % 2 == 0 { 1. } else { -1. };
		side * (control_y - middle)
	});
	let first = reaches.next().expect("a wave has a curve");
	assert!(
		reaches.all(|reach| (reach - first).abs() < 1e-4),
		"each curve reaches as far, down and up in turn"
	);
	first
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

fn corners(grid: &DrawingGrid<'_>, cell: usize) -> [Vec<Mark>; 4] {
	let corners = grid.cells().nth(cell).expect("the grid has the cell");
	corners.map(|list| marks(&list))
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

fn assert_near(actual: f32, expected: f32) {
	assert!(
		(actual - expected).abs() < 1e-4,
		"{actual} is not {expected}"
	);
}

fn wave(from: f32, reach: f32, start: f32, end: f32) -> Mark {
	Mark::Wave {
		from,
		reach,
		trim: (start / 320., end / 320.),
	}
}

const SECOND: ValueSource = ValueSource::Looping {
	period: 1000.,
	repeat: Repeat::Restart,
};

#[test]
fn a_determinate_indicator_strokes_its_progress_as_a_wave_and_its_track_apart_from_it_to_a_stop() {
	let (added, drawn) = support::sent(
		|| LinearWavyProgressIndicator::determinate("upload", "Uploading", 0.5),
		(240., 10.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 240., 10.);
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
	assert!(
		values.contains(&(phase, SECOND, 0.)),
		"the wave moves with a value that loops every second: {values:?}"
	);
	assert!(
		values.contains(&(grid.across, ValueSource::Free, 1.)),
		"the wave is as tall as a free value has it, at its full height halfway: {values:?}"
	);
	assert_eq!(grid.along_stops().numbers().collect::<Vec<_>>(), [0., 1.]);
	assert_eq!(grid.across_stops().numbers().collect::<Vec<_>>(), [0., 1.]);
	// The track keeps 4 dp from the progress, which ends 120 dp along, and the round caps on either
	// side of the gap reach 2 dp into it. The wave shows from 2 dp along, where the round cap at its
	// start reaches the left of the indicator. At the end of the phase the wave is moved back by
	// 40 dp, and the part shown 40 dp further along it.
	let track = Mark::Line {
		color: SECONDARY_CONTAINER,
		from: 128.,
		to: 238.,
		trim: (0., 1.),
	};
	let stop = Mark::Stop {
		x: 238.,
		radius: 2.,
	};
	let [flat, moved, full, both] = corners(&grid, 0);
	for (corner, expected) in [
		(&flat, wave(0., 0., 2., 120.)),
		(&moved, wave(-40., 0., 42., 160.)),
		(&full, wave(0., 6., 2., 120.)),
		(&both, wave(-40., 6., 42., 160.)),
	] {
		assert_eq!(corner, &[track.clone(), expected, stop.clone()]);
	}
}

#[test]
fn the_wave_is_flat_over_the_first_tenth_of_the_way_and_from_95_percent_on_and_the_stop_shrinks() {
	for (progress, waving) in [(0.05, 0.), (0.1, 0.), (0.11, 1.), (0.94, 1.), (0.95, 0.)] {
		let (added, drawn) = support::sent(
			move || LinearWavyProgressIndicator::determinate("upload", "Uploading", progress),
			(240., 10.),
		);
		let (_, grid) = grid(&drawn);
		assert!(
			created(&added).contains(&(grid.across, ValueSource::Free, waving)),
			"a wave at {progress} starts at {waving}"
		);
	}
	// The stop starts where the progress ends, past 236 dp along, and is narrower by as much.
	let (_, drawn) = support::sent(
		|| LinearWavyProgressIndicator::determinate("upload", "Uploading", 0.99),
		(240., 10.),
	);
	let (_, grid) = grid(&drawn);
	let [first, ..] = corners(&grid, 0);
	let Some(&Mark::Stop { x, radius }) = first.last() else {
		panic!("the stop is drawn last: {first:?}");
	};
	assert_near(radius, (4. - (0.99 * 240. + 2. - 236.)) / 2.);
	assert_near(x, 0.99 * 240. + 2. + radius);
}

#[test]
fn the_wave_rises_and_falls_over_500_ms_as_the_progress_crosses_into_and_out_of_its_range() {
	let progress = Rc::new(Cell::new(0.05));
	let mut app = TestApp::new();
	let shown = Rc::clone(&progress);
	support::open(&mut app, move || {
		LinearWavyProgressIndicator::determinate("upload", "Uploading", shown.get())
			.into_any_element()
	});
	let added = support::batch(&mut app);
	let free: Vec<ValueId> = created(&added)
		.into_iter()
		.filter_map(|(value, source, _)| (source == ValueSource::Free).then_some(value))
		.collect();
	let [amplitude] = free[..] else {
		panic!("one value is free: {free:?}");
	};
	let rise = Easing {
		x1: 0.2,
		y1: 0.,
		x2: 0.,
		y2: 1.,
	};
	let fall = Easing {
		x1: 0.3,
		y1: 0.,
		x2: 0.8,
		y2: 0.15,
	};
	for (to, expected) in [
		(0.5, Some((1., rise))),
		(0.6, None),
		(0.97, Some((0., fall))),
	] {
		progress.set(to);
		app.update(App::refresh_windows);
		let animations = support::animations(&support::batch(&mut app));
		let started: Vec<(f32, Easing)> = animations
			.iter()
			.map(|&(value, _, target, timing)| {
				assert_eq!((value, timing.duration), (amplitude, 500.));
				(target, Easing {
					x1: timing.x1,
					y1: timing.y1,
					x2: timing.x2,
					y2: timing.y2,
				})
			})
			.collect();
		assert_eq!(started, expected.as_slice(), "at {to}");
	}
}

#[test]
fn an_indicator_laid_out_from_right_to_left_is_turned_half_a_turn() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		LinearWavyProgressIndicator::determinate("upload", "Uploading", 0.5).into_any_element()
	});
	let turned = |bytes: &[u8]| {
		support::props(bytes)
			.into_values()
			.flatten()
			.any(|prop| prop == Prop::Rotation(180.))
	};
	assert!(!turned(&support::batch(&mut app)));
	app.environment_changed({
		let mut environment = Environment::default();
		environment.layout_direction = LayoutDirection::RightToLeft;
		environment
	});
	assert!(turned(&support::batch(&mut app)));
}

#[test]
fn an_indeterminate_indicator_moves_two_wavy_lines_across_a_track_around_them() {
	let (added, drawn) = support::sent(
		|| LinearWavyProgressIndicator::indeterminate("sync", "Syncing"),
		(240., 10.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 240., 10.);
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
	let (crossing, grid) = grid(&drawn);
	let values = created(&added);
	let looping = |period: f32| ValueSource::Looping {
		period,
		repeat: Repeat::Restart,
	};
	assert!(
		values.contains(&(crossing, looping(1750.), 0.))
			&& values.contains(&(grid.across, SECOND, 0.)),
		"the lines cross in Compose's period and their waves move a wavelength a second: \
		 {values:?}"
	);
	let along: Vec<f32> = grid.along_stops().numbers().collect();
	assert_eq!(
		along.len(),
		36,
		"a drawing every 50 ms of the 1750 ms period"
	);
	assert_eq!(grid.across_stops().numbers().collect::<Vec<_>>(), [0., 1.]);
	let (half, past): (f32, f32) = (10., 240. + 40.);
	let length = (past / half).floor() * half;
	let lines = |marks: &[Mark]| -> Vec<(f32, f32)> {
		marks
			.iter()
			.filter_map(|mark| match *mark {
				Mark::Wave { reach, trim, .. } => {
					assert_eq!(reach, 6., "the waves are at their full height");
					Some((trim.0 * length, trim.1 * length))
				}
				_ => None,
			})
			.collect()
	};
	let tracks = |marks: &[Mark]| -> Vec<(f32, f32)> {
		marks
			.iter()
			.filter_map(|mark| match *mark {
				Mark::Line { color, trim, .. } => {
					assert_eq!(color, SECONDARY_CONTAINER);
					Some((trim.0 * 240., trim.1 * 240.))
				}
				_ => None,
			})
			.collect()
	};
	// At the start of the period both lines are empty, and the track is whole.
	let [start, _, moved, _] = corners(&grid, 0);
	assert_eq!(lines(&start), [(2., 2.), (2., 2.)]);
	assert_eq!(tracks(&start)[0], (2., 238.));
	// At the end of the phase the lines show 20 dp further along the wave, which is moved back.
	assert_eq!(lines(&moved), [(22., 22.), (22., 22.)]);
	for cell in 0..along.len() - 1 {
		let corners = corners(&grid, cell);
		let shape = |marks: &[Mark]| -> Vec<Discriminant<Mark>> {
			marks.iter().map(mem::discriminant).collect()
		};
		assert!(
			corners
				.iter()
				.all(|corner| shape(corner) == shape(&corners[0])),
			"the corners of cell {cell} match, so the host moves between them"
		);
		assert_eq!(lines(&corners[0]).len(), 2, "two lines");
	}
	// At 950 ms the lines' ends are where a straight indicator's are, and the track keeps 8 dp
	// from them.
	let [crossing, ..] = corners(&grid, 19);
	let near = |actual: &[(f32, f32)], expected: &[(f32, f32)]| {
		let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
		assert!(
			actual.len() == expected.len()
				&& actual
					.iter()
					.zip(expected)
					.all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)),
			"{actual:?} is not {expected:?}"
		);
	};
	near(&lines(&crossing), &[(81.5319, 196.7693), (2., 17.3836)]);
	near(&tracks(&crossing), &[(204.7693, 238.), (25.3836, 73.5319)]);
}

#[test]
fn an_indeterminate_indicator_with_no_width_draws_no_track() {
	let (_, drawn) = support::sent(
		|| LinearWavyProgressIndicator::indeterminate("sync", "Syncing"),
		(0., 10.),
	);
	let (_, grid) = grid(&drawn);
	for cell in 0..grid.along_stops().numbers().count() - 1 {
		for corner in corners(&grid, cell) {
			assert!(
				corner.iter().all(|mark| matches!(mark, Mark::Wave { .. })),
				"{corner:?}"
			);
		}
	}
}

#[test]
fn indeterminate_indicators_keep_their_values_through_renders() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.w(px(300.))
			.child(LinearWavyProgressIndicator::indeterminate(
				"sync", "Syncing",
			))
			.into_any_element()
	});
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

#[test]
fn the_app_s_colors_draw_the_indicator_and_its_track() {
	let (_, drawn) = support::sent(
		|| {
			LinearWavyProgressIndicator::determinate("upload", "Uploading", 0.5)
				.color(support::red())
				.track_color(support::blue())
		},
		(240., 10.),
	);
	let (_, grid) = grid(&drawn);
	let [corner, ..] = grid.cells().next().expect("the grid has a cell");
	assert_eq!(support::paints(&corner), [
		support::BLUE,
		support::RED,
		support::RED
	]);
}
