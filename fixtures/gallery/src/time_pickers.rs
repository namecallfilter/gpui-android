use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Window, div};
use gpui_android_components::{Button, TimeInput, TimePicker, TimePickerState};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Time pickers",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let twelve_hour = cx.new(|_| TimePickerState::new(14, 30, false));
		let twenty_four_hour = cx.new(|_| TimePickerState::new(9, 5, true));
		cx.observe(&twelve_hour, |_, _, cx| cx.notify()).detach();
		cx.observe(&twenty_four_hour, |_, _, cx| cx.notify())
			.detach();
		TimePickers {
			twelve_hour,
			twenty_four_hour,
			typing: false,
		}
	})
	.into()
}

struct TimePickers {
	twelve_hour: Entity<TimePickerState>,
	twenty_four_hour: Entity<TimePickerState>,
	typing: bool,
}

fn line(name: &str, state: &TimePickerState) -> String {
	let typed = if state.is_input_valid() {
		""
	} else {
		", typed time not valid"
	};
	format!("{name}: {:02}:{:02}{typed}", state.hour(), state.minute())
}

impl Render for TimePickers {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let twelve_hour = if self.typing {
			TimeInput::new("12-hour input", &self.twelve_hour).into_any_element()
		} else {
			TimePicker::new("12-hour picker", &self.twelve_hour).into_any_element()
		};
		let swap = Button::text(
			"swap",
			if self.typing {
				"Use the dial"
			} else {
				"Type the time"
			},
		)
		.on_click(cx.listener(|pickers, _, _, cx| {
			pickers.typing = !pickers.typing;
			cx.notify();
		}));
		div()
			.flex()
			.flex_col()
			.items_start()
			.child(line("12-hour", self.twelve_hour.read(cx)))
			.child(twelve_hour)
			.child(div().flex().child(swap))
			.child(line("24-hour", self.twenty_four_hour.read(cx)))
			.child(TimePicker::new("24-hour picker", &self.twenty_four_hour))
	}
}
