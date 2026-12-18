//! Text input fixture exercising IME actions, mention highlighting, input masking, multiline
//! scrolling, focus and selection manipulation, keyboard avoidance, and programmatic reset.

use std::ops::Range;

use gpui::android::{
	ImeAction, InputType, KeyboardAvoidingElement, SafeAreaElement, TextInput, TextInputEvent,
	TextInputState, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Entity, FontWeight, HighlightStyle, Result, Stateful,
	Subscription, Window, WindowHandle, WindowOptions, div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const MESSAGE_LIMIT: usize = 20;

const SMILEY: &str = ":)";

const DATE_MASK: &str = "##/##/####";

const FIRST_DATE: &str = "01012000";

const MENTION: u32 = 0x8a_b4f8;

/// The app's one screen.
pub struct Form {
	message: Entity<TextInputState>,
	password: Entity<TextInputState>,
	notes: Entity<TextInputState>,
	date: Entity<TextInputState>,
	sent: Vec<String>,
	edits: u32,
	_subscription: Subscription,
}

impl Form {
	fn notes_and_date(&self) -> Div {
		div()
			.flex()
			.items_start()
			.gap_2()
			.mt_2()
			.child(
				field(text_input(&self.notes).hint("Notes"))
					.multi_line()
					.max_lines(4)
					.flex_1(),
			)
			.child(
				field(text_input(&self.date).hint("Date"))
					.input_type(InputType::Number)
					.mask(DATE_MASK)
					.flex_1(),
			)
	}
}

impl Render for Form {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let message = self.message.read(cx).text();
		let password = self.password.read(cx).text().chars().count();
		let notes = self.notes.read(cx).text().lines().count();
		let date = self.date.read(cx).text();
		let focus_message = cx.listener(|form: &mut Self, _: &ClickEvent, window, cx| {
			let message = form.message.read(cx).focus_handle().clone();
			message.focus(window, cx);
		});
		let insert_smiley = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.message.update(cx, |message, cx| {
				let selected = message.selection();
				let cursor = selected.start + SMILEY.len();
				let mut text = message.text().to_string();
				text.replace_range(selected, SMILEY);
				message.set_text(text, cx);
				message.set_selection(cursor..cursor, cx);
			});
		});
		let start_over = cx.listener(|form: &mut Self, _: &ClickEvent, window, cx| {
			for input in [&form.message, &form.password, &form.notes] {
				input.update(cx, |input, cx| input.replace_text("", cx));
			}
			form.date
				.update(cx, |date, cx| date.replace_text(FIRST_DATE, cx));
			form.sent.clear();
			form.edits = 0;
			window.blur(cx);
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.avoid_keyboard()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.id("form")
					.flex()
					.flex_col()
					.flex_grow_1()
					.overflow_y_scroll()
					.child(format!("Message: {message}"))
					.child(format!("Sent: {}", self.sent.join(", ")))
					.child(format!("Password: {password} characters"))
					.child(format!("Notes: {notes} lines"))
					.child(
						div()
							.flex()
							.gap_4()
							.child(format!("Message edits: {}", self.edits))
							.child(format!("Date: {date}")),
					)
					.child(
						div()
							.mt_4()
							.p(px(2.))
							.when(message.chars().count() > MESSAGE_LIMIT, |outline| {
								outline.bg(rgb(0xc2_3b3b))
							})
							.child(field(
								text_input(&self.message)
									.hint("Message")
									.highlights(mentions(message))
									.ime_action(ImeAction::Send),
							)),
					)
					.child(
						field(text_input(&self.password).hint("Password"))
							.input_type(InputType::Password)
							.ime_action(ImeAction::Next)
							.mt_2(),
					)
					.child(self.notes_and_date()),
			)
			.child(
				button("focus-message", "Focus message")
					.mt_4()
					.on_click(focus_message),
			)
			.child(
				button("insert-smiley", "Insert :)")
					.mt_2()
					.on_click(insert_smiley),
			)
			.child(
				button("start-over", "Start over")
					.mt_2()
					.on_click(start_over),
			)
	}
}

fn mentions(text: &str) -> Vec<(Range<usize>, HighlightStyle)> {
	let mention = HighlightStyle {
		color: Some(rgb(MENTION).into()),
		font_weight: Some(FontWeight::BOLD),
		..HighlightStyle::default()
	};
	let mut mentions = Vec::new();
	let mut start = 0;
	for word in text.split_inclusive(char::is_whitespace) {
		let name = word.trim_end();
		if name.len() > 1 && name.starts_with('@') {
			mentions.push((start..start + name.len(), mention.clone()));
		}
		start += word.len();
	}
	mentions
}

fn field(input: TextInput) -> TextInput {
	input
		.p_2()
		.bg(rgb(0x2b_2d31))
		.focus_visible(|style| style.bg(rgb(0x38_3a40)))
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p_4()
		.bg(rgb(0x3b_3d44))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.child(label)
}

/// Opens the app's window, with every input empty.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Form>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx: &mut Context<Form>| {
			let message = cx.new(TextInputState::new);
			let subscription = cx.subscribe(&message, |form, message, event, cx| {
				match event {
					TextInputEvent::Changed => form.edits += 1,
					TextInputEvent::Submit { text } => {
						form.sent.push(text.to_string());
						message.update(cx, |message, cx| message.set_text("", cx));
					}
					_ => {}
				}
				cx.notify();
			});
			Form {
				message,
				password: cx.new(TextInputState::new),
				notes: cx.new(TextInputState::new),
				date: cx.new(|cx| {
					let mut date = TextInputState::new(cx);
					date.set_text(FIRST_DATE, cx);
					date
				}),
				sent: Vec::new(),
				edits: 0,
				_subscription: subscription,
			}
		})
	})
}
