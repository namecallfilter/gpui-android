use gpui::{Bounds, PathBuilder, point, px, size};

use crate::MaterialShape;

#[test]
fn an_outline_is_added_where_its_bounds_are() {
	let polygon = MaterialShape::Heart.polygon();
	let size = size(px(100.), px(50.));
	let mut at_origin = PathBuilder::fill();
	polygon.add_to(&mut at_origin, Bounds::new(point(px(0.), px(0.)), size));
	at_origin.translate(point(px(10.), px(20.)));
	let mut moved = PathBuilder::fill();
	polygon.add_to(&mut moved, Bounds::new(point(px(10.), px(20.)), size));
	assert_eq!(
		at_origin.build().expect("the heart has finite points"),
		moved.build().expect("the heart has finite points")
	);
}
