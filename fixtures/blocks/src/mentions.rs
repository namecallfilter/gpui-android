use gpui::android::{AccessibleElement, Role, SelectionLayout, TextInputState, text_input};
use gpui::prelude::*;
use gpui::{Entity, Pixels, Point, Subscription, Window, div, px, rgb, white};

use crate::TRACK;

const NAMES: [&str; 3] = ["Ada", "Alan", "Grace"];

/// A message whose input shows, under its cursor, the names that complete what the user types after
/// an @. A tap on one writes it.
#[derive(Debug)]
pub struct Mentions {
	message: Entity<TextInputState>,
	under_cursor: Option<Point<Pixels>>,
	_edited: Subscription,
}

impl Mentions {
	pub(crate) fn new(cx: &mut Context<Self>) -> Self {
		let message = cx.new(TextInputState::new);
		let edited = cx.observe(&message, |_, _, cx| cx.notify());
		Self {
			message,
			under_cursor: None,
			_edited: edited,
		}
	}

	fn write(&self, name: &str, cx: &mut Context<Self>) {
		self.message.update(cx, |message, cx| {
			let Some(started) = started_name(message) else {
				return;
			};
			let cursor = message.selection().end;
			let start = cursor - started.len();
			let mut text = message.text().to_string();
			text.replace_range(start..cursor, &format!("{name} "));
			message.set_text(text, cx);
			let cursor = start + name.len() + 1;
			message.set_selection(cursor..cursor, cx);
		});
	}
}

/// The part before the cursor of a name after an @, if the cursor is in one.
fn started_name(message: &TextInputState) -> Option<&str> {
	let before = &message.text()[..message.selection().end];
	let word = before.rsplit(char::is_whitespace).next()?;
	word.strip_prefix('@')
}

impl Render for Mentions {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let started = started_name(self.message.read(cx)).map(str::to_lowercase);
		let names = NAMES.into_iter().filter(|name| {
			let name = name.to_lowercase();
			started
				.as_ref()
				.is_some_and(|started| name.starts_with(started))
		});
		let moved = cx.listener(|mentions: &mut Self, layout: &SelectionLayout, _, cx| {
			mentions.under_cursor = layout.cursor.map(|cursor| cursor.bottom_left());
			cx.notify();
		});
		div()
			.relative()
			.child(
				text_input(&self.message)
					.hint("Message")
					.on_selection_layout(moved)
					.p_2()
					.rounded(px(8.))
					.bg(rgb(TRACK)),
			)
			.children(self.under_cursor.map(|under| {
				div()
					.absolute()
					.left(under.x)
					.top(under.y)
					.rounded(px(8.))
					.bg(white())
					.shadow_md()
					.children(names.map(|name| {
						div()
							.id(name)
							.test_tag(name)
							.accessibility(|a| a.role(Role::Button))
							.on_click(cx.listener(move |mentions, _, _, cx| {
								mentions.write(name, cx);
							}))
							.child(name)
					}))
			}))
	}
}
