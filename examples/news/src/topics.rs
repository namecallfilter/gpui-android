use gpui::android::AccessibleElement;
use gpui::components::{Theme, TypeStyleExt};
use gpui::prelude::*;
use gpui::{
	App, Div, FontWeight, ReadGlobal, Stateful, Window, black, div, linear_color_stop,
	linear_gradient, px, transparent_black, white,
};

use crate::article::{Topic, articles};
use crate::cards::{self, ClickHandler};

const TILE: f32 = 180.;

/// The screen, whose tiles `choose` their topics.
pub fn screen(choose: &dyn Fn(Topic) -> ClickHandler, window: &Window, cx: &App) -> Stateful<Div> {
	let tiles = Topic::ALL.map(|topic| tile(topic, choose(topic), window, cx));
	div()
		.id("topics")
		.size_full()
		.overflow_y_scroll()
		.child(cards::heading(
			"Topics",
			"Every desk of the paper, one tap away",
			window,
			cx,
		))
		.child(
			div()
				.flex()
				.flex_col()
				.gap(px(12.))
				.px(px(16.))
				.pb(px(24.))
				.children(tiles),
		)
}

fn tile(topic: Topic, choose: ClickHandler, window: &Window, cx: &App) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let cover = articles()
		.iter()
		.find(|article| article.topic == topic && !article.fresh)
		.expect("every topic has a story from the start");
	div()
		.id(topic.name())
		.test_tag(format!("topic-{}", topic.name()))
		.relative()
		.h(px(TILE))
		.overflow_hidden()
		.rounded(theme.shapes.extra_large)
		.bg(scheme.surface_container_highest)
		.on_click(choose)
		.child(
			cards::picture(cover, &scheme)
				.absolute()
				.inset_0()
				.size_full(),
		)
		.child(div().absolute().inset_0().bg(linear_gradient(
			180.,
			linear_color_stop(transparent_black(), 0.2),
			linear_color_stop(black().opacity(0.8), 1.),
		)))
		.child(
			div()
				.absolute()
				.left_0()
				.right_0()
				.bottom_0()
				.flex()
				.flex_col()
				.gap(px(4.))
				.p(px(20.))
				.text_color(white())
				.child(
					div()
						.font_family(cards::SERIF)
						.type_style(theme.typography.headline_small)
						.font_weight(FontWeight::SEMIBOLD)
						.child(topic.name()),
				)
				.child(
					div()
						.type_style(theme.typography.body_medium)
						.text_color(white().opacity(0.85))
						.child(topic.blurb()),
				),
		)
}
