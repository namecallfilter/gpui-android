use gpui::android::{Accessibility, AccessibleElement};
use gpui::prelude::*;
use gpui::{AnyView, App, Window, div};
use gpui_android_components::{ListItem, RadioButton};

use crate::{Section, labelled};

pub(crate) const SECTION: Section = Section {
	name: "Radio buttons",
	view,
};

const COLORS: [&str; 3] = ["Red", "Green", "Blue"];

const DISABLED: [(&str, bool); 2] = [
	("Disabled radio button", false),
	("Disabled selected radio button", true),
];

const ITEMS: [&str; 2] = ["First item", "Second item"];

const EMPTY: &str = "Nothing to select";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| RadioButtons {
		color: 0,
		item: 0,
		clicks: 0,
		clicked: None,
	})
	.into()
}

struct RadioButtons {
	color: usize,
	item: usize,
	clicks: u32,
	clicked: Option<&'static str>,
}

impl RadioButtons {
	fn click(&mut self, label: &'static str, cx: &mut Context<Self>) {
		self.clicks += 1;
		self.clicked = Some(label);
		cx.notify();
	}
}

impl Render for RadioButtons {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let colors = COLORS.iter().enumerate().map(|(index, &label)| {
			let radio_button = RadioButton::new(label, label, self.color == index).on_click(
				cx.listener(move |buttons, _, _, cx| {
					buttons.color = index;
					buttons.click(label, cx);
				}),
			);
			labelled(radio_button, label)
		});
		let disabled = DISABLED.map(|(label, selected)| {
			let radio_button = RadioButton::new(label, label, selected)
				.on_click(cx.listener(move |buttons, _, _, cx| buttons.click(label, cx)))
				.disabled(true);
			labelled(radio_button, label)
		});
		let items = ITEMS.iter().enumerate().map(|(index, &item)| {
			let selected = self.item == index;
			ListItem::selectable(("item", index), item, selected)
				.trailing(RadioButton::new(
					("item radio button", index),
					item,
					selected,
				))
				.on_click(cx.listener(move |buttons, _, _, cx| {
					buttons.item = index;
					buttons.click(item, cx);
				}))
		});
		let line = match self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.accessibility(Accessibility::selectable_group)
			.children(colors)
			.children(disabled)
			.child(
				div()
					.flex()
					.flex_col()
					.accessibility(Accessibility::selectable_group)
					.children(items),
			)
			.child(line)
			.child(div().accessibility(|a| a.label(EMPTY).selectable_group()))
	}
}
