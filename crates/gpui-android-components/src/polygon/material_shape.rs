// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/MaterialShapes.kt`.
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

//! Material's predefined shapes.

use std::f32::consts::PI;

use gpui::{Point, point, size};

use super::corner::CornerRounding;
use super::point::{PointExt, float};
use super::rounded_polygon::{RoundedPolygon, Rounding};

/// Material Design's predefined shapes, each a [`RoundedPolygon`] that components can draw.
///
/// See the [shapes](https://developer.android.com/images/reference/androidx/compose/material3/shapes.png).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialShape {
	/// A circle shape.
	Circle,
	/// A rounded square shape.
	Square,
	/// A slanted square shape.
	Slanted,
	/// An arch shape.
	Arch,
	/// A fan shape.
	Fan,
	/// An arrow shape.
	Arrow,
	/// A semi-circle shape.
	SemiCircle,
	/// An oval shape.
	Oval,
	/// A pill shape.
	Pill,
	/// A rounded triangle shape.
	Triangle,
	/// A diamond shape.
	Diamond,
	/// A clam-shell shape.
	ClamShell,
	/// A pentagon shape.
	Pentagon,
	/// A gem shape.
	Gem,
	/// A sunny shape.
	Sunny,
	/// A very-sunny shape.
	VerySunny,
	/// A 4-sided cookie shape.
	Cookie4Sided,
	/// A 6-sided cookie shape.
	Cookie6Sided,
	/// A 7-sided cookie shape.
	Cookie7Sided,
	/// A 9-sided cookie shape.
	Cookie9Sided,
	/// A 12-sided cookie shape.
	Cookie12Sided,
	/// A ghost-ish shape.
	Ghostish,
	/// A 4-leaf clover shape.
	Clover4Leaf,
	/// An 8-leaf clover shape.
	Clover8Leaf,
	/// A burst shape.
	Burst,
	/// A soft-burst shape.
	SoftBurst,
	/// A boom shape.
	Boom,
	/// A soft-boom shape.
	SoftBoom,
	/// A flower shape.
	Flower,
	/// A puffy shape.
	Puffy,
	/// A puffy-diamond shape.
	PuffyDiamond,
	/// A pixel-circle shape.
	PixelCircle,
	/// A pixel-triangle shape.
	PixelTriangle,
	/// A bun shape.
	Bun,
	/// A heart shape.
	Heart,
}

const ROUND_15: CornerRounding = rounding(0.15, 0.);
const ROUND_20: CornerRounding = rounding(0.2, 0.);
const ROUND_30: CornerRounding = rounding(0.3, 0.);
const ROUND_50: CornerRounding = rounding(0.5, 0.);
const ROUND_100: CornerRounding = rounding(1., 0.);
const UNROUNDED: CornerRounding = CornerRounding::UNROUNDED;

const ORIGIN: Point<f32> = point(0., 0.);

impl MaterialShape {
	/// Every shape, in the order of the variants.
	pub const ALL: [Self; 35] = [
		Self::Circle,
		Self::Square,
		Self::Slanted,
		Self::Arch,
		Self::Fan,
		Self::Arrow,
		Self::SemiCircle,
		Self::Oval,
		Self::Pill,
		Self::Triangle,
		Self::Diamond,
		Self::ClamShell,
		Self::Pentagon,
		Self::Gem,
		Self::Sunny,
		Self::VerySunny,
		Self::Cookie4Sided,
		Self::Cookie6Sided,
		Self::Cookie7Sided,
		Self::Cookie9Sided,
		Self::Cookie12Sided,
		Self::Ghostish,
		Self::Clover4Leaf,
		Self::Clover8Leaf,
		Self::Burst,
		Self::SoftBurst,
		Self::Boom,
		Self::SoftBoom,
		Self::Flower,
		Self::Puffy,
		Self::PuffyDiamond,
		Self::PixelCircle,
		Self::PixelTriangle,
		Self::Bun,
		Self::Heart,
	];

	/// The shape's polygon, [normalized](RoundedPolygon::normalized) into the square from (0, 0)
	/// to (1, 1). It is built anew at each call, so a view that draws it often keeps it.
	#[must_use]
	pub fn polygon(self) -> RoundedPolygon {
		self.unnormalized().normalized()
	}

	#[expect(
		clippy::too_many_lines,
		reason = "a table of the 35 shapes, one arm each, as upstream defines them"
	)]
	fn unnormalized(self) -> RoundedPolygon {
		match self {
			Self::Circle => RoundedPolygon::circle(10, 1., ORIGIN),
			Self::Square => {
				RoundedPolygon::rectangle(size(1., 1.), ORIGIN, Rounding::All(ROUND_30))
			}
			Self::Slanted => custom(
				&[
					vertex(0.926, 0.970, rounding(0.189, 0.811)),
					vertex(-0.021, 0.967, rounding(0.187, 0.057)),
				],
				2,
				Repeat::Turned,
			),
			Self::Arch => {
				let roundings = [ROUND_100, ROUND_100, ROUND_20, ROUND_20];
				rotated(
					&RoundedPolygon::regular(4, 1., ORIGIN, Rounding::PerVertex(&roundings)),
					-135.,
				)
			}
			Self::Fan => custom(
				&[
					vertex(1.004, 1.000, rounding(0.148, 0.417)),
					vertex(0.000, 1.000, rounding(0.151, 0.)),
					vertex(0.000, -0.003, rounding(0.148, 0.)),
					vertex(0.978, 0.020, rounding(0.803, 0.)),
				],
				1,
				Repeat::Turned,
			),
			Self::Arrow => custom(
				&[
					vertex(0.500, 0.892, rounding(0.313, 0.)),
					vertex(-0.216, 1.050, rounding(0.207, 0.)),
					vertex(0.499, -0.160, rounding(0.215, 1.000)),
					vertex(1.225, 1.060, rounding(0.211, 0.)),
				],
				1,
				Repeat::Turned,
			),
			Self::SemiCircle => {
				let roundings = [ROUND_20, ROUND_20, ROUND_100, ROUND_100];
				RoundedPolygon::rectangle(size(1.6, 1.), ORIGIN, Rounding::PerVertex(&roundings))
			}
			Self::Oval => {
				let circle = RoundedPolygon::circle(8, 1., ORIGIN);
				rotated(&circle.transformed(|p| point(p.x, p.y * 0.64)), -45.)
			}
			Self::Pill => custom(
				&[
					vertex(0.961, 0.039, rounding(0.426, 0.)),
					vertex(1.001, 0.428, UNROUNDED),
					vertex(1.000, 0.609, rounding(1.000, 0.)),
				],
				2,
				Repeat::Mirrored,
			),
			Self::Triangle => rotated(
				&RoundedPolygon::regular(3, 1., ORIGIN, Rounding::All(ROUND_20)),
				-90.,
			),
			Self::Diamond => custom(
				&[
					vertex(0.500, 1.096, rounding(0.151, 0.524)),
					vertex(0.040, 0.500, rounding(0.159, 0.)),
				],
				2,
				Repeat::Turned,
			),
			Self::ClamShell => custom(
				&[
					vertex(0.171, 0.841, rounding(0.159, 0.)),
					vertex(-0.020, 0.500, rounding(0.140, 0.)),
					vertex(0.170, 0.159, rounding(0.159, 0.)),
				],
				2,
				Repeat::Turned,
			),
			Self::Pentagon => custom(
				&[
					vertex(0.500, -0.009, rounding(0.172, 0.)),
					vertex(1.030, 0.365, rounding(0.164, 0.)),
					vertex(0.828, 0.970, rounding(0.169, 0.)),
				],
				1,
				Repeat::Mirrored,
			),
			Self::Gem => custom(
				&[
					vertex(0.499, 1.023, rounding(0.241, 0.778)),
					vertex(-0.005, 0.792, rounding(0.208, 0.)),
					vertex(0.073, 0.258, rounding(0.228, 0.)),
					vertex(0.433, -0.000, rounding(0.491, 0.)),
				],
				1,
				Repeat::Mirrored,
			),
			Self::Sunny => RoundedPolygon::star(8, 1., 0.8, ORIGIN, ROUND_15, ROUND_15),
			Self::VerySunny => custom(
				&[
					vertex(0.500, 1.080, rounding(0.085, 0.)),
					vertex(0.358, 0.843, rounding(0.085, 0.)),
				],
				8,
				Repeat::Turned,
			),
			Self::Cookie4Sided => custom(
				&[
					vertex(1.237, 1.236, rounding(0.258, 0.)),
					vertex(0.500, 0.918, rounding(0.233, 0.)),
				],
				4,
				Repeat::Turned,
			),
			Self::Cookie6Sided => custom(
				&[
					vertex(0.723, 0.884, rounding(0.394, 0.)),
					vertex(0.500, 1.099, rounding(0.398, 0.)),
				],
				6,
				Repeat::Turned,
			),
			Self::Cookie7Sided => rotated(
				&RoundedPolygon::star(7, 1., 0.75, ORIGIN, ROUND_50, ROUND_50),
				-90.,
			),
			Self::Cookie9Sided => rotated(
				&RoundedPolygon::star(9, 1., 0.8, ORIGIN, ROUND_50, ROUND_50),
				-90.,
			),
			Self::Cookie12Sided => rotated(
				&RoundedPolygon::star(12, 1., 0.8, ORIGIN, ROUND_50, ROUND_50),
				-90.,
			),
			Self::Ghostish => custom(
				&[
					vertex(0.500, 0., rounding(1.000, 0.)),
					vertex(1., 0., rounding(1.000, 0.)),
					vertex(1., 1.140, rounding(0.254, 0.106)),
					vertex(0.575, 0.906, rounding(0.253, 0.)),
				],
				1,
				Repeat::Mirrored,
			),
			Self::Clover4Leaf => custom(
				&[
					vertex(0.500, 0.074, UNROUNDED),
					vertex(0.725, -0.099, rounding(0.476, 0.)),
				],
				4,
				Repeat::Mirrored,
			),
			Self::Clover8Leaf => custom(
				&[
					vertex(0.500, 0.036, UNROUNDED),
					vertex(0.758, -0.101, rounding(0.209, 0.)),
				],
				8,
				Repeat::Turned,
			),
			Self::Burst => custom(
				&[
					vertex(0.500, -0.006, rounding(0.006, 0.)),
					vertex(0.592, 0.158, rounding(0.006, 0.)),
				],
				12,
				Repeat::Turned,
			),
			Self::SoftBurst => custom(
				&[
					vertex(0.193, 0.277, rounding(0.053, 0.)),
					vertex(0.176, 0.055, rounding(0.053, 0.)),
				],
				10,
				Repeat::Turned,
			),
			Self::Boom => custom(
				&[
					vertex(0.457, 0.296, rounding(0.007, 0.)),
					vertex(0.500, -0.051, rounding(0.007, 0.)),
				],
				15,
				Repeat::Turned,
			),
			Self::SoftBoom => custom(
				&[
					vertex(0.733, 0.454, UNROUNDED),
					vertex(0.839, 0.437, rounding(0.532, 0.)),
					vertex(0.949, 0.449, rounding(0.439, 1.000)),
					vertex(0.998, 0.478, rounding(0.174, 0.)),
				],
				16,
				Repeat::Mirrored,
			),
			Self::Flower => custom(
				&[
					vertex(0.370, 0.187, UNROUNDED),
					vertex(0.416, 0.049, rounding(0.381, 0.)),
					vertex(0.479, 0.001, rounding(0.095, 0.)),
				],
				8,
				Repeat::Mirrored,
			),
			Self::Puffy => custom(
				&[
					vertex(0.500, 0.053, UNROUNDED),
					vertex(0.545, -0.040, rounding(0.405, 0.)),
					vertex(0.670, -0.035, rounding(0.426, 0.)),
					vertex(0.717, 0.066, rounding(0.574, 0.)),
					vertex(0.722, 0.128, UNROUNDED),
					vertex(0.777, 0.002, rounding(0.360, 0.)),
					vertex(0.914, 0.149, rounding(0.660, 0.)),
					vertex(0.926, 0.289, rounding(0.660, 0.)),
					vertex(0.881, 0.346, UNROUNDED),
					vertex(0.940, 0.344, rounding(0.126, 0.)),
					vertex(1.003, 0.437, rounding(0.255, 0.)),
				],
				2,
				Repeat::Mirrored,
			)
			.transformed(|p| point(p.x, p.y * 0.742)),
			Self::PuffyDiamond => custom(
				&[
					vertex(0.870, 0.130, rounding(0.146, 0.)),
					vertex(0.818, 0.357, UNROUNDED),
					vertex(1.000, 0.332, rounding(0.853, 0.)),
				],
				4,
				Repeat::Mirrored,
			),
			Self::PixelCircle => custom(
				&[
					vertex(0.500, 0.000, UNROUNDED),
					vertex(0.704, 0.000, UNROUNDED),
					vertex(0.704, 0.065, UNROUNDED),
					vertex(0.843, 0.065, UNROUNDED),
					vertex(0.843, 0.148, UNROUNDED),
					vertex(0.926, 0.148, UNROUNDED),
					vertex(0.926, 0.296, UNROUNDED),
					vertex(1.000, 0.296, UNROUNDED),
				],
				2,
				Repeat::Mirrored,
			),
			Self::PixelTriangle => custom(
				&[
					vertex(0.110, 0.500, UNROUNDED),
					vertex(0.113, 0.000, UNROUNDED),
					vertex(0.287, 0.000, UNROUNDED),
					vertex(0.287, 0.087, UNROUNDED),
					vertex(0.421, 0.087, UNROUNDED),
					vertex(0.421, 0.170, UNROUNDED),
					vertex(0.560, 0.170, UNROUNDED),
					vertex(0.560, 0.265, UNROUNDED),
					vertex(0.674, 0.265, UNROUNDED),
					vertex(0.675, 0.344, UNROUNDED),
					vertex(0.789, 0.344, UNROUNDED),
					vertex(0.789, 0.439, UNROUNDED),
					vertex(0.888, 0.439, UNROUNDED),
				],
				1,
				Repeat::Mirrored,
			),
			Self::Bun => custom(
				&[
					vertex(0.796, 0.500, UNROUNDED),
					vertex(0.853, 0.518, ROUND_100),
					vertex(0.992, 0.631, ROUND_100),
					vertex(0.968, 1.000, ROUND_100),
				],
				2,
				Repeat::Mirrored,
			),
			Self::Heart => custom(
				&[
					vertex(0.500, 0.268, rounding(0.016, 0.)),
					vertex(0.792, -0.066, rounding(0.958, 0.)),
					vertex(1.064, 0.276, rounding(1.000, 0.)),
					vertex(0.501, 0.946, rounding(0.129, 0.)),
				],
				1,
				Repeat::Mirrored,
			),
		}
	}
}

#[derive(Clone, Copy)]
struct Vertex {
	point: Point<f32>,
	rounding: CornerRounding,
}

const fn vertex(x: f32, y: f32, rounding: CornerRounding) -> Vertex {
	Vertex {
		point: point(x, y),
		rounding,
	}
}

const fn rounding(radius: f32, smoothing: f32) -> CornerRounding {
	CornerRounding { radius, smoothing }
}

/// How the vertices of a [`custom`] shape are repeated around its center.
#[derive(Clone, Copy, PartialEq)]
enum Repeat {
	/// Each repetition is the vertices turned.
	Turned,
	/// Every other repetition is the vertices mirrored, in reverse order, without the first.
	Mirrored,
}

/// The polygon of `vertices` repeated `repetitions` times around (0.5, 0.5), or twice that with
/// [`Repeat::Mirrored`].
fn custom(vertices: &[Vertex], repetitions: usize, repeat: Repeat) -> RoundedPolygon {
	let center = point(0.5, 0.5);
	let repeated = repeated(vertices, repetitions, center, repeat);
	let points: Vec<Point<f32>> = repeated.iter().map(|vertex| vertex.point).collect();
	let roundings: Vec<CornerRounding> = repeated.iter().map(|vertex| vertex.rounding).collect();
	RoundedPolygon::new(&points, Rounding::PerVertex(&roundings), Some(center))
}

fn repeated(
	vertices: &[Vertex], repetitions: usize, center: Point<f32>, repeat: Repeat,
) -> Vec<Vertex> {
	let count = vertices.len();
	match repeat {
		Repeat::Mirrored => {
			let angles: Vec<f32> = vertices
				.iter()
				.map(|vertex| angle_degrees(vertex.point - center))
				.collect();
			let distances: Vec<f32> = vertices
				.iter()
				.map(|vertex| (vertex.point - center).distance())
				.collect();
			let actual_repetitions = repetitions * 2;
			let section_angle = 360. / float(actual_repetitions);
			let mut repeated = Vec::with_capacity(actual_repetitions * count);
			for it in 0..actual_repetitions {
				for index in 0..count {
					let mirrored = it % 2 == 1;
					let i = if mirrored { count - 1 - index } else { index };
					if i > 0 || !mirrored {
						let angle = section_angle * float(it)
							+ if mirrored {
								section_angle - angles[i] + 2. * angles[0]
							} else {
								angles[i]
							};
						let a = radians(angle);
						repeated.push(Vertex {
							point: point(a.cos(), a.sin()) * distances[i] + center,
							rounding: vertices[i].rounding,
						});
					}
				}
			}
			repeated
		}
		Repeat::Turned => (0..count * repetitions)
			.map(|it| {
				let vertex = vertices[it % count];
				let angle = float(it / count) * 360. / float(repetitions);
				Vertex {
					point: rotate_degrees(vertex.point, angle, center),
					rounding: vertex.rounding,
				}
			})
			.collect(),
	}
}

fn rotated(polygon: &RoundedPolygon, degrees: f32) -> RoundedPolygon {
	polygon.transformed(|p| rotate_degrees(p, degrees, ORIGIN))
}

fn rotate_degrees(p: Point<f32>, degrees: f32, center: Point<f32>) -> Point<f32> {
	let (sin, cos) = radians(degrees).sin_cos();
	let off = p - center;
	point(off.x * cos - off.y * sin, off.x * sin + off.y * cos) + center
}

fn radians(degrees: f32) -> f32 {
	degrees / 360. * 2. * PI
}

fn angle_degrees(p: Point<f32>) -> f32 {
	p.y.atan2(p.x) * 180. / PI
}
