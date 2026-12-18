use gpui::prelude::*;
use gpui::{AnyView, App, SharedString, Window, div, px, svg};
use gpui_android_components::{
	Button, ButtonSize, IconButton, IconButtonWidthOption, ToggleButton,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Button sizes",
	view,
};

const SIZES: [(ButtonSize, &str); 5] = [
	(ButtonSize::ExtraSmall, "Extra small"),
	(ButtonSize::Small, "Small"),
	(ButtonSize::Medium, "Medium"),
	(ButtonSize::Large, "Large"),
	(ButtonSize::ExtraLarge, "Extra large"),
];

const WIDTHS: [(IconButtonWidthOption, &str); 3] = [
	(IconButtonWidthOption::Narrow, "narrow"),
	(IconButtonWidthOption::Uniform, "uniform"),
	(IconButtonWidthOption::Wide, "wide"),
];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| ButtonSizes { checked: true }).into()
}

struct ButtonSizes {
	checked: bool,
}

impl Render for ButtonSizes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let rows = SIZES.map(|(size, name)| {
			let icon_buttons = WIDTHS.map(|(width, width_name)| {
				let label = SharedString::from(format!("{name} {width_name}"));
				IconButton::tonal(label.clone(), label, svg().path("icons/add.svg"))
					.button_size(size)
					.width_option(width)
			});
			div()
				.flex()
				.flex_wrap()
				.items_center()
				.gap(px(8.))
				.child(
					Button::filled(name, name)
						.icon(svg().path("icons/add.svg"))
						.button_size(size),
				)
				.children(icon_buttons)
		});
		let toggle = ToggleButton::filled("checked", "Checked", self.checked)
			.button_size(ButtonSize::ExtraLarge)
			.on_change(cx.listener(|sizes, checked: &bool, _, cx| {
				sizes.checked = *checked;
				cx.notify();
			}));
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.children(rows)
			.child(div().flex().child(toggle))
	}
}
