use gpui::Bounds;

use super::assert::{assert_equalish, edges};
use crate::polygon::cubic::Cubic;
use crate::{MaterialShape, Morph};

#[test]
fn a_morph_between_any_two_material_shapes_has_the_bounds_of_the_one_at_0_and_the_other_at_1() {
	for start in MaterialShape::ALL {
		for end in MaterialShape::ALL {
			let (start_polygon, end_polygon) = (start.polygon(), end.polygon());
			let morph = Morph::new(start_polygon.clone(), end_polygon.clone());
			for (progress, polygon) in [(0., &start_polygon), (1., &end_polygon)] {
				let message = format!("{start:?} to {end:?} at {progress}");
				let drawn = bounds(morph.as_cubics(progress));
				for (expected, actual) in edges(polygon.bounds()).into_iter().zip(edges(drawn)) {
					assert_equalish(expected, actual, &message);
				}
			}
		}
	}
}

fn bounds(cubics: impl Iterator<Item = Cubic>) -> Bounds<f32> {
	cubics
		.map(|cubic| cubic.bounds())
		.reduce(|union, bounds| union.union(&bounds))
		.expect("a morph has curves")
}
