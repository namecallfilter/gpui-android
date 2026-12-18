use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, ElementId, SharedString, Window, div, px, svg};
use gpui_android_components::Button;

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Buttons",
	view,
};

type Kind = fn(ElementId, SharedString) -> Button;

const KINDS: [(&str, Kind); 5] = [
	("Elevated", Button::elevated),
	("Filled", Button::filled),
	("Tonal", Button::tonal),
	("Outlined", Button::outlined),
	("Text", Button::text),
];

const WRAPPED: &str = "Filled with a label that wraps";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Buttons {
		clicks: 0,
		clicked: None,
	})
	.into()
}

struct Buttons {
	clicks: u32,
	clicked: Option<SharedString>,
}

impl Buttons {
	fn clicked(
		label: SharedString, cx: &Context<Self>,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		cx.listener(move |buttons, _, _, cx| {
			buttons.clicks += 1;
			buttons.clicked = Some(label.clone());
			cx.notify();
		})
	}
}

impl Render for Buttons {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let rows = KINDS.map(|(kind, button)| {
			let clickable = |label: SharedString| {
				button(label.clone().into(), label.clone()).on_click(Self::clicked(label, cx))
			};
			div()
				.flex()
				.flex_wrap()
				.gap_x(px(8.))
				.child(clickable(kind.into()))
				.child(
					clickable(format!("{kind} with icon").into()).icon(svg().path("icons/add.svg")),
				)
				.child(clickable(format!("{kind} disabled").into()).disabled(true))
		});
		let clicked = match &self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		let wrapped = Button::filled(WRAPPED, WRAPPED).on_click(Self::clicked(WRAPPED.into(), cx));
		div()
			.flex()
			.flex_col()
			.children(rows)
			.child(div().w(px(160.)).child(wrapped))
			.child(clicked)
	}
}
