// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/TestUtils.kt`.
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

//! Assertions that points and curves are about where they should be.

use gpui::{Bounds, Point, point};

use crate::polygon::cubic::Cubic;

const EPSILON: f32 = 1e-4;

pub(super) fn points(cubic: &Cubic) -> [Point<f32>; 4] {
	[cubic.anchor0, cubic.control0, cubic.control1, cubic.anchor1]
}

pub(super) fn edges(bounds: Bounds<f32>) -> [f32; 4] {
	[bounds.left(), bounds.top(), bounds.right(), bounds.bottom()]
}

pub(super) fn points_equalish(a: Point<f32>, b: Point<f32>) -> bool {
	(a.x - b.x).abs() < EPSILON && (a.y - b.y).abs() < EPSILON
}

pub(super) fn cubics_equalish(a: &Cubic, b: &Cubic) -> bool {
	points(a)
		.into_iter()
		.zip(points(b))
		.all(|(a, b)| points_equalish(a, b))
}

pub(super) fn assert_points_equalish(expected: Point<f32>, actual: Point<f32>) {
	assert!(
		points_equalish(expected, actual),
		"{expected:?} vs. {actual:?}"
	);
}

pub(super) fn assert_cubics_equalish(expected: &Cubic, actual: &Cubic) {
	for (expected, actual) in points(expected).into_iter().zip(points(actual)) {
		assert_points_equalish(expected, actual);
	}
}

pub(super) fn assert_cubic_lists_equalish(expected: &[Cubic], actual: &[Cubic]) {
	assert_eq!(expected.len(), actual.len());
	for (expected, actual) in expected.iter().zip(actual) {
		assert_cubics_equalish(expected, actual);
	}
}

pub(super) fn assert_equalish(expected: f32, actual: f32, message: &str) {
	assert!(
		(expected - actual).abs() <= EPSILON,
		"expected {expected}, got {actual}: {message}"
	);
}

pub(super) fn assert_in_bounds(shape: &[Cubic], min: Point<f32>, max: Point<f32>) {
	for actual in shape.iter().flat_map(points) {
		assert!(
			actual.x >= min.x - EPSILON && actual.y >= min.y - EPSILON,
			"{actual:?} is not past {min:?}"
		);
		assert!(
			actual.x <= max.x + EPSILON && actual.y <= max.y + EPSILON,
			"{actual:?} is not before {max:?}"
		);
	}
}

pub(super) fn identity_transform() -> impl Fn(Point<f32>) -> Point<f32> {
	|p| p
}

pub(super) fn scale_transform(sx: f32, sy: f32) -> impl Fn(Point<f32>) -> Point<f32> {
	move |p| point(p.x * sx, p.y * sy)
}

pub(super) fn translate_transform(dx: f32, dy: f32) -> impl Fn(Point<f32>) -> Point<f32> {
	move |p| point(p.x + dx, p.y + dy)
}
