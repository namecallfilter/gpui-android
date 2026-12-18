// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Point.kt` and `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Utils.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! The vector math of outlines, on `gpui`'s points.

use gpui::{Point, point};

/// Distances shorter than this are taken as none.
pub(super) const DISTANCE_EPSILON: f32 = 1e-4;

pub(super) trait PointExt {
	fn distance(self) -> f32;
	fn distance_squared(self) -> f32;
	fn dot(self, other: Self) -> f32;
	/// The vector of length 1 in the same direction.
	///
	/// # Panics
	///
	/// Panics if the vector has no length.
	fn direction(self) -> Self;
	fn rotate90(self) -> Self;
	fn interpolate(self, stop: Self, fraction: f32) -> Self;
}

impl PointExt for Point<f32> {
	fn distance(self) -> f32 {
		self.distance_squared().sqrt()
	}

	fn distance_squared(self) -> f32 {
		self.x * self.x + self.y * self.y
	}

	fn dot(self, other: Self) -> f32 {
		self.x * other.x + self.y * other.y
	}

	fn direction(self) -> Self {
		let distance = self.distance();
		assert!(
			distance > 0.,
			"Can't get the direction of a 0-length vector"
		);
		self / distance
	}

	fn rotate90(self) -> Self {
		point(-self.y, self.x)
	}

	fn interpolate(self, stop: Self, fraction: f32) -> Self {
		point(
			interpolate(self.x, stop.x, fraction),
			interpolate(self.y, stop.y, fraction),
		)
	}
}

pub(super) fn interpolate(start: f32, stop: f32, fraction: f32) -> f32 {
	(1. - fraction) * start + fraction * stop
}

pub(super) fn radial_to_cartesian(radius: f32, angle: f32) -> Point<f32> {
	point(angle.cos(), angle.sin()) * radius
}

#[expect(
	clippy::cast_precision_loss,
	reason = "a polygon has far fewer than 2^24 vertices, which an `f32` holds exactly"
)]
pub(super) fn float(n: usize) -> f32 {
	n as f32
}

/// Angles closer than this, in radians, are taken as the same.
pub(super) const ANGLE_EPSILON: f32 = 1e-6;

/// Whether the outline from `previous` through `current` to `next` turns from the x axis towards
/// the y axis at `current`, as it does at each corner of a convex polygon whose vertices go that
/// way. A turn across a side of no length is not convex.
pub(super) fn convex(previous: Point<f32>, current: Point<f32>, next: Point<f32>) -> bool {
	let (before, after) = (current - previous, next - current);
	before.x * after.y - before.y * after.x > 0.
}

pub(super) fn positive_modulo(num: f32, modulus: f32) -> f32 {
	(num % modulus + modulus) % modulus
}
