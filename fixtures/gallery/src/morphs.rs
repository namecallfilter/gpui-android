use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyView, App, ReadGlobal, Window, div, px};
use gpui_android_components::{MaterialShape, Morph, Theme, TypeStyleExt};

use crate::Section;
use crate::shapes::filled;

pub(crate) const SECTION: Section = Section {
	name: "Morphs",
	view,
};

const SIDE: f32 = 40.;

const PAIRS: [(MaterialShape, MaterialShape); 3] = [
	(MaterialShape::Circle, MaterialShape::Square),
	(MaterialShape::Triangle, MaterialShape::Flower),
	(MaterialShape::SoftBurst, MaterialShape::Heart),
];

const PROGRESSES: [f32; 5] = [0., 0.25, 0.5, 0.75, 1.];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Morphs).into()
}

struct Morphs;

impl Render for Morphs {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let color = theme.colors.scheme(window).primary;
		let rows = PAIRS.map(|(start, end)| {
			let (start_polygon, end_polygon) = (start.polygon(), end.polygon());
			let morph = Rc::new(Morph::new(start_polygon.clone(), end_polygon.clone()));
			let morphs = PROGRESSES.map(|progress| {
				let morph = Rc::clone(&morph);
				filled(color, move |builder, bounds| {
					morph.add_to(progress, builder, bounds);
				})
				.size(px(SIDE))
			});
			let shapes = div()
				.flex()
				.gap(px(4.))
				.child(
					filled(color, move |builder, bounds| {
						start_polygon.add_to(builder, bounds);
					})
					.size(px(SIDE)),
				)
				.children(morphs)
				.child(
					filled(color, move |builder, bounds| {
						end_polygon.add_to(builder, bounds);
					})
					.size(px(SIDE)),
				);
			div()
				.flex()
				.flex_col()
				.gap(px(4.))
				.child(
					div()
						.type_style(theme.typography.label_small)
						.child(format!("{start:?} to {end:?}")),
				)
				.child(shapes)
		});
		div().flex().flex_col().gap(px(16.)).children(rows)
	}
}
