// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/RoundedPolygonTest.kt`.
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

use gpui::{Point, point};

use super::assert::{assert_equalish, assert_in_bounds, assert_points_equalish, points};
use crate::polygon::feature::Feature;
use crate::{CornerRounding, RoundedPolygon, Rounding};

const ORIGIN: Point<f32> = point(0., 0.);
const UNROUNDED: CornerRounding = CornerRounding::UNROUNDED;
const ROUNDING: CornerRounding = rounding(0.1, 0.);
const PER_VTX_ROUNDED: [CornerRounding; 4] = [ROUNDING; 4];

const fn rounding(radius: f32, smoothing: f32) -> CornerRounding {
	CornerRounding { radius, smoothing }
}

#[test]
#[should_panic(expected = "Polygons must have at least 3 vertices")]
fn num_verts_constructor_throws_for_two_vertices() {
	let _ = RoundedPolygon::regular(2, 1., ORIGIN, Rounding::All(UNROUNDED));
}

#[test]
fn num_verts_constructor_test() {
	let min = point(-1., -1.);
	let max = point(1., 1.);
	let square = RoundedPolygon::regular(4, 1., ORIGIN, Rounding::All(UNROUNDED));
	assert_in_bounds(&square.cubics, min, max);

	let double_square = RoundedPolygon::regular(4, 2., ORIGIN, Rounding::All(UNROUNDED));
	assert_in_bounds(&double_square.cubics, min * 2., max * 2.);

	let square_rounded = RoundedPolygon::regular(4, 1., ORIGIN, Rounding::All(ROUNDING));
	assert_in_bounds(&square_rounded.cubics, min, max);

	let square_pv_rounded =
		RoundedPolygon::regular(4, 1., ORIGIN, Rounding::PerVertex(&PER_VTX_ROUNDED));
	assert_in_bounds(&square_pv_rounded.cubics, min, max);
}

const P0: Point<f32> = point(1., 0.);
const P1: Point<f32> = point(0., 1.);
const P2: Point<f32> = point(-1., 0.);
const P3: Point<f32> = point(0., -1.);

#[test]
#[should_panic(expected = "Polygons must have at least 3 vertices")]
fn vertices_constructor_throws_for_two_vertices() {
	let _ = RoundedPolygon::new(&[P0, P1], Rounding::All(UNROUNDED), None);
}

#[test]
#[should_panic(expected = "Rounding::PerVertex needs one rounding for each vertex")]
fn vertices_constructor_throws_for_a_rounding_short_of_the_vertices() {
	let _ = RoundedPolygon::new(
		&[P0, P1, P2, P3],
		Rounding::PerVertex(&[UNROUNDED; 3]),
		None,
	);
}

#[test]
fn vertices_constructor_test() {
	let verts = [P0, P1, P2, P3];
	let min = point(-1., -1.);
	let max = point(1., 1.);
	let manual_square = RoundedPolygon::new(&verts, Rounding::All(UNROUNDED), None);
	assert_in_bounds(&manual_square.cubics, min, max);

	let offset = point(1., 2.);
	let offset_verts = verts.map(|p| p + offset);
	let manual_square_offset =
		RoundedPolygon::new(&offset_verts, Rounding::All(UNROUNDED), Some(offset));
	assert_in_bounds(&manual_square_offset.cubics, point(0., 1.), point(2., 3.));

	let manual_square_rounded = RoundedPolygon::new(&verts, Rounding::All(ROUNDING), None);
	assert_in_bounds(&manual_square_rounded.cubics, min, max);

	let manual_square_pv_rounded =
		RoundedPolygon::new(&verts, Rounding::PerVertex(&PER_VTX_ROUNDED), None);
	assert_in_bounds(&manual_square_pv_rounded.cubics, min, max);
}

#[test]
fn compute_center_test() {
	let polygon = RoundedPolygon::new(
		&[point(0., 0.), point(1., 0.), point(0., 1.), point(1., 1.)],
		Rounding::All(UNROUNDED),
		None,
	);
	assert_points_equalish(point(0.5, 0.5), polygon.center());
}

fn edges(polygon: &RoundedPolygon) -> Vec<&Feature> {
	polygon
		.features
		.iter()
		.filter(|feature| matches!(feature, Feature::Edge(_)))
		.collect()
}

#[test]
fn rounding_space_usage_test() {
	let p0 = point(0., 0.);
	let p1 = point(1., 0.);
	let p2 = point(0.5, 1.);
	let pv_rounding = [rounding(1., 0.), rounding(1., 1.), UNROUNDED];
	let polygon = RoundedPolygon::new(&[p0, p1, p2], Rounding::PerVertex(&pv_rounding), None);

	// Since there is not enough room in the p0 -> p1 side even for the roundings, we shouldn't
	// take smoothing into account, so the corners should end in the middle point.
	let lower_edge_feature = edges(&polygon)[0];
	assert_eq!(1, lower_edge_feature.cubics().len());
	let lower_edge = lower_edge_feature.cubics()[0];
	assert_equalish(0.5, lower_edge.anchor0.x, "");
	assert_equalish(0., lower_edge.anchor0.y, "");
	assert_equalish(0.5, lower_edge.anchor1.x, "");
	assert_equalish(0., lower_edge.anchor1.y, "");
}

const POINTS: u8 = 20;

fn smoothings() -> impl Iterator<Item = f32> {
	(0..=POINTS).map(|it| f32::from(it) / f32::from(POINTS))
}

#[test]
fn uneven_smoothing_test() {
	// Vertex 3 has the default 0.5 radius, 0 smoothing.
	// Vertex 0 has 0.4 radius, and smoothing varying from 0 to 1.
	for smooth in smoothings() {
		do_uneven_smooth_test(
			rounding(0.4, smooth),
			&Cuts {
				v0_towards_v1: 0.4 * (1. + smooth),
				v0_towards_v3: (0.4 * (1. + smooth)).min(0.5),
				v3_towards_v0: 0.5,
			},
			rounding(0.5, 0.),
		);
	}
}

#[test]
fn uneven_smoothing_test2() {
	// Vertex 3 has 0.2 radius and 0.2 smoothing, so it takes at most 0.4.
	// Vertex 0 has 0.4 radius and smoothing varies from 0 to 1; at 0.5 it starts competing with
	// vertex 3 for space.
	for smooth in smoothings() {
		let smooth_wanted_v0 = 0.4 * smooth;
		let smooth_wanted_v3 = 0.2;
		// There is 0.4 room for smoothing.
		let factor = (0.4 / (smooth_wanted_v0 + smooth_wanted_v3)).min(1.);
		do_uneven_smooth_test(
			rounding(0.4, smooth),
			&Cuts {
				v0_towards_v1: 0.4 * (1. + smooth),
				v0_towards_v3: 0.4 + factor * smooth_wanted_v0,
				v3_towards_v0: 0.2 + factor * smooth_wanted_v3,
			},
			rounding(0.2, 1.),
		);
	}
}

#[test]
fn uneven_smoothing_test3() {
	// Vertex 3 has 0.6 radius.
	// Vertex 0 has 0.4 radius and smoothing varies from 0 to 1. There is no room for smoothing
	// on the segment between these vertices, but vertex 0 can still have smoothing on the top
	// side.
	for smooth in smoothings() {
		do_uneven_smooth_test(
			rounding(0.4, smooth),
			&Cuts {
				v0_towards_v1: 0.4 * (1. + smooth),
				v0_towards_v3: 0.4,
				v3_towards_v0: 0.6,
			},
			rounding(0.6, 0.),
		);
	}
}

#[test]
fn creating_full_size_test() {
	let radius = 400.;
	let inner_radius_factor = 0.35;
	let inner_radius = radius * inner_radius_factor;
	let rounding_factor = 0.32;

	let full_size_rounding = rounding(radius * rounding_factor, 0.);
	let full_size_shape = RoundedPolygon::star(
		4,
		radius,
		inner_radius,
		point(radius, radius),
		full_size_rounding,
		full_size_rounding,
	)
	.transformed(|p| (p - point(radius, radius)) / radius);

	let canonical_rounding = rounding(rounding_factor, 0.);
	let canonical_shape = RoundedPolygon::star(
		4,
		1.,
		inner_radius_factor,
		ORIGIN,
		canonical_rounding,
		canonical_rounding,
	);

	let cubics = &canonical_shape.cubics;
	assert_eq!(cubics.len(), full_size_shape.cubics.len());
	for (canonical, full_size) in cubics.iter().zip(&full_size_shape.cubics) {
		for (expected, actual) in points(canonical).into_iter().zip(points(full_size)) {
			assert_equalish(expected.x, actual.x, "x");
			assert_equalish(expected.y, actual.y, "y");
		}
	}
}

/// The total cuts that the rounding of [`do_uneven_smooth_test`]'s rectangle is expected to make
/// from one of its vertices towards another.
struct Cuts {
	v0_towards_v1: f32,
	v0_towards_v3: f32,
	v3_towards_v0: f32,
}

/// Asserts how far the rounding of a 5 by 1 rectangle cuts into its sides, where only the top
/// left vertex 0 and the bottom left vertex 3 are rounded, and compete for space on the left side.
fn do_uneven_smooth_test(rounding0: CornerRounding, expected: &Cuts, rounding3: CornerRounding) {
	let p0 = point(0., 0.);
	let p1 = point(5., 0.);
	let p2 = point(5., 1.);
	let p3 = point(0., 1.);
	let pv_rounding = [rounding0, UNROUNDED, UNROUNDED, rounding3];
	let polygon = RoundedPolygon::new(&[p0, p1, p2, p3], Rounding::PerVertex(&pv_rounding), None);
	let edges = edges(&polygon);
	let (e01, e30) = (edges[0].cubics()[0], edges[3].cubics()[0]);
	let msg = format!("r0 = {}, r3 = {}", show(rounding0), show(rounding3));
	assert_equalish(expected.v0_towards_v1, e01.anchor0.x, &msg);
	assert_equalish(expected.v0_towards_v3, e30.anchor1.y, &msg);
	assert_equalish(expected.v3_towards_v0, 1. - e30.anchor0.y, &msg);
}

fn show(cr: CornerRounding) -> String {
	format!("(r={}, s={})", cr.radius, cr.smoothing)
}
