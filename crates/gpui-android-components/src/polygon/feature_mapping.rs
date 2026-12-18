// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/FeatureMapping.kt`.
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

//! Which corners of one polygon a morph takes to which corners of another.

use gpui::Point;

use super::feature::Feature;
use super::float_mapping::{DoubleMapper, IDENTITY, progress_distance, progress_in_range};
use super::point::{DISTANCE_EPSILON, PointExt};
use super::polygon_measure::ProgressableFeature;

/// The map of progress along one outline to progress along another that takes the corners of
/// `features1` to the nearest corners of `features2` that turn the same way.
pub(super) fn feature_mapper(
	features1: &[ProgressableFeature<'_>], features2: &[ProgressableFeature<'_>],
) -> DoubleMapper {
	DoubleMapper::new(&do_mapping(features1, features2))
}

/// The progress of each corner of `features1` that is mapped, and of the corner of
/// `features2` that it is mapped to, in order of the first. Pairs of corners that turn the same
/// way are mapped from the nearest to the farthest, leaving out a pair of which either corner is
/// mapped already, or that would cross a pair that is.
pub(super) fn do_mapping(
	features1: &[ProgressableFeature<'_>], features2: &[ProgressableFeature<'_>],
) -> Vec<(f32, f32)> {
	let mut pairs: Vec<Pair> = features1
		.iter()
		.enumerate()
		.flat_map(|(index1, feature1)| {
			features2
				.iter()
				.enumerate()
				.filter_map(move |(index2, feature2)| {
					Some(Pair {
						distance: feature_dist_squared(feature1.feature, feature2.feature)?,
						index1,
						index2,
					})
				})
		})
		.collect();
	pairs.sort_by(|a, b| a.distance.total_cmp(&b.distance));
	match pairs[..] {
		[] => IDENTITY.to_vec(),
		[Pair { index1, index2, .. }] => {
			let (progress1, progress2) = (features1[index1].progress, features2[index2].progress);
			vec![
				(progress1, progress2),
				((progress1 + 0.5) % 1., (progress2 + 0.5) % 1.),
			]
		}
		_ => {
			let mut helper = MappingHelper {
				mapping: Vec::new(),
				used1: vec![false; features1.len()],
				used2: vec![false; features2.len()],
			};
			for pair in &pairs {
				helper.add_mapping(features1, features2, pair);
			}
			helper.mapping
		}
	}
}

/// The square of the distance between two features, or `None` for corners that turn different
/// ways, which a morph does not map to each other.
pub(super) fn feature_dist_squared(feature1: &Feature, feature2: &Feature) -> Option<f32> {
	match (feature1, feature2) {
		(Feature::Corner { convex: a, .. }, Feature::Corner { convex: b, .. }) if a != b => None,
		_ => Some(
			(representative_point(feature1) - representative_point(feature2)).distance_squared(),
		),
	}
}

/// The point halfway from where a feature starts to where it ends.
fn representative_point(feature: &Feature) -> Point<f32> {
	let cubics = feature.cubics();
	let (first, last) = (
		cubics.first().expect("a feature has a curve"),
		cubics.last().expect("a feature has a curve"),
	);
	(first.anchor0 + last.anchor1) / 2.
}

/// A corner of each outline, by index, and the square of the distance between them.
#[derive(Debug, Clone, Copy)]
struct Pair {
	distance: f32,
	index1: usize,
	index2: usize,
}

/// The mapping as it is built, and which corners of each outline it maps.
struct MappingHelper {
	/// Each mapped pair's progresses along the first and the second outline, in order of the
	/// first.
	mapping: Vec<(f32, f32)>,
	used1: Vec<bool>,
	used2: Vec<bool>,
}

impl MappingHelper {
	fn add_mapping(
		&mut self, features1: &[ProgressableFeature<'_>], features2: &[ProgressableFeature<'_>],
		pair: &Pair,
	) {
		if self.used1[pair.index1] || self.used2[pair.index2] {
			return;
		}
		let (progress1, progress2) = (
			features1[pair.index1].progress,
			features2[pair.index2].progress,
		);
		let insertion = self
			.mapping
			.binary_search_by(|(mapped1, _)| mapped1.total_cmp(&progress1))
			.expect_err("There can't be two features with the same progress");
		let n = self.mapping.len();
		if n >= 1 {
			let (before1, before2) = self.mapping[(insertion + n - 1) % n];
			let (after1, after2) = self.mapping[insertion % n];
			// Features too close to each other make the map unstable.
			if progress_distance(progress1, before1) < DISTANCE_EPSILON
				|| progress_distance(progress1, after1) < DISTANCE_EPSILON
				|| progress_distance(progress2, before2) < DISTANCE_EPSILON
				|| progress_distance(progress2, after2) < DISTANCE_EPSILON
			{
				return;
			}
			if n > 1 && !progress_in_range(progress2, before2, after2) {
				return;
			}
		}
		self.mapping.insert(insertion, (progress1, progress2));
		self.used1[pair.index1] = true;
		self.used2[pair.index2] = true;
	}
}
