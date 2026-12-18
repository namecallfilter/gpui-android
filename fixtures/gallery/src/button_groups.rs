use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, ElementId, SharedString, Window, div, px, svg};
use gpui_android_components::{Button, ButtonGroup};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Button groups",
	view,
};

type Kind = fn(ElementId, SharedString) -> Button;

const FILLED: [&str; 3] = ["One", "Two", "Three"];

const MIXED: [(&str, Kind); 2] = [("Edit", Button::outlined), ("Share", Button::filled)];

const ADD: &str = "Add";

const WITH_DISABLED: [&str; 3] = ["Back", "Disabled", "Next"];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| ButtonGroups {
		clicks: 0,
		clicked: None,
	})
	.into()
}

struct ButtonGroups {
	clicks: u32,
	clicked: Option<&'static str>,
}

impl ButtonGroups {
	fn clicked(
		label: &'static str, cx: &Context<Self>,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		cx.listener(move |groups, _, _, cx| {
			groups.clicks += 1;
			groups.clicked = Some(label);
			cx.notify();
		})
	}
}

impl Render for ButtonGroups {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let filled = ButtonGroup::new("filled").buttons(
			FILLED.map(|label| Button::filled(label, label).on_click(Self::clicked(label, cx))),
		);
		let add = Button::tonal(ADD, ADD)
			.icon(svg().path("icons/add.svg"))
			.on_click(Self::clicked(ADD, cx));
		let mixed = ButtonGroup::new("mixed")
			.button(add)
			.buttons(MIXED.map(|(label, kind)| {
				kind(label.into(), label.into()).on_click(Self::clicked(label, cx))
			}));
		let with_disabled = ButtonGroup::new("with disabled").buttons(WITH_DISABLED.map(|label| {
			Button::tonal(label, label)
				.on_click(Self::clicked(label, cx))
				.disabled(label == "Disabled")
		}));
		let clicked = match self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(filled)
			.child(mixed)
			.child(with_disabled)
			.child(clicked)
	}
}
