use gpui::android::{Animated, StyledExt, TransitionElement};
use gpui::prelude::*;
use gpui::{AnyView, App, ElementId, ReadGlobal, SharedString, Window, div, px, svg};
use gpui_android_components::{Button, SplitButton, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Split buttons",
	view,
};

type Kind = fn(ElementId, SharedString) -> Button;

const SPLITS: [(&str, Kind); 5] = [
	("Save", Button::filled),
	("Share", Button::tonal),
	("Reply", Button::elevated),
	("Edit", Button::outlined),
	(DISABLED, Button::tonal),
];

const DISABLED: &str = "Disabled";

const WITH_ICON: &str = "Save";

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| SplitButtons {
		clicks: 0,
		clicked: None,
		open: [false; SPLITS.len()],
	})
	.into()
}

struct SplitButtons {
	clicks: u32,
	clicked: Option<&'static str>,
	open: [bool; SPLITS.len()],
}

impl Render for SplitButtons {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let motion = Theme::global(cx).motion.default_effects;
		let splits = SPLITS.iter().enumerate().map(|(index, &(label, kind))| {
			let open = self.open[index];
			let leading = kind(label.into(), label.into())
				.when(label == WITH_ICON, |button| {
					button.icon(svg().path("icons/add.svg"))
				})
				.disabled(label == DISABLED)
				.on_click(cx.listener(move |splits, _, _, cx| {
					splits.clicks += 1;
					splits.clicked = Some(label);
					cx.notify();
				}));
			let arrow = svg()
				.path("icons/arrow_down.svg")
				.rotate(if open { 180. } else { 0. })
				.transition(Animated::Rotation, motion);
			SplitButton::new(leading, format!("{label} options"), arrow, open).on_change(
				cx.listener(move |splits, open: &bool, _, cx| {
					splits.open[index] = *open;
					cx.notify();
				}),
			)
		});
		let clicked = match self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		let open: Vec<&str> = SPLITS
			.iter()
			.zip(self.open)
			.filter(|&(_, open)| open)
			.map(|(&(label, _), _)| label)
			.collect();
		let open = if open.is_empty() {
			"Open: none".to_owned()
		} else {
			format!("Open: {}", open.join(", "))
		};
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.children(splits)
			.child(clicked)
			.child(open)
	}
}
