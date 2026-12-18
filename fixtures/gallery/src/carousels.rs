use gpui::prelude::*;
use gpui::{AnyView, App, ElementId, ReadGlobal, Rgba, SharedString, Window, div, px};
use gpui_android_components::{Carousel, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Carousels",
	view,
};

const ITEMS: usize = 10;

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Carousels { opened: None }).into()
}

struct Carousels {
	opened: Option<SharedString>,
}

impl Render for Carousels {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let colors = [
			(scheme.primary_container, scheme.on_primary_container),
			(scheme.secondary_container, scheme.on_secondary_container),
			(scheme.tertiary_container, scheme.on_tertiary_container),
		];
		let mut items = |name: &'static str| {
			(1..=ITEMS)
				.map(|number| {
					let (background, text) = colors[number % colors.len()];
					item(format!("{name} {number}").into(), background, text, cx)
				})
				.collect::<Vec<_>>()
		};
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.child(
				Carousel::multi_browse("browse", px(186.))
					.item_spacing(px(8.))
					.h(px(200.))
					.children(items("Browse")),
			)
			.child(
				Carousel::centered_hero("hero", None)
					.item_spacing(px(8.))
					.h(px(200.))
					.children(items("Hero")),
			)
			.child(match &self.opened {
				Some(label) => format!("Opened {label}"),
				None => "Opened none".to_owned(),
			})
	}
}

fn item(
	label: SharedString, background: Rgba, text: Rgba, cx: &mut Context<Carousels>,
) -> impl IntoElement + use<> {
	div()
		.id(ElementId::Name(label.clone()))
		.size_full()
		.flex()
		.items_center()
		.justify_center()
		.bg(background)
		.text_color(text)
		.on_click(cx.listener({
			let opened = label.clone();
			move |carousels, _, _, cx| {
				carousels.opened = Some(opened.clone());
				cx.notify();
			}
		}))
		.child(label)
}
