//! A gpui-android app with a form whose fields are the rows of a list: a hundred of them, each
//! under its label. Beside the form is a log of entries, each with a field, that starts at its
//! last entry, and a button that adds an entry at its end. Both stay above the keyboard while the
//! keyboard is up.

use std::ops::Range;

use gpui::android::{KeyboardAvoidingElement, SafeAreaElement, TextInputState, text_input};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, ClickEvent, Div, Entity, ListAlignment, ListState, Result,
	Window, WindowHandle, WindowOptions, black, div, list, px, rgb, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const ROWS: usize = 100;
const ENTRIES: usize = 30;
const FIELD: u32 = 0xdd_e4ee;

/// The app's one screen.
pub struct Form {
	fields: Vec<Entity<TextInputState>>,
	log: ListState,
	entries: Vec<Entity<TextInputState>>,
}

impl Form {
	fn render_rows(&self, rows: Range<usize>) -> Vec<Div> {
		rows.map(|row| labelled(format!("Field {row}"), &self.fields[row]))
			.collect()
	}

	fn render_entry(&self, entry: usize) -> AnyElement {
		labelled(format!("Entry {entry}"), &self.entries[entry]).into_any_element()
	}

	fn add_entry(&mut self, cx: &mut Context<Self>) {
		let end = self.entries.len();
		self.entries.push(cx.new(TextInputState::new));
		self.log.splice(end..end, 1);
		cx.notify();
	}
}

fn labelled(label: String, state: &Entity<TextInputState>) -> Div {
	div()
		.p_2()
		.child(label)
		.child(text_input(state).p_2().bg(rgb(FIELD)))
}

impl Render for Form {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let rows = cx.processor(|form: &mut Self, rows, _, _| form.render_rows(rows));
		let entries = cx.processor(|form: &mut Self, entry, _, _| form.render_entry(entry));
		div()
			.flex()
			.size_full()
			.safe_area_padding()
			.avoid_keyboard()
			.bg(white())
			.text_color(black())
			.child(
				div()
					.flex()
					.flex_col()
					.flex_1()
					.child(
						div()
							.id("add")
							.p_2()
							.on_click(cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
								form.add_entry(cx);
							}))
							.child("Add"),
					)
					.child(list(self.log.clone(), entries).flex_grow_1()),
			)
			.child(uniform_list("fields", ROWS, rows).flex_1())
	}
}

/// Opens the app's window, with every field empty and the log at its last entry.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Form>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Form {
			fields: (0..ROWS).map(|_| cx.new(TextInputState::new)).collect(),
			log: ListState::new(ENTRIES, ListAlignment::Bottom, px(0.)),
			entries: (0..ENTRIES).map(|_| cx.new(TextInputState::new)).collect(),
		})
	})
}
