use gpui::prelude::*;
use gpui::{AnyView, App, Window, div};
use gpui_android_components::{ListItem, Switch};

use crate::{Section, labelled};

pub(crate) const SECTION: Section = Section {
	name: "Switches",
	view,
};

const CHANGED: [(&str, bool); 2] = [("Switch", false), ("Checked switch", true)];

const DISABLED: [(&str, bool); 2] = [
	("Disabled switch", false),
	("Disabled checked switch", true),
];

const ITEM: &str = "Item with a switch";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Switches {
		checked: CHANGED.map(|(_, checked)| checked),
		item: false,
		changes: 0,
		changed: None,
	})
	.into()
}

struct Switches {
	checked: [bool; 2],
	item: bool,
	changes: u32,
	changed: Option<(&'static str, bool)>,
}

impl Switches {
	fn change(&mut self, label: &'static str, checked: bool, cx: &mut Context<Self>) {
		self.changes += 1;
		self.changed = Some((label, checked));
		cx.notify();
	}
}

impl Render for Switches {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let changed = CHANGED.iter().enumerate().map(|(index, &(label, _))| {
			let switch = Switch::new(label, label, self.checked[index]).on_change(cx.listener(
				move |switches, checked: &bool, _, cx| {
					switches.checked[index] = *checked;
					switches.change(label, *checked, cx);
				},
			));
			labelled(switch, label)
		});
		let disabled = DISABLED.map(|(label, checked)| {
			let switch = Switch::new(label, label, checked)
				.on_change(cx.listener(move |switches, checked: &bool, _, cx| {
					switches.change(label, *checked, cx);
				}))
				.disabled(true);
			labelled(switch, label)
		});
		let item = ListItem::toggleable("item", ITEM, self.item)
			.trailing(Switch::new("item switch", ITEM, self.item))
			.on_change(cx.listener(|switches, checked: &bool, _, cx| {
				switches.item = *checked;
				switches.change(ITEM, *checked, cx);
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
