// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/FloatMapping.kt`.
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

//! Maps of progress along one outline to progress along another.

use super::point::{DISTANCE_EPSILON, positive_modulo};

/// The mappings of a map of each progress to itself: two progresses, as far apart as can be to
/// keep the error of floats least.
pub(super) const IDENTITY: [(f32, f32); 2] = [(0., 0.), (0.5, 0.5)];

/// A map of progress along one outline, the source, to progress along another, the target, and
/// back, from progresses that it takes to each other, linear between them and wrapping around
/// from 1 to 0. From 0 to 0 and from 0.5 to 0.25, it takes `x` to `x / 2` up to 0.5, and to
/// `x * 1.5 - 0.5` from there.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DoubleMapper {
	source: Vec<f32>,
	target: Vec<f32>,
}

impl DoubleMapper {
	/// The map of `mappings`, each a progress along the source and the one along the target that
	/// it maps to.
	///
	/// # Panics
	///
	/// Panics unless the progresses along each outline are each at least 0 and under 1, and go up
	/// from one to the next, around from the last to the first, but for one wrap from 1 to 0, by
	/// more than `DISTANCE_EPSILON`.
	pub(super) fn new(mappings: &[(f32, f32)]) -> Self {
		let (source, target): (Vec<f32>, Vec<f32>) = mappings.iter().copied().unzip();
		validate_progress(&source);
		validate_progress(&target);
		Self { source, target }
	}

	/// The progress along the target that `x`, along the source, maps to.
	pub(super) fn map(&self, x: f32) -> f32 {
		linear_map(&self.source, &self.target, x)
	}

	/// The progress along the source that maps to `x`, along the target.
	pub(super) fn map_back(&self, x: f32) -> f32 {
		linear_map(&self.target, &self.source, x)
	}
}

/// Whether `progress` is from `from` to `to`, going forward along an outline, where progress
/// wraps around from 1 to 0: from 0.7 to 0.2 takes in 0.8 and 0.1, but not 0.5.
pub(super) fn progress_in_range(progress: f32, from: f32, to: f32) -> bool {
	if to >= from {
		(from..=to).contains(&progress)
	} else {
		progress >= from || progress <= to
	}
}

/// How far apart two progresses are, the shorter way around: 0.01 for 0.99 and 0.
pub(super) fn progress_distance(p1: f32, p2: f32) -> f32 {
	let distance = (p1 - p2).abs();
	distance.min(1. - distance)
}

/// The value at `x` of the map that takes each of `x_values` to the one of `y_values` at its
/// index, linear between them.
fn linear_map(x_values: &[f32], y_values: &[f32], x: f32) -> f32 {
	assert!((0. ..=1.).contains(&x), "Invalid progress: {x}");
	let n = x_values.len();
	let start = (0..n)
		.find(|&i| progress_in_range(x, x_values[i], x_values[(i + 1) % n]))
		.expect(
			"the values go around once, so that one of the spans between them holds any progress",
		);
	let end = (start + 1) % n;
	let size_x = positive_modulo(x_values[end] - x_values[start], 1.);
	let size_y = positive_modulo(y_values[end] - y_values[start], 1.);
	let position = if size_x < 0.001 {
		0.5
	} else {
		positive_modulo(x - x_values[start], 1.) / size_x
	};
	positive_modulo(y_values[start] + size_y * position, 1.)
}

fn validate_progress(progresses: &[f32]) {
	let mut previous = *progresses.last().expect("a map has progresses");
	let mut wrapped = false;
	for &progress in progresses {
		assert!(
			(0. ..1.).contains(&progress),
			"FloatMapping - Progress outside of range: {progresses:?}"
		);
		assert!(
			progress_distance(progress, previous) > DISTANCE_EPSILON,
			"FloatMapping - Progress repeats a value: {progresses:?}"
		);
		if progress < previous {
			assert!(
				!wrapped,
				"FloatMapping - Progress wraps more than once: {progresses:?}"
			);
			wrapped = true;
		}
		previous = progress;
	}
}
