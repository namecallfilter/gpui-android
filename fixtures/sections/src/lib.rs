//! Exercises a `uniform_list` with [`SECTIONS`] sticky-header sections of [`ROWS`] rows,
//! toggling between 1 and [`LANES`] grid lanes, programmatic centered scroll to section
//! [`REVEALED`], header clicks, and blocking the app thread.

use std::ops::Range;
use std::thread;
use std::time::Duration;

use gpui::native::{ListElement, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Result, ScrollStrategy, Stateful, UniformListScrollHandle,
	Window, WindowHandle, WindowOptions, div, rgb, uniform_list, white,
};

/// How many sections the list has.
pub const SECTIONS: usize = 20;
/// How many rows each section has under its header.
pub const ROWS: usize = 49;
/// The section whose middle row the second button brings to the middle of the list.
pub const REVEALED: usize = 10;
/// How many lanes the first button lays the list out in, when it is in one.
pub const LANES: u16 = 3;

#[gpui::native::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The item of the list that is the header of `section`.
#[must_use]
pub const fn header(section: usize) -> usize {
	section * (ROWS + 1)
}

/// The app's one screen.
#[derive(Debug)]
pub struct Sections {
	lanes: u16,
	tapped: Option<usize>,
	items: UniformListScrollHandle,
}

impl Sections {
	fn render_items(items: Range<usize>, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
		let item = |item| {
			let section = item / (ROWS + 1);
			match item % (ROWS + 1) {
				0 => {
					let tap = cx.listener(move |sections: &mut Self, _, _, cx| {
						sections.tapped = Some(section);
						cx.notify();
					});
					div()
						.id(("header", section))
						.px_4()
						.py_6()
						.bg(rgb(0x58_65f2))
						.on_click(tap)
						.child(format!("Section {section}"))
				}
				row => div()
					.id(("row", item))
					.p_4()
					.child(format!("{section}.{row}")),
			}
		};
		items.map(item).collect()
	}
}

fn button(
	id: &'static str, label: String, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
	div()
		.id(id)
		.p_4()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(click)
		.child(label)
}

impl Render for Sections {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let tapped = match self.tapped {
			Some(section) => format!("Tapped section {section}"),
			None => "No section tapped yet".to_owned(),
		};
		let other = if self.lanes == 1 { LANES } else { 1 };
		let lay_out = cx.listener(move |sections: &mut Self, _, _, cx| {
			sections.lanes = other;
			cx.notify();
		});
		let reveal = cx.listener(|sections: &mut Self, _, _, _| {
			sections
				.items
				.scroll_to_item(header(REVEALED) + ROWS / 2, ScrollStrategy::Center);
		});
		let block =
			|_: &ClickEvent, _: &mut Window, _: &mut App| thread::sleep(Duration::from_secs(3));
		let items = cx.processor(|_: &mut Self, items, _, cx| Self::render_items(items, cx));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(tapped))
			.child(
				div()
					.flex()
					.gap_2()
					.px_4()
					.pb_4()
					.child(button("lanes", format!("{other} lanes"), lay_out))
					.child(button("reveal", "Reveal".to_owned(), reveal))
					.child(button("block", "Block".to_owned(), block)),
			)
			.child(
				uniform_list("items", SECTIONS * (ROWS + 1), items)
					.track_scroll(self.items.clone())
					.lanes(self.lanes)
					.sticky_headers((0..SECTIONS).map(header))
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with the list in one lane and no header tapped.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Sections>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Sections {
			lanes: 1,
			tapped: None,
			items: UniformListScrollHandle::new(),
		})
	})
}
