// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/CornerRounding.kt` and `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/RoundedPolygon.kt`.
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

//! How a polygon's corners are rounded.

use gpui::{Point, point};

use super::cubic::Cubic;
use super::point::{DISTANCE_EPSILON, PointExt};

/// How a polygon's vertex is rounded: [`radius`](Self::radius) is that of the circle that the
/// rounding is based on, and [`smoothing`](Self::smoothing) is how far the curve is extended from
/// the circular arc around the corner towards the sides.
///
/// A corner is one of:
///
/// - unrounded, with a radius of 0 and no smoothing;
/// - rounded with only a circular arc, with a smoothing of 0. The rounding follows an approximate
///   circular arc between the sides to the vertices next to it;
/// - rounded with three curves: an inner circular arc and two symmetric flanking curves. The
///   flanking curves determine the curvature from the inner curve to the sides, with a smoothing of
///   0 meaning that it is purely a circular curve and of 1 that the flanking curves are maximized
///   between the inner curve and the sides.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CornerRounding {
	/// A value of 0 or greater, the radius of the circle that defines the inner rounding arc of
	/// the corner. 0 is a sharp corner. The radius is an absolute size that should relate to the
	/// overall size of its shape: for a shape in some canonical form, such as from (-1, -1) to
	/// (1, 1), which a [`RoundedPolygon`](super::RoundedPolygon) of a number of vertices is by
	/// default, it is relative to that size. It is scaled if the shape is transformed, since the
	/// curves that round the corner are transformed with the shape.
	pub radius: f32,
	/// From 0 to 1, how far the arc is "smoothed" by extending the curve from the inner circular
	/// arc to the sides. 0 rounds the corner by only a circular arc, with no flanking curves, and
	/// 1 leaves no circular arc in the middle: the flanking curves on either side meet there.
	pub smoothing: f32,
}

impl CornerRounding {
	/// A rounding radius of zero, which gives a sharp corner at a vertex.
	pub const UNROUNDED: Self = Self {
		radius: 0.,
		smoothing: 0.,
	};
}

/// A corner of a polygon, between the vertex before it and the one after.
///
/// It is rounded in two steps: first it says how much of its sides it would cut away to be
/// rounded as asked, and then it is given how much it can cut, which the corners at the other
/// ends of its sides also want.
pub(super) struct RoundedCorner {
	/// The vertex before the corner's.
	p0: Point<f32>,
	/// The corner's vertex.
	p1: Point<f32>,
	/// The vertex after the corner's.
	p2: Point<f32>,
	/// The direction from the corner to the vertex before it.
	d1: Point<f32>,
	/// The direction from the corner to the vertex after it.
	d2: Point<f32>,
	corner_radius: f32,
	smoothing: f32,
	/// How far along each side the circular arc would reach.
	pub(super) expected_round_cut: f32,
}

impl RoundedCorner {
	pub(super) fn new(
		p0: Point<f32>, p1: Point<f32>, p2: Point<f32>, rounding: CornerRounding,
	) -> Self {
		let v01 = p0 - p1;
		let v21 = p2 - p1;
		let d01 = v01.distance();
		let d21 = v21.distance();
		if d01 > 0. && d21 > 0. {
			let d1 = v01 / d01;
			let d2 = v21 / d21;
			let cos_angle = d1.dot(d2);
			let sin_angle = (1. - cos_angle * cos_angle).sqrt();
			let expected_round_cut = if sin_angle > 1e-3 {
				rounding.radius * (cos_angle + 1.) / sin_angle
			} else {
				0.
			};
			Self {
				p0,
				p1,
				p2,
				d1,
				d2,
				corner_radius: rounding.radius,
				smoothing: rounding.smoothing,
				expected_round_cut,
			}
		} else {
			Self {
				p0,
				p1,
				p2,
				d1: point(0., 0.),
				d2: point(0., 0.),
				corner_radius: 0.,
				smoothing: 0.,
				expected_round_cut: 0.,
			}
		}
	}

	/// How far along each side the circular arc and the curves flanking it would reach.
	pub(super) fn expected_cut(&self) -> f32 {
		(1. + self.smoothing) * self.expected_round_cut
	}

	/// The curves of the corner, which can reach `allowed_cut0` along the side to the vertex
	/// before it and `allowed_cut1` along the one to the vertex after: a circular arc between two
	/// flanking curves, or a curve of no length at the vertex where the corner is not rounded.
	pub(super) fn cubics(&self, allowed_cut0: f32, allowed_cut1: f32) -> Vec<Cubic> {
		let allowed_cut = allowed_cut0.min(allowed_cut1);
		if self.expected_round_cut < DISTANCE_EPSILON
			|| allowed_cut < DISTANCE_EPSILON
			|| self.corner_radius < DISTANCE_EPSILON
		{
			return vec![Cubic::straight_line(self.p1, self.p1)];
		}
		let round_cut = allowed_cut.min(self.expected_round_cut);
		let smoothing0 = self.actual_smoothing(allowed_cut0);
		let smoothing1 = self.actual_smoothing(allowed_cut1);
		let radius = self.corner_radius * round_cut / self.expected_round_cut;
		let center_distance = (radius * radius + round_cut * round_cut).sqrt();
		let circle = Circle {
			center: self.p1 + ((self.d1 + self.d2) / 2.).direction() * center_distance,
			radius,
		};
		let circle_intersection0 = self.p1 + self.d1 * round_cut;
		let circle_intersection2 = self.p1 + self.d2 * round_cut;
		let flanking0 = flanking_curve(
			round_cut,
			smoothing0,
			self.p1,
			self.p0,
			[circle_intersection0, circle_intersection2],
			&circle,
		);
		let flanking2 = flanking_curve(
			round_cut,
			smoothing1,
			self.p1,
			self.p2,
			[circle_intersection2, circle_intersection0],
			&circle,
		)
		.reverse();
		vec![
			flanking0,
			Cubic::circular_arc(circle.center, flanking0.anchor1, flanking2.anchor0),
			flanking2,
		]
	}

	fn actual_smoothing(&self, allowed_cut: f32) -> f32 {
		if allowed_cut > self.expected_cut() {
			self.smoothing
		} else if allowed_cut > self.expected_round_cut {
			self.smoothing * (allowed_cut - self.expected_round_cut)
				/ (self.expected_cut() - self.expected_round_cut)
		} else {
			0.
		}
	}
}

struct Circle {
	center: Point<f32>,
	radius: f32,
}

/// The curve between a corner's side and its arc, on the side from `corner` to `side_start`.
///
/// It starts on the side, as far from the corner as the arc and the `smoothing` reach, and ends
/// on `circle`, at the point that `smoothing` moves from the first of `circle_intersections`,
/// where the circle touches this side, towards the second, where it touches the other.
fn flanking_curve(
	round_cut: f32, smoothing: f32, corner: Point<f32>, side_start: Point<f32>,
	circle_intersections: [Point<f32>; 2], circle: &Circle,
) -> Cubic {
	let [intersection, other_intersection] = circle_intersections;
	let side_direction = (side_start - corner).direction();
	let curve_start = corner + side_direction * round_cut * (1. + smoothing);
	// The arc keeps about `1 - smoothing` of its section: all of it at 0 and none at 1.
	let p = intersection.interpolate((intersection + other_intersection) / 2., smoothing);
	let curve_end = circle.center + (p - circle.center).direction() * circle.radius;
	let circle_tangent = (curve_end - circle.center).rotate90();
	let anchor_end = line_intersection(side_start, side_direction, curve_end, circle_tangent)
		.unwrap_or(intersection);
	let anchor_start = (curve_start + anchor_end * 2.) / 3.;
	Cubic {
		anchor0: curve_start,
		control0: anchor_start,
		control1: anchor_end,
		anchor1: curve_end,
	}
}

/// Where the line through `p0` in direction `d0` crosses the one through `p1` in direction `d1`,
/// or `None` where they are about parallel.
fn line_intersection(
	p0: Point<f32>, d0: Point<f32>, p1: Point<f32>, d1: Point<f32>,
) -> Option<Point<f32>> {
	let rotated_d1 = d1.rotate90();
	let den = d0.dot(rotated_d1);
	if den.abs() < DISTANCE_EPSILON {
		return None;
	}
	let num = (p1 - p0).dot(rotated_d1);
	// Also `None` where `den / num` is under `DISTANCE_EPSILON`, checked without dividing.
	if den.abs() < DISTANCE_EPSILON * num.abs() {
		return None;
	}
	Some(p0 + d0 * (num / den))
}
