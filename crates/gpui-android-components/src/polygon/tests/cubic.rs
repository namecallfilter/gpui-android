// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/CubicTest.kt`.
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

use super::assert::{
	assert_cubics_equalish, assert_points_equalish, identity_transform, points, scale_transform,
	translate_transform,
};
use crate::polygon::cubic::Cubic;

const ZERO: Point<f32> = point(0., 0.);
const P0: Point<f32> = point(1., 0.);
const P1: Point<f32> = point(1., 0.5);
const P2: Point<f32> = point(0.5, 1.);
const P3: Point<f32> = point(0., 1.);
const CUBIC: Cubic = Cubic {
	anchor0: P0,
	control0: P1,
	control1: P2,
	anchor1: P3,
};

#[test]
fn circular_arc_test() {
	let arc_cubic = Cubic::circular_arc(ZERO, P0, P3);
	assert_eq!(P0, arc_cubic.anchor0);
	assert_eq!(P3, arc_cubic.anchor1);
}

#[test]
fn reverse_test() {
	let reverse_cubic = CUBIC.reverse();
	assert_eq!(P3, reverse_cubic.anchor0);
	assert_eq!(P2, reverse_cubic.control0);
	assert_eq!(P1, reverse_cubic.control1);
	assert_eq!(P0, reverse_cubic.anchor1);
}

fn assert_between(end0: Point<f32>, end1: Point<f32>, actual: Point<f32>) {
	let min = end0.min(&end1);
	let max = end0.max(&end1);
	assert!(min.x <= actual.x);
	assert!(min.y <= actual.y);
	assert!(max.x >= actual.x);
	assert!(max.y >= actual.y);
}

#[test]
fn straight_line_test() {
	let line_cubic = Cubic::straight_line(P0, P3);
	assert_eq!(P0, line_cubic.anchor0);
	assert_eq!(P3, line_cubic.anchor1);
	assert_between(P0, P3, line_cubic.control0);
	assert_between(P0, P3, line_cubic.control1);
}

#[test]
fn split_test() {
	let (split0, split1) = CUBIC.split(0.5);
	assert_eq!(CUBIC.anchor0, split0.anchor0);
	assert_eq!(CUBIC.anchor1, split1.anchor1);
	assert_between(CUBIC.anchor0, CUBIC.anchor1, split0.anchor1);
	assert_between(CUBIC.anchor0, CUBIC.anchor1, split1.anchor0);
}

#[test]
fn point_on_curve_test() {
	let halfway = CUBIC.point_on_curve(0.5);
	assert_between(CUBIC.anchor0, CUBIC.anchor1, halfway);
	let straight_line_cubic = Cubic::straight_line(P0, P3);
	let halfway = straight_line_cubic.point_on_curve(0.5);
	let computed_halfway = point(P0.x + 0.5 * (P3.x - P0.x), P0.y + 0.5 * (P3.y - P0.y));
	assert_points_equalish(computed_halfway, halfway);
}

#[test]
fn transform_test() {
	let transformed_cubic = CUBIC.transformed(&identity_transform());
	assert_cubics_equalish(&CUBIC, &transformed_cubic);

	let transformed_cubic = CUBIC.transformed(&scale_transform(3., 3.));
	let [anchor0, control0, control1, anchor1] = points(&CUBIC).map(|p| p * 3.);
	let tripled = Cubic {
		anchor0,
		control0,
		control1,
		anchor1,
	};
	assert_cubics_equalish(&tripled, &transformed_cubic);

	let translation_vector = point(200., 300.);
	let transformed_cubic = CUBIC.transformed(&translate_transform(200., 300.));
	for (original, transformed) in points(&CUBIC).into_iter().zip(points(&transformed_cubic)) {
		assert_points_equalish(original + translation_vector, transformed);
	}
}

#[test]
fn empty_cubic_has_zero_length() {
	assert!(Cubic::empty(point(10., 10.)).zero_length());
}
