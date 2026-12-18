// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Morph.kt`.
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

//! The shapes between two polygons.

use std::iter;

use gpui::{Bounds, PathBuilder, Pixels, Point, point};

use super::cubic::Cubic;
use super::feature_mapping::feature_mapper;
use super::point::{ANGLE_EPSILON, PointExt, positive_modulo};
use super::polygon_measure::MeasuredPolygon;
use super::rounded_polygon::{RoundedPolygon, add_outline};

/// The shapes from one polygon to another, which a morph draws at any progress from 0, the start
/// polygon, to 1, the end polygon.
///
/// It matches the curves of the two outlines by where they are along each, taking each corner of
/// one to the nearest of the other that turns the same way, and cuts a curve where the curve it
/// matches ends sooner.
#[derive(Debug, Clone, PartialEq)]
pub struct Morph {
	start: RoundedPolygon,
	end: RoundedPolygon,
	/// Each curve of the start's outline, cut where needed, and the curve of the end's that it
	/// turns into.
	matched: Vec<(Cubic, Cubic)>,
}

impl Morph {
	/// The morph from `start` to `end`.
	///
	/// # Panics
	///
	/// Panics if either polygon's outline has no length, and can panic if two of either polygon's
	/// vertices are at one point.
	#[must_use]
	pub fn new(start: RoundedPolygon, end: RoundedPolygon) -> Self {
		let matched = match_cubics(&start, &end);
		Self {
			start,
			end,
			matched,
		}
	}

	/// The smallest box that holds both polygons.
	#[must_use]
	pub fn bounds(&self) -> Bounds<f32> {
		self.start.bounds().union(&self.end.bounds())
	}

	/// The smallest box that holds every point of both polygons' curves, and their control points,
	/// which is quicker to find than [`bounds`](Self::bounds).
	#[must_use]
	pub fn control_bounds(&self) -> Bounds<f32> {
		self.start
			.control_bounds()
			.union(&self.end.control_bounds())
	}

	/// The smallest square that holds both polygons, each turned any way around its center.
	#[must_use]
	pub fn max_bounds(&self) -> Bounds<f32> {
		self.start.max_bounds().union(&self.end.max_bounds())
	}

	/// Adds the outline at `progress` to `builder` as a closed shape, with the square from (0, 0)
	/// to (1, 1) stretched over `bounds`.
	///
	/// At 0 the outline is the start polygon's, at 1 the end polygon's, and between them each of
	/// its points is as far from the one to the other. A progress a little under 0 or over 1 goes
	/// past the polygon, as an animation that overshoots does, and one farther out gives no
	/// shape in particular.
	pub fn add_to(&self, progress: f32, builder: &mut PathBuilder, bounds: Bounds<Pixels>) {
		add_outline(self.as_cubics(progress), builder, bounds);
	}

	/// Adds the outline at `progress` to `builder` twice over, the second time from where the
	/// first ends, as one open shape, turned around the middle of the square from (0, 0) to (1, 1)
	/// so that it starts straight above it, as Compose's `toPath` does, with each of its points
	/// then put where `at` says. A stroke trimmed to a part of it can start anywhere along the
	/// outline and go on past where the outline starts.
	pub(crate) fn add_twice_to(
		&self, progress: f32, builder: &mut PathBuilder, at: impl Fn(Point<f32>) -> Point<Pixels>,
	) {
		let mut cubics = self.as_cubics(progress).chain(self.as_cubics(progress));
		let Some(first) = cubics.next() else {
			return;
		};
		let middle = point(0.5, 0.5);
		let start = first.anchor0 - middle;
		let (sin, cos) = (-start.x.atan2(-start.y)).sin_cos();
		let at = |vertex: Point<f32>| {
			let from_middle = vertex - middle;
			at(middle
				+ point(
					from_middle.x * cos - from_middle.y * sin,
					from_middle.x * sin + from_middle.y * cos,
				))
		};
		builder.move_to(at(first.anchor0));
		for cubic in iter::once(first).chain(cubics) {
			builder.cubic_bezier_to(at(cubic.anchor1), at(cubic.control0), at(cubic.control1));
		}
	}

	/// The outline at `progress`, whose last curve ends exactly where the first starts.
	pub(super) fn as_cubics(&self, progress: f32) -> impl Iterator<Item = Cubic> {
		let (start, end) = self
			.matched
			.first()
			.expect("a polygon's outline has a curve of some length, which the morph matches");
		let first = start.anchor0.interpolate(end.anchor0, progress);
		let last = self.matched.len() - 1;
		self.matched
			.iter()
			.enumerate()
			.map(move |(index, (start, end))| {
				let mut cubic = Cubic {
					anchor0: start.anchor0.interpolate(end.anchor0, progress),
					control0: start.control0.interpolate(end.control0, progress),
					control1: start.control1.interpolate(end.control1, progress),
					anchor1: start.anchor1.interpolate(end.anchor1, progress),
				};
				// Ends that are apart, even by much less than a pixel, can show.
				if index == last {
					cubic.anchor1 = first;
				}
				cubic
			})
	}
}

/// Each curve of `start`'s outline, cut where needed, and the curve of `end`'s that it turns
/// into: the curves are matched by where they are along each outline, which a map of progress
/// along one to progress along the other gives, and the curve of a pair that ends later is cut
/// where the other ends.
fn match_cubics(start: &RoundedPolygon, end: &RoundedPolygon) -> Vec<(Cubic, Cubic)> {
	let measured1 = MeasuredPolygon::measure(start);
	let measured2 = MeasuredPolygon::measure(end);
	let mapper = feature_mapper(&measured1.features, &measured2.features);
	// Where along the end's outline the start's begins, which is where the end's is cut to begin.
	let cut_point = mapper.map(0.);
	let cubics1 = measured1.cubics;
	let cubics2 = measured2.cut_and_shift(cut_point);
	let mut matched = Vec::new();
	let (mut index1, mut index2) = (1, 1);
	let mut b1 = cubics1.first().copied();
	let mut b2 = cubics2.first().copied();
	while let (Some(cubic1), Some(cubic2)) = (b1, b2) {
		// Where each curve ends along the start's outline.
		let end1 = if index1 == cubics1.len() {
			1.
		} else {
			cubic1.end_outline_progress
		};
		let end2 = if index2 == cubics2.len() {
			1.
		} else {
			mapper.map_back(positive_modulo(cubic2.end_outline_progress + cut_point, 1.))
		};
		let sooner = end1.min(end2);
		let (piece1, next1) = if end1 > sooner + ANGLE_EPSILON {
			let (piece, rest) = cubic1.cut_at_progress(sooner);
			(piece, Some(rest))
		} else {
			index1 += 1;
			(cubic1, cubics1.get(index1 - 1).copied())
		};
		let (piece2, next2) = if end2 > sooner + ANGLE_EPSILON {
			let (piece, rest) =
				cubic2.cut_at_progress(positive_modulo(mapper.map(sooner) - cut_point, 1.));
			(piece, Some(rest))
		} else {
			index2 += 1;
			(cubic2, cubics2.get(index2 - 1).copied())
		};
		matched.push((piece1.cubic, piece2.cubic));
		b1 = next1;
		b2 = next2;
	}
	assert!(
		b1.is_none() && b2.is_none(),
		"Expected both Polygon's Cubic to be fully matched"
	);
	matched
}
