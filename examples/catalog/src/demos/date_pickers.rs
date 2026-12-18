use gpui::android::StyledExt;
use gpui::components::{DatePicker, DatePickerIcons, DatePickerState};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Window, div, material_symbols as symbols, px};

use crate::ui::Ui;

pub(crate) fn view(window: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| DatePickers {
		state: cx.new(|cx| DatePickerState::new(window, cx)),
	})
	.into()
}

struct DatePickers {
	state: Entity<DatePickerState>,
}

impl Render for DatePickers {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let icons = DatePickerIcons {
			previous_month: symbols::CHEVRON_LEFT.svg().auto_mirrored(),
			next_month: symbols::CHEVRON_RIGHT.svg().auto_mirrored(),
			year_menu: symbols::ARROW_DROP_DOWN.svg(),
			input_mode: symbols::EDIT.svg(),
			picker_mode: symbols::CALENDAR_TODAY.svg(),
		};
		let picked = self.state.read(cx).selected_date().map_or_else(
			|| "No date picked".to_owned(),
			|date| format!("Picked {date}"),
		);
		ui.sample(
			"Date picker",
			"Pick a day on the calendar, tap the year to jump, or switch to the field with the pencil.",
			div()
				.flex()
				.flex_col()
				.gap_y(px(12.))
				.child(
					ui.flush_top()
						.child(DatePicker::new("date", &self.state, icons)),
				)
				.child(ui.status(picked)),
		)
	}
}
