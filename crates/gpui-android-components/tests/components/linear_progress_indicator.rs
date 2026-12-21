//! A linear progress indicator strokes, with Compose's tokens and the theme's colors, its progress
//! from the left over a track the rest of the way to a stop at its end, and tells accessibility
//! services its label and progress. An indeterminate one moves two lines across it, over a track
//! around them, with a value that it keeps through renders, and has no progress.

use gpui::android::{Repeat, TestApp};
use gpui::prelude::*;
use gpui::{App, div, px};
use gpui_android_components::LinearProgressIndicator;
use gpui_android_wire::{
	Batch, Brush, Command, DisplayList, Drawings, Easing, LineCap, Mapping, Op, Prop, Rgba,
	Segment, ValueRange, ValueSource,
};

use crate::support;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
	Bar {
		color: Rgba,
		cap: LineCap,
		from: f32,
		to: f32,
	},
	Stop {
		color: Rgba,
		x: f32,
		radius: f32,
	},
}

fn line(from: f32, to: f32) -> Mark {
	Mark::Bar {
		color: PRIMARY,
		cap: LineCap::Round,
		from,
		to,
	}
}

fn track(from: f32, to: f32) -> Mark {
	Mark::Bar {
		color: SECONDARY_CONTAINER,
		cap: LineCap::Round,
		from,
		to,
	}
}

fn stop(x: f32) -> Mark {
	Mark::Stop {
		color: PRIMARY,
		x,
		radius: 2.,
	}
}

fn drawn(bytes: &[u8]) -> Vec<Mark> {
	let nodes = support::props(bytes);
	let mut lists = nodes.values().flatten().filter_map(|prop| match prop {
		Prop::DisplayList(list) => Some(list),
		_ => None,
	});
	let list = lists.next().expect("a node is a canvas");
	assert!(lists.next().is_none(), "one node is a canvas");
	marks(list)
}

fn drawings(bytes: &[u8]) -> Drawings<'_> {
	let bound = support::bindings(bytes);
	let [(_, binding)] = &bound[..] else {
		panic!("the canvas's drawing is bound: {bound:?}");
	};
	let Mapping::Drawings(drawings) = binding.mapping else {
		panic!("the canvas's drawing is bound: {binding:?}");
	};
	drawings
}

fn marks(list: &DisplayList<'_>) -> Vec<Mark> {
	let middle = list.height() / 2.;
	let marks = list.commands().map(|command| match command {
		Command::Stroke {
			stroke,
			dashes,
			brush: Brush::Solid(color),
			segments,
		} => {
			let style = (stroke.width, stroke.trim_start, stroke.trim_end);
			assert_eq!(
				style,
				(list.height(), 0., 1.),
				"a whole stroke as wide as the canvas is tall"
			);
			assert_eq!(dashes.iter().len(), 0, "a solid stroke");
			let segments: Vec<Segment> = segments.iter().collect();
			let [
				Segment::MoveTo { x: from, y: start },
				Segment::LineTo { x: to, y: end },
			] = segments[..]
			else {
				panic!("a stroke is one straight line: {segments:?}");
			};
			assert_eq!(
				(start, end),
				(middle, middle),
				"a stroke goes along the middle"
			);
			Mark::Bar {
				color,
				cap: stroke.cap,
				from,
				to,
			}
		}
		Command::Fill {
			brush: Brush::Solid(color),
			segments,
			..
		} => {
			let (x, radius) = circle(&segments.iter().collect::<Vec<_>>(), middle);
			Mark::Stop { color, x, radius }
		}
		_ => panic!("the indicator is drawn of solid strokes and fills: {command:?}"),
	});
	marks.collect()
}

fn circle(segments: &[Segment], y: f32) -> (f32, f32) {
	let (mut ends, mut bulges) = (Vec::new(), Vec::new());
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
				bulges.push((
					(from_x + 3. * (control_a_x + control_b_x) + x) / 8.,
					(from_y + 3. * (control_a_y + control_b_y) + y) / 8.,
				));
				ends.push((x, y));
			}
			Segment::Close => {}
			_ => panic!("a circle of curves: {segment:?}"),
		}
	}
	assert_eq!(ends.first(), ends.last(), "the circle ends where it starts");
	let xs = ends.iter().map(|&(x, _)| x);
	let (left, right) = xs.fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), x| {
		(left.min(x), right.max(x))
	});
	let (middle, radius) = (f32::midpoint(left, right), (right - left) / 2.);
	for &(point_x, point_y) in ends.iter().chain(&bulges) {
		let from_middle = (point_x - middle).hypot(point_y - y);
		assert!(
			(from_middle - radius).abs() < 0.01,
			"({point_x}, {point_y}) is not on a circle of radius {radius} around ({middle}, {y})"
		);
	}
	(middle, radius)
}

fn assert_marks(actual: &[Mark], expected: &[Mark]) {
	let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
	let same = actual.len() == expected.len()
		&& actual.iter().zip(expected).all(|pair| match pair {
			(
				&Mark::Bar {
					color,
					cap,
					from,
					to,
				},
				&Mark::Bar {
					color: other_color,
					cap: other_cap,
					from: other_from,
					to: other_to,
				},
			) => {
				(color, cap) == (other_color, other_cap)
					&& near(from, other_from)
					&& near(to, other_to)
			}
			(
				&Mark::Stop { color, x, radius },
				&Mark::Stop {
					color: other_color,
					x: other_x,
					radius: other_radius,
				},
			) => color == other_color && near(x, other_x) && near(radius, other_radius),
			_ => false,
		});
	assert!(same, "drawn {actual:?}, not {expected:?}");
}

#[test]
fn a_determinate_indicator_strokes_its_progress_from_the_left_and_its_track_apart_from_it_to_a_stop()
 {
	let (added, drawn_bytes) = support::sent(
		|| LinearProgressIndicator::determinate("upload", "Uploading", 0.25),
		(240., 4.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 240., 4.);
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
	// Each round cap reaches half the stroke's 4 dp past its end, and is kept inside the indicator,
	// so the 4 dp gap is 8 dp apart.
	assert_marks(&drawn(&drawn_bytes), &[
		track(68., 238.),
		line(2., 60.),
		stop(238.),
	]);
}

#[test]
fn a_progress_past_either_end_is_shown_and_told_as_that_end_and_one_that_is_not_a_number_as_0() {
	let empty = [track(2., 238.), stop(238.)];
	let full = [line(2., 238.), stop(238.)];
	for (progress, shown, marks) in [
		(-0.5, 0., &empty),
		(f32::NEG_INFINITY, 0., &empty),
		(f32::NAN, 0., &empty),
		(1.5, 1., &full),
		(f32::INFINITY, 1., &full),
	] {
		let (added, drawn_bytes) = support::sent(
			move || LinearProgressIndicator::determinate("load", "Loading", progress),
			(240., 4.),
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
		assert_marks(&drawn(&drawn_bytes), marks);
	}
}

#[test]
fn where_no_more_than_a_gap_is_left_the_track_is_left_out() {
	let (_, drawn_bytes) = support::sent(
		|| LinearProgressIndicator::determinate("load", "Loading", 0.98),
		(240., 4.),
	);
	assert_marks(&drawn(&drawn_bytes), &[line(2., 235.2), stop(238.)]);
	// 8 dp of 256 are left, which is the gap with its caps, so the track would go from the end to
	// itself.
	let (_, drawn_bytes) = support::sent(
		|| LinearProgressIndicator::determinate("load", "Loading", 0.968_75).w(px(256.)),
		(256., 4.),
	);
	assert_marks(&drawn(&drawn_bytes), &[line(2., 248.), stop(254.)]);
}

#[test]
fn the_app_s_style_sizes_the_indicator_and_its_strokes_gap_and_stop_go_by_its_size() {
	let butt = |color, from, to| Mark::Bar {
		color,
		cap: LineCap::Butt,
		from,
		to,
	};
	// As in Compose, the gap leaves the caps out where the indicator is taller than wide, which
	// squares its strokes, and the stop is at most 6 dp from the end of the track. A square
	// indicator is not taller than wide, so its caps are round and, kept inside it, fill it.
	for (size, marks) in [
		((400., 8.), vec![
			track(212., 396.),
			line(4., 200.),
			stop(396.),
		]),
		((400., 20.), vec![
			track(224., 390.),
			line(10., 200.),
			stop(392.),
		]),
		((10., 20.), vec![
			butt(SECONDARY_CONTAINER, 9., 10.),
			butt(PRIMARY, 0., 5.),
			stop(2.),
		]),
		((20., 20.), vec![line(10., 10.), stop(12.)]),
	] {
		let (added, drawn_bytes) = support::sent(
			move || {
				LinearProgressIndicator::determinate("load", "Loading", 0.5)
					.w(px(size.0))
					.h(px(size.1))
			},
			size,
		);
		support::assert_sized(&support::indicator(&added), size.0, size.1);
		assert_marks(&drawn(&drawn_bytes), &marks);
	}
}

#[test]
fn an_indeterminate_indicator_is_told_as_a_progress_indicator_with_no_progress() {
	let (added, _) = support::sent(
		|| LinearProgressIndicator::indeterminate("sync", "Syncing"),
		(240., 4.),
	);
	let props = support::indicator(&added);
	support::assert_sized(&props, 240., 4.);
	assert!(props.contains(&Prop::AccessibilityLabel("Syncing")));
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::ValueRange(Some(_)))),
		"{props:?}"
	);
}

#[test]
fn an_indeterminate_indicator_moves_its_lines_across_it_with_a_value_that_loops_every_1750_ms() {
	let (added, drawn_bytes) = support::sent(
		|| LinearProgressIndicator::indeterminate("sync", "Syncing"),
		(240., 4.),
	);
	let created = Batch::parse(&added).expect("the engine writes well-formed batches");
	let looping = created.ops().filter(|op| {
		matches!(op, Op::CreateValue {
			source: ValueSource::Looping {
				period: 1750.,
				repeat: Repeat::Restart,
			},
			..
		})
	});
	assert_eq!(looping.count(), 1, "one value loops every 1750 ms");

	let drawings = drawings(&drawn_bytes);
	assert_eq!(drawings.start(), 0.);
	let linear = Easing {
		x1: 0.,
		y1: 0.,
		x2: 1.,
		y2: 1.,
	};
	// Drawn every 50 ms, and moved straight between.
	let intervals: Vec<_> = drawings.intervals().collect();
	assert_eq!(intervals.len(), 35);
	for (interval, step) in intervals.iter().zip(1_u8..) {
		assert_eq!(interval.easing, linear);
		assert!((interval.end - f32::from(step) / 35.).abs() < 1e-6);
	}

	// The first line starts as a dot at the left, which Compose draws as soon as its head moves:
	// by 0.332 dp in the first 50 ms, along Compose's emphasized accelerate easing.
	let first = &intervals[0];
	assert_marks(&marks(&first.from), &[track(2., 238.), line(2., 2.)]);
	assert_marks(&marks(&first.to), &[track(8.332, 238.), line(2., 2.)]);

	// From 950 ms to 1000 ms, each of the four ends moves, but for the second line's tail, which
	// stays where its round cap is kept inside the indicator: the first line's head is 950 and then
	// all of its 1000 ms across, its
	// tail 700 and 750, and the second line's head 300 and 350 of its 850 ms. The track before the
	// first line leaves, and is drawn at 1000 ms as a dot at the right, under the line.
	let crossing = &intervals[19];
	assert_marks(&marks(&crossing.from), &[
		track(204.7693, 238.),
		line(196.7693, 81.5319),
		track(25.3836, 73.5319),
		line(17.3836, 2.),
	]);
	assert_marks(&marks(&crossing.to), &[
		track(238., 238.),
		line(238., 97.3405),
		track(32.1511, 89.3405),
		line(24.1511, 2.),
	]);

	// The second line's tail is 800 of its 850 ms across, 190.384 dp along, 50 ms before its
	// crossing ends and Compose leaves the line out. Here it ends as a dot at the right instead,
	// under the track.
	let last = &intervals[34];
	assert_marks(&marks(&last.from), &[
		track(238., 238.),
		line(238., 190.384),
		track(2., 182.384),
	]);
	assert_marks(&marks(&last.to), &[
		track(238., 238.),
		line(238., 238.),
		track(2., 238.),
	]);
}

#[test]
fn at_any_size_the_drawings_at_the_ends_of_each_interval_match_and_stay_inside_the_indicator() {
	let kinds = |marks: &[Mark]| -> Vec<(Rgba, Option<LineCap>)> {
		let kind = |mark: &Mark| match *mark {
			Mark::Bar { color, cap, .. } => (color, Some(cap)),
			Mark::Stop { color, .. } => (color, None),
		};
		marks.iter().map(kind).collect()
	};
	for size in [(240., 4.), (400., 20.), (10., 20.)] {
		let (_, drawn_bytes) = support::sent(
			move || {
				LinearProgressIndicator::indeterminate("sync", "Syncing")
					.w(px(size.0))
					.h(px(size.1))
			},
			size,
		);
		for (index, interval) in drawings(&drawn_bytes).intervals().enumerate() {
			let (from, to) = (marks(&interval.from), marks(&interval.to));
			assert_eq!(
				kinds(&from),
				kinds(&to),
				"at {size:?}, the drawings at the ends of interval {index} match, so the host moves \
				 each stroke between them: {from:?} and {to:?}"
			);
			for mark in from.iter().chain(&to) {
				if let Mark::Bar { from, to, .. } = *mark {
					let inside = 0. ..=size.0;
					assert!(
						inside.contains(&from) && inside.contains(&to),
						"at {size:?}, interval {index} strokes from {from} to {to}"
					);
				}
			}
		}
	}
}

#[test]
fn an_indeterminate_indicator_no_wider_than_a_gap_draws_only_its_lines() {
	// 8 dp is the gap with its caps.
	let (_, drawn_bytes) = support::sent(
		|| LinearProgressIndicator::indeterminate("sync", "Syncing").w(px(8.)),
		(8., 4.),
	);
	let mut lines = 0;
	for interval in drawings(&drawn_bytes).intervals() {
		for mark in [marks(&interval.from), marks(&interval.to)].concat() {
			assert!(
				matches!(mark, Mark::Bar { color, .. } if color == PRIMARY),
				"{mark:?}"
			);
			lines += 1;
		}
	}
	assert!(lines > 0, "the lines are drawn");
}

#[test]
fn indeterminate_indicators_with_two_ids_each_keep_a_value_of_their_own_through_renders() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.child(LinearProgressIndicator::indeterminate("sync", "Syncing"))
			.child(LinearProgressIndicator::indeterminate(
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
fn the_app_s_colors_draw_the_indicator_and_its_track() {
	let (_, drawn) = support::sent(
		|| {
			LinearProgressIndicator::determinate("upload", "Uploading", 0.25)
				.color(support::red())
				.track_color(support::blue())
		},
		(240., 4.),
	);
	assert_eq!(support::paints(&support::display_list(&drawn)), [
		support::BLUE,
		support::RED,
		support::RED
	]);
}
