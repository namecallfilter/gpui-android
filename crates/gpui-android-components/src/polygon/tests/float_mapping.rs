// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/FloatMappingTest.kt`.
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

use super::assert::assert_equalish;
use crate::polygon::float_mapping::{DoubleMapper, IDENTITY};
use crate::polygon::point::float;

#[test]
fn identity_mapping_test() {
	validate_mapping(&DoubleMapper::new(&IDENTITY), |x| x);
}

#[test]
fn simple_mapping_test() {
	// Maps the first half of the source to the first quarter of the target.
	validate_mapping(&DoubleMapper::new(&[(0., 0.), (0.5, 0.25)]), |x| {
		if x < 0.5 { x / 2. } else { (3. * x - 1.) / 2. }
	});
}

#[test]
fn target_wraps_test() {
	validate_mapping(&DoubleMapper::new(&[(0., 0.5), (0.1, 0.6)]), |x| {
		(x + 0.5) % 1.
	});
}

#[test]
fn source_wraps_test() {
	validate_mapping(&DoubleMapper::new(&[(0.5, 0.), (0.1, 0.6)]), |x| {
		(x + 0.5) % 1.
	});
}

#[test]
fn both_wrap_test() {
	validate_mapping(
		&DoubleMapper::new(&[(0.5, 0.5), (0.75, 0.75), (0.1, 0.1), (0.49, 0.49)]),
		|x| x,
	);
}

#[test]
fn multiple_point_test() {
	validate_mapping(
		&DoubleMapper::new(&[(0.4, 0.2), (0.5, 0.22), (0., 0.8)]),
		|x| {
			if x < 0.4 {
				(0.8 + x) % 1.
			} else if x < 0.5 {
				0.2 + (x - 0.4) / 5.
			} else {
				// A change of 0.5 in the source is one of 0.58 in the target.
				0.22 + (x - 0.5) * 1.16
			}
		},
	);
}

#[test]
#[should_panic(expected = "FloatMapping - Progress wraps more than once")]
fn target_double_wrap_throws() {
	let _ = DoubleMapper::new(&[(0., 0.), (0.3, 0.6), (0.6, 0.3), (0.9, 0.9)]);
}

#[test]
#[should_panic(expected = "FloatMapping - Progress wraps more than once")]
fn source_double_wrap_throws() {
	let _ = DoubleMapper::new(&[(0., 0.), (0.6, 0.3), (0.3, 0.6), (0.9, 0.9)]);
}

fn validate_mapping(mapper: &DoubleMapper, expected_function: impl Fn(f32) -> f32) {
	for i in 0..10_000 {
		let source = float(i) / 10_000.;
		let target = expected_function(source);
		assert_equalish(target, mapper.map(source), &format!("map of {source}"));
		assert_equalish(
			source,
			mapper.map_back(target),
			&format!("map back of {target}"),
		);
	}
}
