// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/FeatureMappingTest.kt`.
//
// Copyright 2024 The Android Open Source Project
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

use super::assert::assert_equalish;
use crate::polygon::feature_mapping::{do_mapping, feature_dist_squared};
use crate::polygon::polygon_measure::MeasuredPolygon;
use crate::{CornerRounding, RoundedPolygon, Rounding};

const ORIGIN: Point<f32> = point(0., 0.);

fn regular(vertex_count: usize, radius: f32) -> RoundedPolygon {
	let rounding = CornerRounding {
		radius,
		smoothing: 0.,
	};
	RoundedPolygon::regular(vertex_count, 1., ORIGIN, Rounding::All(rounding))
}

#[test]
fn feature_mapping_triangles() {
	for distance in verify_mapping(&regular(3, 0.2), &regular(3, 0.)) {
		assert!(distance < 0.1, "{distance}");
	}
}

#[test]
fn feature_mapping_triangle_to_square() {
	// One exact match, of the two vertices at 0 degrees, and two close ones.
	let distances = verify_mapping(&regular(3, 0.), &regular(4, 0.));
	assert_eq!(distances.len(), 3);
	assert_equalish(distances[0], distances[1], "the close ones");
	assert!(distances[0] < 0.3);
	assert!(distances[2] < 1e-6);
}

#[test]
fn feature_mapping_square_to_triangle() {
	// One exact match, of the two vertices at 0 degrees, and two close ones.
	let distances = verify_mapping(&regular(4, 0.), &regular(3, 0.));
	assert_eq!(distances.len(), 3);
	assert_equalish(distances[0], distances[1], "the close ones");
	assert!(distances[0] < 0.3);
	assert!(distances[2] < 1e-6);
}

#[test]
fn feature_mapping_does_not_crash() {
	let checkmark = RoundedPolygon::new(
		&[
			point(400., -304.),
			point(240., -464.),
			point(296., -520.),
			point(400., -416.),
			point(664., -680.),
			point(720., -624.),
			point(400., -304.),
		],
		Rounding::All(CornerRounding::UNROUNDED),
		None,
	)
	.normalized();
	let rounding = CornerRounding {
		radius: 0.15,
		smoothing: 0.,
	};
	let very_sunny = RoundedPolygon::star(8, 1., 0.65, ORIGIN, rounding, rounding).normalized();
	let distances = verify_mapping(&checkmark, &very_sunny);
	// Most of the checkmark's vertices map to a corner of the other shape, and are near it.
	assert!(distances.len() >= 6, "{distances:?}");
	assert!(distances[0] < 0.15, "{distances:?}");
}

/// The square of the distance between each pair of corners that the mapping of `p1`'s corners to
/// `p2`'s maps, from the farthest to the nearest.
fn verify_mapping(p1: &RoundedPolygon, p2: &RoundedPolygon) -> Vec<f32> {
	let f1 = MeasuredPolygon::measure(p1).features;
	let f2 = MeasuredPolygon::measure(p2).features;
	let mut distances: Vec<f32> = do_mapping(&f1, &f2)
		.into_iter()
		.map(|(progress1, progress2)| {
			let feature1 = f1
				.iter()
				.find(|feature| feature.progress.total_cmp(&progress1).is_eq())
				.expect("a mapping is from a corner's progress");
			let feature2 = f2
				.iter()
				.find(|feature| feature.progress.total_cmp(&progress2).is_eq())
				.expect("a mapping is to a corner's progress");
			feature_dist_squared(feature1.feature, feature2.feature)
				.expect("mapped corners turn the same way")
		})
		.collect();
	distances.sort_by(|a, b| b.total_cmp(a));
	distances
}
