//! A gpui-android app that shows a sheet at the bottom of its window, at most [`MAX_HEIGHT`] dp
//! tall, with a list in it that is as tall as its [`START`] rows, each [`ROW_HEIGHT`] dp tall.
//! Buttons add a row at the end of the list, add [`MANY`] rows there, remove the last row, make the
//! first row half as tall again, hide the sheet or show it again, switch the list between a `list`
//! that follows its end and a `uniform_list`, and start the app over.

use std::ops::Range;

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, FollowMode, ListAlignment, ListSizingBehavior, ListState,
	Result, Stateful, Window, WindowHandle, WindowOptions, div, list, px, rgb, uniform_list, white,
};

/// How tall the sheet can be, in dp.
pub const MAX_HEIGHT: f32 = 300.;
/// How tall the title over the list is, in dp.
pub const TITLE_HEIGHT: f32 = 60.;
/// How tall a row is at first, in dp.
pub const ROW_HEIGHT: f32 = 40.;
/// How many rows the list starts with.
pub const START: usize = 3;
/// How many rows the second button adds.
pub const MANY: usize = 1000;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Sheet {
	state: ListState,
	rows: usize,
	first_grown: bool,
	uniform: bool,
	hidden: bool,
}

impl Sheet {
	fn new() -> Self {
		let state = ListState::new(START, ListAlignment::Top, px(0.));
		state.set_follow_mode(FollowMode::Tail);
		Self {
			state,
			rows: START,
			first_grown: false,
			uniform: false,
			hidden: false,
		}
	}

	fn add(&mut self, count: usize) {
		self.state.splice(self.rows..self.rows, count);
		self.rows += count;
	}

	fn remove(&mut self) {
		if let Some(last) = self.rows.checked_sub(1) {
			self.state.splice(last..self.rows, 0);
			self.rows = last;
		}
	}

	fn row(&self, row: usize) -> AnyElement {
		let grown = row == 0 && self.first_grown;
		div()
			.h(px(if grown { 1.5 * ROW_HEIGHT } else { ROW_HEIGHT }))
			.px_4()
			.child(format!("Row {row}"))
			.into_any_element()
	}

	fn rows(&self, cx: &Context<Self>) -> AnyElement {
		if self.uniform {
			let rows = cx.processor(|sheet: &mut Self, rows: Range<usize>, _, _| {
				rows.map(|row| sheet.row(row)).collect()
			});
			return uniform_list("rows", self.rows, rows)
				.with_sizing_behavior(ListSizingBehavior::Infer)
				.into_any_element();
		}
		let row = cx.processor(|sheet: &mut Self, row, _, _| sheet.row(row));
		list(self.state.clone(), row)
			.with_sizing_behavior(ListSizingBehavior::Infer)
			.into_any_element()
	}
}

fn button(
	label: &'static str, change: impl Fn(&mut Sheet) + 'static, cx: &Context<Sheet>,
) -> Stateful<Div> {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.on_click(cx.listener(move |sheet: &mut Sheet, _, _, cx| {
			change(sheet);
			cx.notify();
		}))
		.child(label)
}

impl Render for Sheet {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let hide = if self.hidden { "Show" } else { "Hide" };
		let kind = if self.uniform { "Uniform" } else { "List" };
		div()
			.flex()
			.flex_col()
			.justify_between()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.flex()
					.flex_wrap()
					.gap_2()
					.p_4()
					.child(button("Add", |sheet| sheet.add(1), cx))
					.child(button("Add many", |sheet| sheet.add(MANY), cx))
					.child(button("Remove", Sheet::remove, cx))
					.child(button("Grow", |sheet| sheet.first_grown = true, cx))
					.child(button(hide, |sheet| sheet.hidden = !sheet.hidden, cx))
					.child(button(kind, |sheet| sheet.uniform = !sheet.uniform, cx))
					.child(button("Reset", |sheet| *sheet = Sheet::new(), cx)),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.max_h(px(MAX_HEIGHT))
					.when(self.hidden, Styled::hidden)
					.bg(rgb(0x31_3338))
					.child(
						div()
							.h(px(TITLE_HEIGHT))
							.flex_none()
							.p_4()
							.child(format!("{} rows", self.rows)),
					)
					.child(self.rows(cx)),
			)
	}
}

/// Opens the app's window, with the sheet as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Sheet>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Sheet::new()))
}
