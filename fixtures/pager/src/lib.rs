//! Exercises a paged `list` with [`PAGES`] pages (horizontal or vertical), programmatic scroll to
//! the last page, visible-range tracking, and a button that blocks the app thread.

use std::thread;
use std::time::Duration;

use gpui::android::{ListElement, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Div, ListAlignment, ListScrollEvent, ListState,
	Result, Stateful, Window, WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many pages the pager has.
pub const PAGES: usize = 10;

const COLORS: [u32; 3] = [0x58_65f2, 0x23_a559, 0xf0_b232];

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Pager {
	vertical: bool,
	page: usize,
	pages: ListState,
}

impl Pager {
	fn new(cx: &mut Context<Self>) -> Self {
		let pages = ListState::new(PAGES, ListAlignment::Top, px(0.));
		pages.set_scroll_handler(cx.listener(
			|pager: &mut Self, event: &ListScrollEvent, _, cx| {
				if pager.page != event.visible_range.start {
					pager.page = event.visible_range.start;
					cx.notify();
				}
			},
		));
		Self {
			vertical: false,
			page: 0,
			pages,
		}
	}
}

fn page(index: usize) -> AnyElement {
	div()
		.id(("page", index))
		.when(index + 1 < PAGES, Styled::size_full)
		.p_4()
		.flex()
		.items_center()
		.justify_center()
		.bg(rgb(COLORS[index % COLORS.len()]))
		.child(format!("Page {index}"))
		.into_any_element()
}

fn button(
	id: &'static str, label: &'static str,
	click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
	div()
		.id(id)
		.p_4()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(click)
		.child(label)
}

impl Render for Pager {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let turn = cx.listener(|pager: &mut Self, _, _, cx| {
			pager.vertical = !pager.vertical;
			cx.notify();
		});
		let last = cx.listener(|pager: &mut Self, _, _, _| {
			pager.pages.scroll_to_reveal_item(PAGES - 1);
		});
		let block =
			|_: &ClickEvent, _: &mut Window, _: &mut App| thread::sleep(Duration::from_secs(3));
		let pages = list(self.pages.clone(), |index, _, _| page(index))
			.paged()
			.when(!self.vertical, ListElement::horizontal)
			.flex_grow_1();
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(format!("Page {} of {PAGES}", self.page)))
			.child(
				div()
					.flex()
					.gap_2()
					.px_4()
					.pb_4()
					.child(button(
						"turn",
						if self.vertical {
							"Side by side"
						} else {
							"One above another"
						},
						turn,
					))
					.child(button("last", "Last", last))
					.child(button("block", "Block", block)),
			)
			.child(pages)
	}
}

/// Opens the app's window, with the pages side by side and the first in sight.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Pager>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Pager::new))
}
