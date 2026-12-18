//! A gpui-android app that shows a feed: a few hundred posts with the newest at the top, a button
//! that brings a new one, a button that hides the one at the top of those in sight and a button
//! that brings post [`REVEALED`] into full sight. Pulling the feed down from its top brings a new
//! one too.

use gpui::android::{ListElement, RefreshEvent, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, ListAlignment, ListState, Result, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many posts the feed starts with.
pub const START: usize = 300;
/// The post that the third button brings into full sight.
pub const REVEALED: usize = 150;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Feed {
	posts: Vec<usize>,
	brought: usize,
	list: ListState,
}

impl Feed {
	fn new() -> Self {
		Self {
			posts: (0..START).rev().collect(),
			brought: START,
			list: ListState::new(START, ListAlignment::Top, px(0.)),
		}
	}

	fn bring_new(&mut self) {
		self.posts.insert(0, self.brought);
		self.brought += 1;
		self.list.splice(0..0, 1);
	}

	fn hide_top(&mut self) {
		let top = self.list.logical_scroll_top().item_ix;
		if top < self.posts.len() {
			self.posts.remove(top);
			self.list.splice(top..top + 1, 0);
		}
	}

	fn reveal(&self) {
		if let Some(item) = self.posts.iter().position(|&post| post == REVEALED) {
			self.list.scroll_to_reveal_item(item);
		}
	}

	fn post(&self, item: usize) -> AnyElement {
		let number = self.posts[item];
		div()
			.px_4()
			.py_2()
			.when(number.is_multiple_of(3), Styled::py_6)
			.child(format!("Post {number}"))
			.into_any_element()
	}
}

fn button(
	label: &'static str, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(on_click)
		.child(label)
}

impl Render for Feed {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let posts = cx.processor(|feed: &mut Self, item, _, _| feed.post(item));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(div().p_4().child(format!("{} posts", self.posts.len())))
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button("New", cx.listener(|feed, _, _, _| feed.bring_new())))
					.child(button("Hide", cx.listener(|feed, _, _, _| feed.hide_top())))
					.child(button("Reveal", cx.listener(|feed, _, _, _| feed.reveal()))),
			)
			.child(
				list(self.list.clone(), posts)
					.on_refresh(cx.listener(|feed, _: &RefreshEvent, _, _| feed.bring_new()))
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with the feed as it starts.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Feed>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Feed::new()))
}
