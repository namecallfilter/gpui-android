//! A gpui-android app that shows a long list: ten thousand rows, the row that was clicked last, a
//! button that leaves the list a handful of rows and gives it back the rest, a button that brings
//! row [`MIDDLE`] to the middle of the list, and a button that glides the list back to its top,
//! which the list also offers accessibility services.

use std::ops::Range;

use gpui::android::{AccessibleElement, CustomAction, SafeAreaElement, UniformListScrollHandleExt};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Result, ScrollStrategy, Stateful, UniformListScrollHandle, Window,
	WindowHandle, WindowOptions, div, rgb, uniform_list, white,
};

/// How many rows the list has when it is long.
pub const MANY: usize = 10_000;
/// How many rows the list has when it is short.
pub const FEW: usize = 5;
/// The row that the second button brings to the middle of the list, or the last row of a short list.
pub const MIDDLE: usize = MANY / 2;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct List {
	rows: usize,
	clicked: Option<usize>,
	rows_handle: UniformListScrollHandle,
}

impl List {
	fn render_rows(&self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
		let row = |row| {
			let click = cx.listener(move |list: &mut Self, _, _, cx| {
				list.clicked = Some(row);
				cx.notify();
			});
			div()
				.id(("row", row))
				.p_4()
				.when(self.clicked == Some(row), |row| row.bg(rgb(0x47_52c4)))
				.on_click(click)
				.child(format!("Row {row}"))
		};
		rows.map(row).collect()
	}
}

impl Render for List {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let clicked = match self.clicked {
			Some(row) => format!("Clicked row {row}"),
			None => "No row clicked yet".to_owned(),
		};
		let other = if self.rows == MANY { FEW } else { MANY };
		let resize = cx.listener(move |list: &mut Self, _, _, cx| {
			list.rows = other;
			cx.notify();
		});
		let middle = cx.listener(|list: &mut Self, _, _, _| {
			list.rows_handle
				.scroll_to_item(MIDDLE, ScrollStrategy::Center);
		});
		let top = cx.listener(|list: &mut Self, _, _, _| {
			list.rows_handle
				.animate_scroll_to_item(0, ScrollStrategy::Top);
		});
		let back_to_top = cx.listener(|list: &mut Self, _: &CustomAction, _, _| {
			list.rows_handle
				.animate_scroll_to_item(0, ScrollStrategy::Top);
		});
		let rows = cx.processor(|list: &mut Self, rows, _, cx| list.render_rows(rows, cx));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(clicked))
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(
						div()
							.id("resize")
							.p_4()
							.bg(rgb(0x58_65f2))
							.active(|style| style.bg(rgb(0x47_52c4)))
							.on_click(resize)
							.child(format!("Show {other} rows")),
					)
					.child(
						div()
							.id("middle")
							.p_4()
							.bg(rgb(0x58_65f2))
							.active(|style| style.bg(rgb(0x47_52c4)))
							.on_click(middle)
							.child("Middle"),
					)
					.child(
						div()
							.id("top")
							.p_4()
							.bg(rgb(0x58_65f2))
							.active(|style| style.bg(rgb(0x47_52c4)))
							.on_click(top)
							.child("Top"),
					),
			)
			.child(
				uniform_list("rows", self.rows, rows)
					.track_scroll(&self.rows_handle)
					.test_tag("rows")
					.accessibility(|a| a.role_description("Feed").custom_actions(["Back to top"]))
					.on_custom_action(back_to_top)
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with the list long and no row clicked.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<List>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| List {
			rows: MANY,
			clicked: None,
			rows_handle: UniformListScrollHandle::new(),
		})
	})
}
