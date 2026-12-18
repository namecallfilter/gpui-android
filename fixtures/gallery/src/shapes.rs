use gpui::prelude::*;
use gpui::{
	AnyView, App, Bounds, Canvas, PathBuilder, Pixels, ReadGlobal, Rgba, Window, canvas, div, px,
};
use gpui_android_components::{MaterialShape, Theme, TypeStyleExt};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Shapes",
	view,
};

const SIDE: f32 = 56.;

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Shapes).into()
}

struct Shapes;

impl Render for Shapes {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let color = theme.colors.scheme(window).primary;
		let cells = MaterialShape::ALL.map(|shape| {
			let polygon = shape.polygon();
			div()
				.flex()
				.flex_col()
				.items_center()
				.w(px(88.))
				.child(
					filled(color, move |builder, bounds| {
						polygon.add_to(builder, bounds);
					})
					.size(px(SIDE)),
				)
				.child(
					div()
						.text_center()
						.type_style(theme.typography.label_small)
						.child(format!("{shape:?}")),
				)
		});
		div().flex().flex_wrap().gap(px(8.)).children(cells)
	}
}

pub(crate) fn filled(
	color: Rgba, add: impl Fn(&mut PathBuilder, Bounds<Pixels>) + 'static,
) -> Canvas<()> {
	canvas(
		|_, _, _| (),
		move |bounds, (), window, _| {
			let mut builder = PathBuilder::fill();
			add(&mut builder, bounds);
			let path = builder
				.build()
				.expect("Material's shapes have finite points");
			window.paint_path(path, color);
		},
	)
}
