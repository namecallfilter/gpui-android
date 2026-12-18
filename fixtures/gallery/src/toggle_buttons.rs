use gpui::prelude::*;
use gpui::{AnyView, App, ElementId, SharedString, Window, div, px, svg};
use gpui_android_components::{ConnectedButtonGroup, ToggleButton};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Toggle buttons",
	view,
};

type Kind = fn(ElementId, SharedString, bool) -> ToggleButton;

const TOGGLES: [(&str, Kind); 5] = [
	("Bold", ToggleButton::filled),
	("Italic", ToggleButton::tonal),
	("Underline", ToggleButton::elevated),
	("Strikethrough", ToggleButton::outlined),
	(DISABLED, ToggleButton::tonal),
];

const DISABLED: &str = "Disabled";

const WITH_ICON: &str = "Bold";

const VIEWS: [&str; 3] = ["Day", "Week", "Month"];

const FILTERS: [&str; 3] = ["Work", "Food", "Gym"];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| ToggleButtons {
		checked: [false; TOGGLES.len()],
		view: 0,
		filters: [false; FILTERS.len()],
	})
	.into()
}

struct ToggleButtons {
	checked: [bool; TOGGLES.len()],
	view: usize,
	filters: [bool; FILTERS.len()],
}

fn line(label: &str, labels: &[&str], set: &[bool]) -> String {
	let set: Vec<&str> = labels
		.iter()
		.zip(set)
		.filter(|&(_, set)| *set)
		.map(|(label, _)| *label)
		.collect();
	if set.is_empty() {
		format!("{label}: none")
	} else {
		format!("{label}: {}", set.join(", "))
	}
}

impl Render for ToggleButtons {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggles = TOGGLES.iter().enumerate().map(|(index, &(label, kind))| {
			kind(label.into(), label.into(), self.checked[index])
				.when(label == WITH_ICON, |toggle| {
					toggle.icon(svg().path("icons/add.svg"))
				})
				.disabled(label == DISABLED)
				.on_change(cx.listener(move |toggles, checked: &bool, _, cx| {
					toggles.checked[index] = *checked;
					cx.notify();
				}))
		});
		let views =
			ConnectedButtonGroup::new().buttons(VIEWS.iter().enumerate().map(|(index, &label)| {
				ToggleButton::filled(label, label, self.view == index)
					.flex_1()
					.on_change(cx.listener(move |toggles, _, _, cx| {
						toggles.view = index;
						cx.notify();
					}))
			}));
		let filters = ConnectedButtonGroup::new().buttons(FILTERS.iter().enumerate().map(
			|(index, &label)| {
				ToggleButton::outlined(label, label, self.filters[index]).on_change(cx.listener(
					move |toggles, checked: &bool, _, cx| {
						toggles.filters[index] = *checked;
						cx.notify();
					},
				))
			},
		));
		let labels = TOGGLES.map(|(label, _)| label);
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(div().flex().flex_wrap().gap(px(8.)).children(toggles))
			.child(views)
			.child(filters)
			.child(line("Checked", &labels, &self.checked))
			.child(format!("View: {}", VIEWS[self.view]))
			.child(line("Filters", &FILTERS, &self.filters))
	}
}
