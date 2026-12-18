// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/PolygonMeasure.kt`
// and `FeatureMapping.kt`.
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

//! Progress along a polygon's outline, measured by length.

use std::iter;

use super::cubic::Cubic;
use super::feature::Feature;
use super::point::{DISTANCE_EPSILON, PointExt, float, positive_modulo};
use super::rounded_polygon::RoundedPolygon;

/// The number of straight segments that a curve is measured along: the fewest that measure a
/// circular arc to within 1.5% of its length.
const SEGMENTS: usize = 3;

/// A polygon's outline as curves, each with the progress along the outline, from 0 to 1, where
/// it starts and ends, and its corners, each with the progress at its middle.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MeasuredPolygon<'a> {
	/// The curves, in order around the outline, with none of no length.
	pub(super) cubics: Vec<MeasuredCubic>,
	pub(super) features: Vec<ProgressableFeature<'a>>,
}

/// A curve of an outline, and the progress along the outline where it starts and ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MeasuredCubic {
	pub(super) cubic: Cubic,
	pub(super) start_outline_progress: f32,
	pub(super) end_outline_progress: f32,
	measured_size: f32,
}

/// A corner of an outline, and the progress along the outline at its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ProgressableFeature<'a> {
	pub(super) progress: f32,
	pub(super) feature: &'a Feature,
}

impl<'a> MeasuredPolygon<'a> {
	pub(super) fn measure(polygon: &'a RoundedPolygon) -> Self {
		let mut cubics = Vec::new();
		// Each corner, and the index of the curve at its middle.
		let mut corners: Vec<(&Feature, usize)> = Vec::new();
		for feature in &polygon.features {
			let feature_cubics = feature.cubics();
			for (index, cubic) in feature_cubics.iter().enumerate() {
				if matches!(feature, Feature::Corner { .. }) && index == feature_cubics.len() / 2 {
					corners.push((feature, cubics.len()));
				}
				cubics.push(*cubic);
			}
		}
		let measures: Vec<f32> = iter::once(0.)
			.chain(cubics.iter().scan(0., |measure, cubic| {
				*measure += measure_cubic(cubic);
				Some(*measure)
			}))
			.collect();
		let total = *measures.last().expect("the measures start at 0");
		let outline_progress: Vec<f32> = measures.iter().map(|measure| measure / total).collect();
		let features = corners
			.into_iter()
			.map(|(feature, index)| ProgressableFeature {
				progress: positive_modulo(
					f32::midpoint(outline_progress[index], outline_progress[index + 1]),
					1.,
				),
				feature,
			})
			.collect();
		Self {
			cubics: measured_cubics(&cubics, &outline_progress),
			features,
		}
	}

	/// The curves of the same outline starting at `cutting_point`, where the curve across it is
	/// cut, with each progress moved back by it. Cut at 0.4, curves from 0 to 0.2, 0.2 to 0.5 and
	/// 0.5 to 1 become curves from 0 to 0.1, 0.1 to 0.6, 0.6 to 0.8 and 0.8 to 1.
	pub(super) fn cut_and_shift(self, cutting_point: f32) -> Vec<MeasuredCubic> {
		assert!(
			(0. ..=1.).contains(&cutting_point),
			"Cutting point is expected to be between 0 and 1"
		);
		if cutting_point < DISTANCE_EPSILON {
			return self.cubics;
		}
		let n = self.cubics.len();
		let target_index = self
			.cubics
			.iter()
			.position(|cubic| {
				(cubic.start_outline_progress..=cubic.end_outline_progress).contains(&cutting_point)
			})
			.expect("the curves go from 0 to 1");
		let (before, after) = self.cubics[target_index].cut_at_progress(cutting_point);
		let cubics: Vec<Cubic> = iter::once(after.cubic)
			.chain((1..n).map(|i| self.cubics[(i + target_index) % n].cubic))
			.chain(iter::once(before.cubic))
			.collect();
		let outline_progress: Vec<f32> = iter::once(0.)
			.chain((1..=n).map(|index| {
				let cubic = &self.cubics[(target_index + index - 1) % n];
				positive_modulo(cubic.end_outline_progress - cutting_point, 1.)
			}))
			.chain(iter::once(1.))
			.collect();
		measured_cubics(&cubics, &outline_progress)
	}
}

impl MeasuredCubic {
	fn new(cubic: Cubic, start_outline_progress: f32, end_outline_progress: f32) -> Self {
		assert!(
			end_outline_progress >= start_outline_progress,
			"endOutlineProgress is expected to be equal or greater than startOutlineProgress"
		);
		Self {
			cubic,
			start_outline_progress,
			end_outline_progress,
			measured_size: measure_cubic(&cubic),
		}
	}

	pub(super) fn cut_at_progress(&self, cut_outline_progress: f32) -> (Self, Self) {
		// The error of floats can put the cut just outside the curve.
		let cut =
			cut_outline_progress.clamp(self.start_outline_progress, self.end_outline_progress);
		let relative_progress = (cut - self.start_outline_progress)
			/ (self.end_outline_progress - self.start_outline_progress);
		let t = find_cubic_cut_point(&self.cubic, relative_progress * self.measured_size);
		assert!(
			(0. ..=1.).contains(&t),
			"Cubic cut point is expected to be between 0 and 1"
		);
		let (first, second) = self.cubic.split(t);
		(
			Self::new(first, self.start_outline_progress, cut),
			Self::new(second, cut, self.end_outline_progress),
		)
	}
}

pub(super) fn measure_cubic(cubic: &Cubic) -> f32 {
	closest_progress_to(cubic, f32::INFINITY).1
}

fn find_cubic_cut_point(cubic: &Cubic, measure: f32) -> f32 {
	closest_progress_to(cubic, measure).0
}

fn closest_progress_to(cubic: &Cubic, threshold: f32) -> (f32, f32) {
	let mut total = 0.;
	let mut remainder = threshold;
	let mut previous = cubic.anchor0;
	for i in 1..=SEGMENTS {
		let progress = float(i) / float(SEGMENTS);
		let point = cubic.point_on_curve(progress);
		let segment = (point - previous).distance();
		if segment >= remainder {
			return (
				progress - (1. - remainder / segment) / float(SEGMENTS),
				threshold,
			);
		}
		remainder -= segment;
		total += segment;
		previous = point;
	}
	(1., total)
}

/// The curves of the outline of `cubics`, but for those of no length, where `outline_progress`
/// holds 0, then the progress where each curve ends, the last of which is 1.
fn measured_cubics(cubics: &[Cubic], outline_progress: &[f32]) -> Vec<MeasuredCubic> {
	let mut measured: Vec<MeasuredCubic> = Vec::new();
	let mut start = 0.;
	for (index, cubic) in cubics.iter().enumerate() {
		let end = outline_progress[index + 1];
		if end - outline_progress[index] > DISTANCE_EPSILON {
			measured.push(MeasuredCubic::new(*cubic, start, end));
			start = end;
		}
	}
	// The curves of no length left out may have been the last.
	measured
		.last_mut()
		.expect("a morph's polygons have outlines of some length")
		.end_outline_progress = 1.;
	measured
}
