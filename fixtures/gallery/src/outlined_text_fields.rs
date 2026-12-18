use gpui::android::TextInputState;
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{TextField, Theme};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Outlined text fields",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| OutlinedTextFields {
		name: cx.new(TextInputState::new),
		search: cx.new(TextInputState::new),
		username: cx.new(TextInputState::new),
		disabled: cx.new(|cx| {
			let mut state = TextInputState::new(cx);
			state.set_text("Unavailable", cx);
			state
		}),
	})
	.into()
}

struct OutlinedTextFields {
	name: Entity<TextInputState>,
	search: Entity<TextInputState>,
	username: Entity<TextInputState>,
	disabled: Entity<TextInputState>,
}

impl Render for OutlinedTextFields {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let icon_color = Theme::global(cx).colors.scheme(window).on_surface_variant;
		let username = self.username.read(cx).text();
		let username_error = !username.chars().all(char::is_alphanumeric);
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(TextField::outlined("name", &self.name).label("Name"))
			.child(
				TextField::outlined("search", &self.search)
					.label("Search")
					.single_line()
					.leading_icon(
						svg()
							.path("icons/search.svg")
							.size(px(24.))
							.text_color(icon_color),
					),
			)
			.child(
				TextField::outlined("username", &self.username)
					.label("Username")
					.supporting_text("Letters and digits only")
					.error(username_error)
					.single_line(),
			)
			.child(
				TextField::outlined("disabled", &self.disabled)
					.label("Disabled")
					.disabled(true),
			)
	}
}
