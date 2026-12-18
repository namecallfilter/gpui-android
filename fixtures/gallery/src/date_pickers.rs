use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Window, div, px, svg};
use gpui_android_components::{DatePicker, DatePickerIcons, DatePickerState, DisplayMode};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Date pickers",
	view,
};

fn view(window: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx: &mut Context<DatePickers>| DatePickers {
		calendar: cx.new(|cx| DatePickerState::new(window, cx)),
		field: cx.new(|cx| {
			let mut state = DatePickerState::new(window, cx);
			state.set_display_mode(DisplayMode::Input, window, cx);
			state
		}),
	})
	.into()
}

struct DatePickers {
	calendar: Entity<DatePickerState>,
	field: Entity<DatePickerState>,
}

fn icons() -> DatePickerIcons {
	DatePickerIcons {
		previous_month: svg().path("icons/arrow_left.svg"),
		next_month: svg().path("icons/arrow_right.svg"),
		year_menu: svg().path("icons/arrow_drop_down.svg"),
		input_mode: svg().path("icons/edit.svg"),
		picker_mode: svg().path("icons/date_range.svg"),
	}
}

impl Render for DatePickers {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let picked = |state: &Entity<DatePickerState>, cx: &Context<Self>| {
			state
				.read(cx)
				.selected_date()
				.map_or_else(|| "none".to_owned(), |date| date.to_string())
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(DatePicker::new("calendar", &self.calendar, icons()))
			.child(format!("Calendar: {}", picked(&self.calendar, cx)))
			.child(DatePicker::new("field", &self.field, icons()))
			.child(format!("Field: {}", picked(&self.field, cx)))
	}
}
