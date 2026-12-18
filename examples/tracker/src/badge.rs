use gpui::android::ClippedElement;
use gpui::components::{ColorScheme, MaterialShape};
use gpui::prelude::*;
use gpui::{Bounds, Div, PathBuilder, Pixels, div, point, px, size};

use crate::metric::Metric;

/// A box `side` wide and tall, cut to `shape`, that centers what is in it.
pub fn shaped(shape: MaterialShape, side: Pixels) -> Div {
	let mut outline = PathBuilder::fill();
	shape.polygon().add_to(
		&mut outline,
		Bounds::new(point(px(0.), px(0.)), size(side, side)),
	);
	let outline = outline
		.build()
		.expect("Material's shapes have finite points");
	div()
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.size(side)
		.clip_path(&outline, size(side, side))
}

/// `metric`'s symbol in its shape, in its container's colors.
pub fn badge(metric: Metric, side: Pixels, scheme: &ColorScheme) -> Div {
	let (container, on_container) = metric.container(scheme);
	shaped(metric.shape(), side).bg(container).child(
		metric
			.symbol()
			.svg()
			.size(side * 0.55)
			.text_color(on_container),
	)
}
