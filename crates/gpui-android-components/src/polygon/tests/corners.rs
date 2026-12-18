use std::f32::consts::FRAC_1_SQRT_2;

use gpui::point;

use crate::polygon::feature::Feature;
use crate::polygon::feature_mapping::do_mapping;
use crate::polygon::polygon_measure::MeasuredPolygon;
use crate::{CornerRounding, RoundedPolygon, Rounding};

#[test]
fn a_morph_maps_no_concave_corner_to_a_convex_one_however_near() {
	let unrounded = CornerRounding::UNROUNDED;
	let star = RoundedPolygon::star(4, 1., 0.5, point(0., 0.), unrounded, unrounded);
	// A square whose corners are the star's inner corners, which are concave.
	let square = RoundedPolygon::regular(4, 0.5, point(0., 0.), Rounding::All(unrounded))
		.transformed(|p| point(p.x - p.y, p.x + p.y) * FRAC_1_SQRT_2);
	let star_corners = MeasuredPolygon::measure(&star).features;
	let square_corners = MeasuredPolygon::measure(&square).features;
	let mapping = do_mapping(&star_corners, &square_corners);
	assert!(mapping.len() >= 2, "{mapping:?}");
	for (progress, _) in mapping {
		let corner = star_corners
			.iter()
			.find(|corner| corner.progress.total_cmp(&progress).is_eq())
			.expect("a mapping is from a corner's progress");
		assert!(
			matches!(corner.feature, Feature::Corner { convex: true, .. }),
			"a concave corner at {progress} is mapped"
		);
	}
}
