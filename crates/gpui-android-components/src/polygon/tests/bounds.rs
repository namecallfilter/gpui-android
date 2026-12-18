use gpui::point;

use super::assert::{assert_equalish, edges};
use crate::{CornerRounding, RoundedPolygon, Rounding};

#[test]
fn a_circle_is_bounded_by_its_arcs_and_not_only_by_their_ends() {
	let [left, top, right, bottom] = edges(RoundedPolygon::circle(8, 1., point(0., 0.)).bounds());
	for (expected, edge) in [(-1., left), (-1., top), (1., right), (1., bottom)] {
		assert!((expected - edge).abs() < 1e-3, "{expected} vs. {edge}");
	}
}

#[test]
fn a_polygon_left_of_and_above_the_origin_is_bounded_where_it_is() {
	let polygon = RoundedPolygon::regular(
		4,
		1.,
		point(-5., -5.),
		Rounding::All(CornerRounding::UNROUNDED),
	);
	for bounds in [polygon.bounds(), polygon.control_bounds()] {
		let [_, _, right, bottom] = edges(bounds);
		assert_equalish(-4., right, "right");
		assert_equalish(-4., bottom, "bottom");
	}
}
