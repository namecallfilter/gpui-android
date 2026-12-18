use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Div, ReadGlobal, Window, div, px};
use gpui_android_components::{Card, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Cards",
	view,
};

const WIDTH: f32 = 112.;

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Cards {
		clicks: 0,
		clicked: None,
	})
	.into()
}

struct Cards {
	clicks: u32,
	clicked: Option<&'static str>,
}

impl Render for Cards {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let primary_container = Theme::global(cx).colors.scheme(window).primary_container;
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(
				row()
					.child(
						Card::filled("filled")
							.w(px(WIDTH))
							.child(content("Filled", "Not clicked")),
					)
					.child(
						Card::elevated("elevated")
							.w(px(WIDTH))
							.child(content("Elevated", "Not clicked")),
					)
					.child(
						Card::outlined("outlined")
							.w(px(WIDTH))
							.child(content("Outlined", "Not clicked")),
					),
			)
			.child(
				row()
					.child(
						Card::filled("clickable-filled")
							.w(px(WIDTH))
							.on_click(cx.listener(count("Clickable filled")))
							.child(content("Clickable filled", "Tap to click")),
					)
					.child(
						Card::elevated("clickable-elevated")
							.w(px(WIDTH))
							.on_click(cx.listener(count("Clickable elevated")))
							.child(content("Clickable elevated", "Tap to click")),
					)
					.child(
						Card::outlined("clickable-outlined")
							.w(px(WIDTH))
							.on_click(cx.listener(count("Clickable outlined")))
							.child(content("Clickable outlined", "Tap to click")),
					),
			)
			.child(
				row()
					.child(
						Card::filled("disabled-filled")
							.w(px(WIDTH))
							.disabled(true)
							.on_click(cx.listener(count("Disabled filled")))
							.child(content("Disabled filled", "Not clicked")),
					)
					.child(
						Card::elevated("disabled-elevated")
							.w(px(WIDTH))
							.disabled(true)
							.on_click(cx.listener(count("Disabled elevated")))
							.child(content("Disabled elevated", "Not clicked")),
					)
					.child(
						Card::outlined("disabled-outlined")
							.w(px(WIDTH))
							.disabled(true)
							.on_click(cx.listener(count("Disabled outlined")))
							.child(content("Disabled outlined", "Not clicked")),
					),
			)
			.child(
				Card::filled("sized").w(px(180.)).h(px(100.)).child(
					div()
						.size_full()
						.bg(primary_container)
						.flex()
						.items_center()
						.justify_center()
						.child(div().child("Sized")),
				),
			)
			.child(match self.clicked {
				Some(card) => format!("Clicks: {}, the last on {card}", self.clicks),
				None => "Clicks: 0".to_owned(),
			})
	}
}

fn row() -> Div {
	div().flex().flex_wrap().gap(px(8.))
}

fn content(title: &'static str, text: &'static str) -> Div {
	div()
		.p(px(16.))
		.child(div().child(title))
		.child(div().child(text))
}

fn count(
	card: &'static str,
) -> impl Fn(&mut Cards, &ClickEvent, &mut Window, &mut Context<Cards>) + 'static {
	move |cards, _, _, cx| {
		cards.clicks += 1;
		cards.clicked = Some(card);
		cx.notify();
	}
}
