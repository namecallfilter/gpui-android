// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/RoundedPolygon.kt` and `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Shapes.kt`.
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

//! Polygons with rounded corners.

use std::f32::consts::PI;

use gpui::{Bounds, PathBuilder, Pixels, Point, Size, point};

use super::corner::{CornerRounding, RoundedCorner};
use super::cubic::Cubic;
use super::feature::Feature;
use super::point::{PointExt, convex, float, radial_to_cartesian};

/// A polygon whose vertices can be rounded, built from its vertices in order or from the number
/// of them, evenly spaced around its center.
///
/// Its outline is drawn with [`add_to`](Self::add_to), which stretches the square from (0, 0) to
/// (1, 1) over the bounds it is drawn in. A polygon built in other coordinates is
/// [`normalized`](Self::normalized) into that square, or [`transformed`](Self::transformed).
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedPolygon {
	/// The corners and the sides between them, in order around the outline.
	pub(super) features: Vec<Feature>,
	center: Point<f32>,
	/// The outline as one list of curves, each starting where the one before it ends and the last
	/// ending where the first starts, with no curves of no length.
	pub(super) cubics: Vec<Cubic>,
}

/// How a polygon's vertices are rounded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rounding<'a> {
	/// Each vertex the same.
	All(CornerRounding),
	/// Each vertex by the rounding at its index.
	PerVertex(&'a [CornerRounding]),
}

impl RoundedPolygon {
	/// The polygon of `vertices`, in order around its outline, each rounded as `rounding` says,
	/// around `center`, or the average of the vertices if it is `None`. Vertices out of order give
	/// an undefined outline.
	///
	/// # Panics
	///
	/// Panics if there are fewer than 3 vertices, or if `rounding` is
	/// [per vertex](Rounding::PerVertex) and its count is not theirs.
	#[must_use]
	pub fn new(
		vertices: &[Point<f32>], rounding: Rounding<'_>, center: Option<Point<f32>>,
	) -> Self {
		let n = vertices.len();
		assert!(n >= 3, "Polygons must have at least 3 vertices");
		if let Rounding::PerVertex(roundings) = rounding {
			assert_eq!(
				roundings.len(),
				n,
				"Rounding::PerVertex needs one rounding for each vertex"
			);
		}
		let corners: Vec<RoundedCorner> = (0..n)
			.map(|i| {
				let rounding = match rounding {
					Rounding::All(rounding) => rounding,
					Rounding::PerVertex(roundings) => roundings[i],
				};
				RoundedCorner::new(
					vertices[(i + n - 1) % n],
					vertices[i],
					vertices[(i + 1) % n],
					rounding,
				)
			})
			.collect();
		// How much of what the corners at either end of each side want to cut they can have: of
		// their arcs, then of their smoothing.
		let side_cuts: Vec<SideCut> = (0..n)
			.map(|i| {
				let (corner, next) = (&corners[i], &corners[(i + 1) % n]);
				let expected_round_cut = corner.expected_round_cut + next.expected_round_cut;
				let expected_cut = corner.expected_cut() + next.expected_cut();
				let side = (vertices[i] - vertices[(i + 1) % n]).distance();
				if expected_round_cut > side {
					SideCut {
						round: side / expected_round_cut,
						smoothing: 0.,
					}
				} else if expected_cut > side {
					SideCut {
						round: 1.,
						smoothing: (side - expected_round_cut)
							/ (expected_cut - expected_round_cut),
					}
				} else {
					SideCut {
						round: 1.,
						smoothing: 1.,
					}
				}
			})
			.collect();
		let corner_cubics: Vec<Vec<Cubic>> = corners
			.iter()
			.enumerate()
			.map(|(i, corner)| {
				let [cut0, cut1] = [side_cuts[(i + n - 1) % n], side_cuts[i]].map(|cut| {
					corner.expected_round_cut * cut.round
						+ (corner.expected_cut() - corner.expected_round_cut) * cut.smoothing
				});
				corner.cubics(cut0, cut1)
			})
			.collect();
		let edges: Vec<Cubic> = (0..n)
			.map(|i| {
				let end = corner_cubics[i]
					.last()
					.expect("a corner has a curve")
					.anchor1;
				let next_start = corner_cubics[(i + 1) % n]
					.first()
					.expect("a corner has a curve")
					.anchor0;
				Cubic::straight_line(end, next_start)
			})
			.collect();
		let convexities = (0..n).map(|i| {
			convex(
				vertices[(i + n - 1) % n],
				vertices[i],
				vertices[(i + 1) % n],
			)
		});
		let features = corner_cubics
			.into_iter()
			.zip(edges)
			.zip(convexities)
			.flat_map(|((cubics, edge), convex)| {
				[
					Feature::Corner { cubics, convex },
					Feature::Edge(vec![edge]),
				]
			})
			.collect();
		let center = center.unwrap_or_else(|| {
			let sum = vertices
				.iter()
				.fold(point(0., 0.), |sum, &vertex| sum + vertex);
			sum / float(n)
		});
		Self::from_features(features, center)
	}

	/// The polygon of `vertex_count` vertices, `radius` from `center` and evenly spaced around
	/// it, the first at the angle of the x axis, each rounded as `rounding` says.
	///
	/// # Panics
	///
	/// Panics if `vertex_count` is less than 3, or if `rounding` is
	/// [per vertex](Rounding::PerVertex) and its count is not `vertex_count`.
	#[must_use]
	pub fn regular(
		vertex_count: usize, radius: f32, center: Point<f32>, rounding: Rounding<'_>,
	) -> Self {
		let vertices: Vec<Point<f32>> = (0..vertex_count)
			.map(|i| radial_to_cartesian(radius, PI / float(vertex_count) * 2. * float(i)) + center)
			.collect();
		Self::new(&vertices, rounding, Some(center))
	}

	/// A circle of `radius` around `center`: a regular polygon of `vertex_count` vertices whose
	/// corners are rounded to the circle.
	///
	/// # Panics
	///
	/// Panics if `vertex_count` is less than 3.
	#[must_use]
	pub fn circle(vertex_count: usize, radius: f32, center: Point<f32>) -> Self {
		assert!(
			vertex_count >= 3,
			"Circle must have at least three vertices"
		);
		let theta = PI / float(vertex_count);
		let polygon_radius = radius / theta.cos();
		let rounding = CornerRounding {
			radius,
			smoothing: 0.,
		};
		Self::regular(
			vertex_count,
			polygon_radius,
			center,
			Rounding::All(rounding),
		)
	}

	/// A rectangle of `size` around `center`, with its corners rounded as `rounding` says, from
	/// the bottom right one to the bottom left, top left and top right.
	///
	/// # Panics
	///
	/// Panics if `rounding` is [per vertex](Rounding::PerVertex) and its count is not 4.
	#[must_use]
	pub fn rectangle(size: Size<f32>, center: Point<f32>, rounding: Rounding<'_>) -> Self {
		let left = center.x - size.width / 2.;
		let top = center.y - size.height / 2.;
		let right = center.x + size.width / 2.;
		let bottom = center.y + size.height / 2.;
		let vertices = [
			point(right, bottom),
			point(left, bottom),
			point(left, top),
			point(right, top),
		];
		Self::new(&vertices, rounding, Some(center))
	}

	/// A star of `vertices_per_radius` vertices `radius` from `center`, rounded as `rounding`
	/// says, and as many `inner_radius` from it between them, rounded as `inner_rounding` says.
	/// The first is at the angle of the x axis.
	///
	/// # Panics
	///
	/// Panics if `vertices_per_radius` is under 2, if either radius is not over 0, or if
	/// `inner_radius` is not under `radius`.
	#[must_use]
	pub fn star(
		vertices_per_radius: usize, radius: f32, inner_radius: f32, center: Point<f32>,
		rounding: CornerRounding, inner_rounding: CornerRounding,
	) -> Self {
		assert!(
			radius > 0. && inner_radius > 0.,
			"Star radii must both be greater than 0"
		);
		assert!(
			inner_radius < radius,
			"inner_radius must be less than radius"
		);
		let count = float(vertices_per_radius);
		let vertices: Vec<Point<f32>> = (0..vertices_per_radius)
			.flat_map(|i| {
				[
					radial_to_cartesian(radius, PI / count * 2. * float(i)),
					radial_to_cartesian(inner_radius, PI / count * float(2 * i + 1)),
				]
				.map(|vertex| vertex + center)
			})
			.collect();
		let roundings: Vec<CornerRounding> = (0..vertices_per_radius)
			.flat_map(|_| [rounding, inner_rounding])
			.collect();
		Self::new(&vertices, Rounding::PerVertex(&roundings), Some(center))
	}

	fn from_features(features: Vec<Feature>, center: Point<f32>) -> Self {
		let mut cubics: Vec<Cubic> = Vec::new();
		// A curve of no length is left out, and the one before it is stretched to where it ends.
		let add = |cubic: Cubic| {
			if !cubic.zero_length() {
				cubics.push(cubic);
			} else if let Some(last) = cubics.last_mut() {
				last.anchor1 = cubic.anchor1;
			}
		};
		let rest = features.iter().skip(1).flat_map(Feature::cubics).copied();
		match features.first().map(Feature::cubics) {
			// The outline starts in the middle of a first feature of three curves, such as a
			// rounded corner, so that the feature is not cut in two where the outline closes.
			Some(&[before, middle, after]) => {
				let (start, end) = middle.split(0.5);
				[end, after]
					.into_iter()
					.chain(rest)
					.chain([before, start])
					.for_each(add);
			}
			Some(first) => first.iter().copied().chain(rest).for_each(add),
			None => {}
		}
		let first = cubics.first().map(|first| first.anchor0);
		match (first, cubics.last_mut()) {
			(Some(first), Some(last)) => last.anchor1 = first,
			_ => cubics.push(Cubic::empty(center)),
		}
		Self {
			features,
			center,
			cubics,
		}
	}

	/// The point that the polygon is built around, which [`transformed`](Self::transformed)
	/// moves with it.
	#[must_use]
	pub fn center(&self) -> Point<f32> {
		self.center
	}

	/// The polygon with `f` applied to each point of its outline and to its center, such as to
	/// move, scale or turn it.
	#[must_use]
	pub fn transformed(&self, f: impl Fn(Point<f32>) -> Point<f32>) -> Self {
		let features = self
			.features
			.iter()
			.map(|feature| feature.transformed(&f))
			.collect();
		Self::from_features(features, f(self.center))
	}

	/// The polygon moved and resized to fit the square from (0, 0) to (1, 1), centered in it
	/// along the direction it has space in.
	#[must_use]
	pub fn normalized(&self) -> Self {
		let bounds = self.control_bounds();
		let Size { width, height } = bounds.size;
		let side = width.max(height);
		let offset = point(
			(side - width) / 2. - bounds.origin.x,
			(side - height) / 2. - bounds.origin.y,
		);
		self.transformed(|vertex| (vertex + offset) / side)
	}

	/// The smallest box that holds the outline.
	#[must_use]
	pub fn bounds(&self) -> Bounds<f32> {
		self.union(Cubic::bounds)
	}

	/// A box that holds the outline: the smallest that holds the points of its curves, anchors
	/// and controls, which is quicker to find than [`bounds`](Self::bounds) and can be larger.
	#[must_use]
	pub fn control_bounds(&self) -> Bounds<f32> {
		self.union(Cubic::control_bounds)
	}

	/// The square around the center that holds the outline at any rotation, as far as the start
	/// and the middle of each of its curves show. It can size what holds the polygon as it turns.
	#[must_use]
	pub fn max_bounds(&self) -> Bounds<f32> {
		let max_distance_squared = self.cubics.iter().fold(0_f32, |max, cubic| {
			let anchor = (cubic.anchor0 - self.center).distance_squared();
			let middle = (cubic.point_on_curve(0.5) - self.center).distance_squared();
			max.max(anchor.max(middle))
		});
		let distance = max_distance_squared.sqrt();
		let corner = point(distance, distance);
		Bounds::from_corners(self.center - corner, self.center + corner)
	}

	/// Adds the outline to `builder` as a closed shape, with the square from (0, 0) to (1, 1)
	/// stretched over `bounds`.
	pub fn add_to(&self, builder: &mut PathBuilder, bounds: Bounds<Pixels>) {
		add_outline(self.cubics.iter().copied(), builder, bounds);
	}

	fn union(&self, bounds: fn(&Cubic) -> Bounds<f32>) -> Bounds<f32> {
		self.cubics
			.iter()
			.map(bounds)
			.reduce(|union, bounds| union.union(&bounds))
			.expect("an outline has a curve")
	}
}

/// How much of what the corners at either end of a side want to cut away from it they can have,
/// from 0 to 1.
#[derive(Clone, Copy)]
struct SideCut {
	/// Of what their circular arcs want.
	round: f32,
	/// Of what their smoothing wants on top of that.
	smoothing: f32,
}

/// Adds the outline of `cubics`, each starting where the one before it ends, to `builder` as a
/// closed shape, with the square from (0, 0) to (1, 1) stretched over `bounds`.
pub(super) fn add_outline(
	cubics: impl IntoIterator<Item = Cubic>, builder: &mut PathBuilder, bounds: Bounds<Pixels>,
) {
	let at = |vertex: Point<f32>| {
		bounds.origin + point(bounds.size.width * vertex.x, bounds.size.height * vertex.y)
	};
	for (index, cubic) in cubics.into_iter().enumerate() {
		if index == 0 {
			builder.move_to(at(cubic.anchor0));
		}
		builder.cubic_bezier_to(at(cubic.anchor1), at(cubic.control0), at(cubic.control1));
	}
	builder.close();
}
