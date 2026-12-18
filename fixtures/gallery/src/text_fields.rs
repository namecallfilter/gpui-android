use gpui::android::{ImeAction, InputType, TextInputState};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{IconButton, TextField, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Text fields",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	let with_text = |text: &'static str, cx: &mut App| {
		cx.new(|cx| {
			let mut state = TextInputState::new(cx);
			state.set_text(text, cx);
			state
		})
	};
	cx.new(|cx| TextFields {
		name: cx.new(TextInputState::new),
		email: cx.new(TextInputState::new),
		username: cx.new(TextInputState::new),
		pin: cx.new(TextInputState::new),
		password: cx.new(TextInputState::new),
		revealed: false,
		search: cx.new(TextInputState::new),
		disabled: with_text("Unavailable", cx),
		read_only: with_text("Copy me", cx),
	})
	.into()
}

struct TextFields {
	name: Entity<TextInputState>,
	email: Entity<TextInputState>,
	username: Entity<TextInputState>,
	pin: Entity<TextInputState>,
	password: Entity<TextInputState>,
	revealed: bool,
	search: Entity<TextInputState>,
	disabled: Entity<TextInputState>,
	read_only: Entity<TextInputState>,
}

impl Render for TextFields {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let icon_color = Theme::global(cx).colors.scheme(window).on_surface_variant;
		let username = self.username.read(cx).text();
		let username_error = !username.chars().all(char::is_alphanumeric);
		let pin = self.pin.read(cx).text();
		let pin_error =
			!pin.is_empty() && (pin.len() != 4 || !pin.chars().all(|c| c.is_ascii_digit()));
		let (reveal, reveal_icon) = if self.revealed {
			("Hide password", "icons/visibility_off.svg")
		} else {
			("Show password", "icons/visibility.svg")
		};
		let searched = !self.search.read(cx).text().is_empty();
		let search = self.search.clone();
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(TextField::filled("name", &self.name).label("Name"))
			.child(
				TextField::filled("email", &self.email)
					.label("Email")
					.placeholder("name@example.com")
					.single_line()
					.input_type(InputType::Email)
					.ime_action(ImeAction::Next),
			)
			.child(
				TextField::filled("username", &self.username)
					.label("Username")
					.supporting_text("Letters and digits only")
					.error(username_error)
					.single_line(),
			)
			.child(
				TextField::filled("pin", &self.pin)
					.label("PIN")
					.error(pin_error)
					.single_line()
					.input_type(InputType::Number),
			)
			.child(
				TextField::filled("password", &self.password)
					.label("Password")
					.single_line()
					.input_type(if self.revealed {
						InputType::Text
					} else {
						InputType::Password
					})
					.trailing_icon(
						IconButton::standard("reveal", reveal, svg().path(reveal_icon)).on_click(
							cx.listener(|fields, _, _, cx| {
								fields.revealed = !fields.revealed;
								cx.notify();
							}),
						),
					),
			)
			.child(
				TextField::filled("search", &self.search)
					.placeholder("Search")
					.single_line()
					.leading_icon(
						svg()
							.path("icons/search.svg")
							.size(px(24.))
							.text_color(icon_color),
					)
					.when(searched, |field| {
						field.trailing_icon(
							IconButton::standard(
								"clear",
								"Clear search",
								svg().path("icons/close.svg"),
							)
							.on_click(move |_, _, cx| {
								search.update(cx, |search, cx| search.set_text("", cx));
							}),
						)
					}),
			)
			.child(
				TextField::filled("disabled", &self.disabled)
					.label("Disabled")
					.disabled(true),
			)
			.child(
				TextField::filled("read only", &self.read_only)
					.label("Read only")
					.read_only(true),
			)
	}
}
