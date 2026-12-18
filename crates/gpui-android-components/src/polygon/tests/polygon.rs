// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/PolygonTest.kt`.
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

use super::assert::{
	assert_cubic_lists_equalish, assert_equalish, assert_in_bounds, assert_points_equalish, edges,
	identity_transform, points, scale_transform, translate_transform,
};
use crate::polygon::cubic::Cubic;
use crate::polygon::feature::Feature;
use crate::{CornerRounding, RoundedPolygon, Rounding};

const ORIGIN: Point<f32> = point(0., 0.);
const UNROUNDED: Rounding<'_> = Rounding::All(CornerRounding::UNROUNDED);

fn square() -> RoundedPolygon {
	RoundedPolygon::regular(4, 1., ORIGIN, UNROUNDED)
}

fn rounded_square() -> RoundedPolygon {
	let rounding = CornerRounding {
		radius: 0.2,
		smoothing: 0.,
	};
	RoundedPolygon::regular(4, 1., ORIGIN, Rounding::All(rounding))
}

fn pentagon() -> RoundedPolygon {
	RoundedPolygon::regular(5, 1., ORIGIN, UNROUNDED)
}

#[test]
fn construction_test() {
	let min = point(-1., -1.);
	let max = point(1., 1.);
	assert_in_bounds(&square().cubics, min, max);

	let double_square = RoundedPolygon::regular(4, 2., ORIGIN, UNROUNDED);
	assert_in_bounds(&double_square.cubics, min * 2., max * 2.);

	let offset_square = RoundedPolygon::regular(4, 1., point(1., 2.), UNROUNDED);
	assert_in_bounds(&offset_square.cubics, point(0., 1.), point(2., 3.));

	let p0 = point(1., 0.);
	let p1 = point(0., 1.);
	let p2 = point(-1., 0.);
	let p3 = point(0., -1.);
	let manual_square = RoundedPolygon::new(&[p0, p1, p2, p3], UNROUNDED, None);
	assert_in_bounds(&manual_square.cubics, min, max);

	let offset = point(1., 2.);
	let manual_square_offset = RoundedPolygon::new(
		&[p0, p1, p2, p3].map(|p| p + offset),
		UNROUNDED,
		Some(offset),
	);
	assert_in_bounds(&manual_square_offset.cubics, point(0., 1.), point(2., 3.));
}

#[test]
fn bounds_test() {
	let [left, top, right, bottom] = edges(square().control_bounds());
	assert_equalish(-1., left, "left");
	assert_equalish(-1., top, "top");
	assert_equalish(1., right, "right");
	assert_equalish(1., bottom, "bottom");

	let [left, top, right, bottom] = edges(square().bounds());
	assert_equalish(-1., left, "left");
	assert_equalish(-1., top, "top");
	assert_equalish(1., right, "right");
	assert_equalish(1., bottom, "bottom");

	let bounds = rounded_square().control_bounds();
	let better_bounds = rounded_square().bounds();
	assert!(
		better_bounds.size.width < bounds.size.width,
		"bounds {bounds:?}, better_bounds = {better_bounds:?}"
	);

	let bounds = pentagon().control_bounds();
	let max_bounds = pentagon().max_bounds();
	assert!(max_bounds.size.width > bounds.size.width);
}

#[test]
fn center_test() {
	assert_points_equalish(point(0., 0.), square().center());
}

#[test]
fn transform_test() {
	let square = square();
	let square_copy = square.transformed(identity_transform());
	assert_cubic_lists_equalish(&square.cubics, &square_copy.cubics);

	let offset = point(1., 2.);
	let translated_square = square.transformed(translate_transform(offset.x, offset.y));
	assert_eq!(square.cubics.len(), translated_square.cubics.len());
	for (cubic, translated) in square.cubics.iter().zip(&translated_square.cubics) {
		for (point, translated) in points(cubic).into_iter().zip(points(translated)) {
			assert_points_equalish(point + offset, translated);
		}
	}
}

#[test]
fn features_test() {
	let square = square();
	let nonzero_cubics: Vec<Cubic> = square
		.features
		.iter()
		.flat_map(Feature::cubics)
		.filter(|cubic| !cubic.zero_length())
		.copied()
		.collect();
	assert_cubic_lists_equalish(&square.cubics, &nonzero_cubics);
}

#[test]
fn empty_polygon_test() {
	let rounding = CornerRounding {
		radius: 0.1,
		smoothing: 0.,
	};
	let poly = RoundedPolygon::regular(6, 0., ORIGIN, Rounding::All(rounding));
	assert_eq!(1, poly.cubics.len());

	let still_empty = poly.transformed(scale_transform(10., 20.));
	assert_eq!(1, still_empty.cubics.len());
	assert!(still_empty.cubics[0].zero_length());
}

#[test]
fn empty_side_test() {
	let poly1 = RoundedPolygon::new(
		&[point(0., 0.), point(1., 0.), point(1., 0.), point(0., 1.)],
		UNROUNDED,
		None,
	);
	let poly2 = RoundedPolygon::new(
		&[point(0., 0.), point(1., 0.), point(0., 1.)],
		UNROUNDED,
		None,
	);
	assert_cubic_lists_equalish(&poly1.cubics, &poly2.cubics);
}
