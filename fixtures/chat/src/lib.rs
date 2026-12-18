//! A gpui-android app that shows a chat log: ten thousand messages that start at the last one,
//! and buttons that bring older messages, send one, have one come every few milliseconds, start
//! the log over and, while the log is away from its last message, go back to it.

use std::time::Duration;

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Div, ListAlignment, ListOffset, ListScrollEvent,
	ListState, Result, Stateful, Task, Window, WindowHandle, WindowOptions, div, list, px, rgb,
	white,
};

/// How many messages the log starts with.
pub const START: usize = 10_000;
/// How many older messages the log is given at a time.
pub const OLDER: usize = 50;
/// How long the log waits for each message that comes on its own.
pub const EVERY: Duration = Duration::from_millis(20);

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Chat {
	messages: ListState,
	older: usize,
	stream: Option<Task<()>>,
	reading_older: bool,
}

impl Chat {
	fn new(cx: &mut Context<Self>) -> Self {
		let messages = ListState::new(START, ListAlignment::Bottom, px(0.));
		messages.set_scroll_handler(cx.listener(
			|chat: &mut Self, event: &ListScrollEvent, _, cx| {
				if chat.reading_older != event.is_scrolled {
					chat.reading_older = event.is_scrolled;
					cx.notify();
				}
			},
		));
		Self {
			messages,
			older: 0,
			stream: None,
			reading_older: false,
		}
	}

	fn bring_older(&mut self, cx: &mut Context<Self>) {
		self.messages.splice(0..0, OLDER);
		self.older += OLDER;
		cx.notify();
	}

	fn send(&mut self, cx: &mut Context<Self>) {
		let end = self.messages.item_count();
		self.messages.splice(end..end, 1);
		cx.notify();
	}

	fn toggle_stream(&mut self, cx: &mut Context<Self>) {
		if self.stream.take().is_none() {
			let timers = cx.background_executor().clone();
			self.stream = Some(cx.spawn(async move |chat, cx| {
				loop {
					timers.timer(EVERY).await;
					if chat.update(cx, Self::send).is_err() {
						break;
					}
				}
			}));
		}
		cx.notify();
	}

	fn show_latest(&self) {
		self.messages.scroll_to(ListOffset {
			item_ix: self.messages.item_count(),
			offset_in_item: px(0.),
		});
	}

	fn start_over(&mut self, cx: &mut Context<Self>) {
		self.messages.reset(START);
		self.older = 0;
		self.stream = None;
		cx.notify();
	}

	fn message(&self, item: usize) -> AnyElement {
		let (name, number) = match item.checked_sub(self.older) {
			Some(number) => ("Message", number),
			None => ("Earlier message", self.older - item),
		};
		div()
			.px_4()
			.py_2()
			.when(number % 3 == 0, Styled::py_6)
			.child(format!("{name} {number}"))
			.into_any_element()
	}
}

fn button(
	label: &'static str, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
	div()
		.id(label)
		.p_3()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(click)
		.child(label)
}

impl Render for Chat {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let stream = if self.stream.is_some() {
			"Stop"
		} else {
			"Stream"
		};
		let messages = cx.processor(|chat: &mut Self, item, _, _| chat.message(item));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.p_4()
					.child(format!("{} messages", self.messages.item_count())),
			)
			.child(
				div()
					.flex()
					.px_4()
					.pb_4()
					.child(button(
						"Older",
						cx.listener(|chat, _, _, cx| chat.bring_older(cx)),
					))
					.child(button("Send", cx.listener(|chat, _, _, cx| chat.send(cx))))
					.child(button(
						stream,
						cx.listener(|chat, _, _, cx| chat.toggle_stream(cx)),
					))
					.child(button(
						"Reset",
						cx.listener(|chat, _, _, cx| chat.start_over(cx)),
					))
					.children(self.reading_older.then(|| {
						button("Latest", cx.listener(|chat, _, _, _| chat.show_latest()))
					})),
			)
			.child(list(self.messages.clone(), messages).flex_grow_1())
	}
}

/// Opens the app's window, with the log as it starts and no message coming on its own.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Chat>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Chat::new))
}
