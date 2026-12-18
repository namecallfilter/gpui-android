use gpui::prelude::*;
use gpui::{AnyView, App, Window, div};
use gpui_android_components::{Checkbox, ListItem};

use crate::{Section, labelled};

pub(crate) const SECTION: Section = Section {
	name: "Checkboxes",
	view,
};

const CHANGED: [(&str, bool); 2] = [("Checkbox", false), ("Checked checkbox", true)];

const DISABLED: [(&str, bool); 2] = [
	("Disabled checkbox", false),
	("Disabled checked checkbox", true),
];

const ITEM: &str = "Item with a checkbox";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Checkboxes {
		checked: CHANGED.map(|(_, checked)| checked),
		item: false,
		changes: 0,
		changed: None,
	})
	.into()
}

struct Checkboxes {
	checked: [bool; 2],
	item: bool,
	changes: u32,
	changed: Option<(&'static str, bool)>,
}

impl Checkboxes {
	fn change(&mut self, label: &'static str, checked: bool, cx: &mut Context<Self>) {
		self.changes += 1;
		self.changed = Some((label, checked));
		cx.notify();
	}
}

impl Render for Checkboxes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let changed = CHANGED.iter().enumerate().map(|(index, &(label, _))| {
			let checkbox = Checkbox::new(label, label, self.checked[index]).on_change(cx.listener(
				move |checkboxes, checked: &bool, _, cx| {
					checkboxes.checked[index] = *checked;
					checkboxes.change(label, *checked, cx);
				},
			));
			labelled(checkbox, label)
		});
		let disabled = DISABLED.map(|(label, checked)| {
			let checkbox = Checkbox::new(label, label, checked)
				.on_change(cx.listener(move |checkboxes, checked: &bool, _, cx| {
					checkboxes.change(label, *checked, cx);
				}))
				.disabled(true);
			labelled(checkbox, label)
		});
		let item = ListItem::toggleable("item", ITEM, self.item)
			.trailing(Checkbox::new("item checkbox", ITEM, self.item))
			.on_change(cx.listener(|checkboxes, checked: &bool, _, cx| {
				checkboxes.item = *checked;
				checkboxes.change(ITEM, *checked, cx);
			}));
		let line = match self.changed {
			Some((label, checked)) => {
				let state = if checked { "checked" } else { "unchecked" };
				format!("Changes: {}, the last to {state} on {label}", self.changes)
			}
			None => "Changes: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.children(changed)
			.children(disabled)
			.child(item)
			.child(line)
	}
}
