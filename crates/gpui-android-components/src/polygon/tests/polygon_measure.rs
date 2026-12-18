// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/PolygonMeasureTest.kt`.
//
// Copyright 2023 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::f64::consts::PI;

use gpui::{Point, point};

use super::assert::assert_equalish;
use crate::polygon::point::float;
use crate::polygon::polygon_measure::{MeasuredPolygon, measure_cubic};
use crate::{CornerRounding, RoundedPolygon, Rounding};

const ORIGIN: Point<f32> = point(0., 0.);

fn rounded(radius: f32) -> CornerRounding {
	CornerRounding {
		radius,
		smoothing: 0.,
	}
}

#[test]
fn measure_sharp_triangle() {
	regular_polygon_measure(3);
}

#[test]
fn measure_sharp_pentagon() {
	regular_polygon_measure(5);
}

#[test]
fn measure_sharp_octagon() {
	regular_polygon_measure(8);
}

#[test]
fn measure_sharp_dodecagon() {
	regular_polygon_measure(12);
}

#[test]
fn measure_sharp_icosagon() {
	regular_polygon_measure(20);
}

#[test]
fn measure_slightly_rounded_hexagon() {
	irregular_polygon_measure(&RoundedPolygon::regular(
		6,
		1.,
		ORIGIN,
		Rounding::All(rounded(0.15)),
	));
}

#[test]
fn measure_medium_rounded_hexagon() {
	irregular_polygon_measure(&RoundedPolygon::regular(
		6,
		1.,
		ORIGIN,
		Rounding::All(rounded(0.5)),
	));
}

#[test]
fn measure_maximum_rounded_hexagon() {
	irregular_polygon_measure(&RoundedPolygon::regular(
		6,
		1.,
		ORIGIN,
		Rounding::All(rounded(1.)),
	));
}

#[test]
fn measure_circle() {
	// As the measure takes arcs for straight segments, this checks that it takes enough of them to
	// measure the arcs to within 1.5% of their length.
	let polygon = RoundedPolygon::circle(4, 1., ORIGIN);
	let actual_length: f64 = polygon
		.cubics
		.iter()
		.map(|cubic| f64::from(measure_cubic(cubic)))
		.sum();
	let expected_length = 2. * PI;
	assert!(
		(expected_length - actual_length).abs() <= 0.015 * expected_length,
		"{actual_length} vs. {expected_length}"
	);
}

#[test]
fn irregular_triangle_angle_measure() {
	let rounding = CornerRounding {
		radius: 0.2,
		smoothing: 0.5,
	};
	irregular_polygon_measure(&RoundedPolygon::new(
		&[
			point(0., -1.),
			point(1., 1.),
			point(0., 0.5),
			point(-1., 1.),
		],
		Rounding::PerVertex(&[rounding, rounding, rounded(0.4), rounding]),
		None,
	));
}

#[test]
fn quarter_angle_measure() {
	let unrounded = CornerRounding::UNROUNDED;
	irregular_polygon_measure(&RoundedPolygon::new(
		&[
			point(-1., -1.),
			point(1., -1.),
			point(1., 1.),
			point(-1., 1.),
		],
		Rounding::PerVertex(&[
			unrounded,
			unrounded,
			CornerRounding {
				radius: 0.5,
				smoothing: 0.5,
			},
			unrounded,
		]),
		None,
	));
}

#[test]
fn hour_glass_measure() {
	// Diagonal sides lie at 0 degrees from the center, which angle-based measuring would skip.
	let unit = 1_f32;
	let polygon = RoundedPolygon::new(
		&[
			// The lower glass.
			point(0., 0.),
			point(unit, unit),
			point(-unit, unit),
			// The upper glass.
			point(0., 0.),
			point(-unit, -unit),
			point(unit, -unit),
		],
		Rounding::All(CornerRounding::UNROUNDED),
		None,
	);
	let diagonal = (unit * unit + unit * unit).sqrt();
	let horizontal = 2. * unit;
	let total = 4. * diagonal + 2. * horizontal;
	let progresses = [
		diagonal / total,
		horizontal / total,
		diagonal / total,
		diagonal / total,
		horizontal / total,
		diagonal / total,
	];
	let measured_polygon = irregular_polygon_measure(&polygon);
	assert_eq!(measured_polygon.cubics.len(), progresses.len());
	for (expected, cubic) in progresses.into_iter().zip(&measured_polygon.cubics) {
		assert_equalish(
			expected,
			cubic.end_outline_progress - cubic.start_outline_progress,
			"progress of a side",
		);
	}
}

fn regular_polygon_measure(sides: usize) {
	let polygon =
		RoundedPolygon::regular(sides, 1., ORIGIN, Rounding::All(CornerRounding::UNROUNDED));
	let measured_polygon = irregular_polygon_measure(&polygon);
	assert_eq!(measured_polygon.cubics.len(), sides);
	for (index, cubic) in measured_polygon.cubics.iter().enumerate() {
		assert_equalish(
			float(index) / float(sides),
			cubic.start_outline_progress,
			"start of a side",
		);
	}
}

/// Checks that `polygon`'s outline is measured from 0 to 1, each curve starting where the one before
/// it ends, and its corners at progresses from 0 up to 1, and returns it measured.
fn irregular_polygon_measure(polygon: &RoundedPolygon) -> MeasuredPolygon<'_> {
	let measured_polygon = MeasuredPolygon::measure(polygon);
	let cubics = &measured_polygon.cubics;
	let (first, last) = (
		cubics.first().expect("an outline has curves"),
		cubics.last().expect("an outline has curves"),
	);
	assert_eq!(first.start_outline_progress, 0.);
	assert_eq!(last.end_outline_progress, 1.);
	for pair in cubics.windows(2) {
		assert_eq!(
			pair[0].end_outline_progress, pair[1].start_outline_progress,
			"{pair:?}"
		);
	}
	for cubic in cubics {
		assert!(cubic.end_outline_progress >= cubic.start_outline_progress);
	}
	for (index, feature) in measured_polygon.features.iter().enumerate() {
		assert!(
			(0. ..1.).contains(&feature.progress),
			"Feature #{index} has invalid progress: {}",
			feature.progress
		);
	}
	measured_polygon
}
