// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/ShapesTest.kt`.
//
// Copyright 2022 The Android Open Source Project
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

use gpui::{Point, point};

use super::assert::assert_in_bounds;
use crate::polygon::cubic::Cubic;
use crate::polygon::point::PointExt;
use crate::{CornerRounding, RoundedPolygon};

const ZERO: Point<f32> = point(0., 0.);
const EPSILON: f32 = 0.01;
const UNROUNDED: CornerRounding = CornerRounding::UNROUNDED;

fn assert_point_on_radii(point: Point<f32>, radius1: f32, radius2: f32, center: Point<f32>) {
	let dist = (point - center).distance();
	assert!(
		(radius1 - dist).abs() <= EPSILON || (radius2 - dist).abs() <= EPSILON,
		"{point:?} is {dist} from {center:?}, not {radius1} or {radius2}"
	);
}

fn assert_cubic_on_radii(cubic: &Cubic, radius1: f32, radius2: f32, center: Point<f32>) {
	assert_point_on_radii(cubic.anchor0, radius1, radius2, center);
	assert_point_on_radii(cubic.anchor1, radius1, radius2, center);
}

fn assert_circular_cubic(cubic: &Cubic, radius: f32, center: Point<f32>) {
	let mut t = 0_f32;
	while t <= 1. {
		let distance_to_point = (cubic.point_on_curve(t) - center).distance();
		assert!(
			(radius - distance_to_point).abs() <= EPSILON,
			"the point at {t} of {cubic:?} is {distance_to_point} from {center:?}, not {radius}"
		);
		t += 0.1;
	}
}

fn assert_circle_shape(shape: &[Cubic], radius: f32, center: Point<f32>) {
	for cubic in shape {
		assert_circular_cubic(cubic, radius, center);
	}
}

#[test]
#[should_panic(expected = "Circle must have at least three vertices")]
fn circle_throws_for_two_vertices() {
	let _ = RoundedPolygon::circle(2, 1., ZERO);
}

#[test]
fn circle_test() {
	let circle = RoundedPolygon::circle(8, 1., ZERO);
	assert_circle_shape(&circle.cubics, 1., ZERO);

	let simple_circle = RoundedPolygon::circle(3, 1., ZERO);
	assert_circle_shape(&simple_circle.cubics, 1., ZERO);

	let complex_circle = RoundedPolygon::circle(20, 1., ZERO);
	assert_circle_shape(&complex_circle.cubics, 1., ZERO);

	let big_circle = RoundedPolygon::circle(8, 3., ZERO);
	assert_circle_shape(&big_circle.cubics, 3., ZERO);

	let center = point(1., 2.);
	let offset_circle = RoundedPolygon::circle(8, 1., center);
	assert_circle_shape(&offset_circle.cubics, 1., center);
}

/// Stars are complicated. For the unrounded version, we can check whether the vertices are the
/// right distance from the center. For the rounded versions, just check that the shape is within
/// the appropriate bounds.
#[test]
fn star_test() {
	let star = RoundedPolygon::star(4, 1., 0.5, ZERO, UNROUNDED, UNROUNDED);
	for cubic in &star.cubics {
		assert_cubic_on_radii(cubic, 1., 0.5, ZERO);
	}

	let center = point(1., 2.);
	let star = RoundedPolygon::star(4, 1., 0.5, center, UNROUNDED, UNROUNDED);
	for cubic in &star.cubics {
		assert_cubic_on_radii(cubic, 1., 0.5, center);
	}

	let star = RoundedPolygon::star(4, 4., 2., ZERO, UNROUNDED, UNROUNDED);
	for cubic in &star.cubics {
		assert_cubic_on_radii(cubic, 4., 2., ZERO);
	}
}

#[test]
fn rounded_star_test() {
	let rounding = CornerRounding {
		radius: 0.1,
		smoothing: 0.,
	};
	let inner_rounding = CornerRounding {
		radius: 0.2,
		smoothing: 0.,
	};
	let min = point(-1., -1.);
	let max = point(1., 1.);

	let star = RoundedPolygon::star(4, 1., 0.5, ZERO, rounding, rounding);
	assert_in_bounds(&star.cubics, min, max);

	let star = RoundedPolygon::star(4, 1., 0.5, ZERO, UNROUNDED, inner_rounding);
	assert_in_bounds(&star.cubics, min, max);

	let star = RoundedPolygon::star(4, 1., 0.5, ZERO, rounding, inner_rounding);
	assert_in_bounds(&star.cubics, min, max);
}
