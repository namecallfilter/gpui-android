use gpui::Size;

use crate::MaterialShape;

#[test]
fn each_shape_fills_the_unit_square_along_its_longer_side_and_is_centered_along_the_other() {
	for shape in MaterialShape::ALL {
		let bounds = shape.polygon().control_bounds();
		let Size { width, height } = bounds.size;
		let message = format!("{shape:?} is in {bounds:?}");
		assert!((width.max(height) - 1.).abs() < 1e-4, "{message}");
		assert!(
			((1. - width) / 2. - bounds.origin.x).abs() < 1e-4,
			"{message}"
		);
		assert!(
			((1. - height) / 2. - bounds.origin.y).abs() < 1e-4,
			"{message}"
		);
	}
}

#[test]
fn each_shape_s_outline_is_contiguous() {
	for shape in MaterialShape::ALL {
		let cubics = &shape.polygon().cubics;
		let ends = cubics.iter().map(|cubic| cubic.anchor1);
		let starts = cubics.iter().cycle().skip(1).map(|cubic| cubic.anchor0);
		for (index, (end, start)) in ends.zip(starts).enumerate() {
			assert_eq!(
				end, start,
				"{shape:?}'s curve {index} ends where the next starts"
			);
		}
	}
}
