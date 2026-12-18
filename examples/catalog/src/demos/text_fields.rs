use gpui::android::{ImeAction, InputType, TextInputEvent, TextInputState};
use gpui::components::{ConnectedButtonGroup, IconButton, TextField, ToggleButton};
use gpui::prelude::*;
use gpui::{
	AnyView, App, ElementId, Entity, Subscription, Window, div, material_symbols as symbols, px,
};

use crate::ui::Ui;

const BIO_LENGTH: usize = 120;

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx: &mut Context<TextFields>| {
		let username = cx.new(TextInputState::new);
		let bio = cx.new(TextInputState::new);
		let changes = [&username, &bio].map(|state| {
			cx.subscribe(state, |_, _, event, cx| {
				if matches!(event, TextInputEvent::Changed) {
					cx.notify();
				}
			})
		});
		TextFields {
			outlined: false,
			name: cx.new(TextInputState::new),
			email: cx.new(TextInputState::new),
			password: cx.new(TextInputState::new),
			revealed: false,
			username,
			bio,
			account: with_text("Personal", cx),
			plan: with_text("Free", cx),
			_changes: changes,
		}
	})
	.into()
}

fn with_text(text: &'static str, cx: &mut App) -> Entity<TextInputState> {
	cx.new(|cx| {
		let mut state = TextInputState::new(cx);
		state.set_text(text, cx);
		state
	})
}

struct TextFields {
	outlined: bool,
	name: Entity<TextInputState>,
	email: Entity<TextInputState>,
	password: Entity<TextInputState>,
	revealed: bool,
	username: Entity<TextInputState>,
	bio: Entity<TextInputState>,
	account: Entity<TextInputState>,
	plan: Entity<TextInputState>,
	_changes: [Subscription; 2],
}

impl TextFields {
	fn field(&self, id: impl Into<ElementId>, state: &Entity<TextInputState>) -> TextField {
		if self.outlined {
			TextField::outlined(id, state)
		} else {
			TextField::filled(id, state)
		}
	}

	fn password(&self, ui: &Ui, cx: &Context<Self>) -> TextField {
		let (label, icon) = if self.revealed {
			("Hide password", symbols::VISIBILITY_OFF)
		} else {
			("Show password", symbols::VISIBILITY)
		};
		let reveal = IconButton::standard("reveal", label, icon.svg()).on_click(cx.listener(
			|fields, _, _, cx| {
				fields.revealed = !fields.revealed;
				cx.notify();
			},
		));
		self.field("password", &self.password)
			.label("Password")
			.leading_icon(ui.icon(symbols::LOCK))
			.trailing_icon(reveal)
			.single_line()
			.input_type(if self.revealed {
				InputType::Text
			} else {
				InputType::Password
			})
	}

	fn username(&self, ui: &Ui, cx: &App) -> TextField {
		let invalid = self
			.username
			.read(cx)
			.text()
			.chars()
			.any(|letter| !letter.is_ascii_alphanumeric());
		self.field("username", &self.username)
			.label("Username")
			.supporting_text(if invalid {
				"Use letters and digits only"
			} else {
				"Letters and digits"
			})
			.error(invalid)
			.when(invalid, |field| {
				field.trailing_icon(
					symbols::ERROR
						.svg()
						.size(px(24.))
						.text_color(ui.scheme.error),
				)
			})
			.single_line()
	}
}

impl Render for TextFields {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let style = ConnectedButtonGroup::new().buttons(
			[("Filled", false), ("Outlined", true)].map(|(label, outlined)| {
				ToggleButton::tonal(label, label, self.outlined == outlined)
					.flex_1()
					.on_change(cx.listener(move |fields, _, _, cx| {
						fields.outlined = outlined;
						cx.notify();
					}))
			}),
		);
		let bio_length = self.bio.read(cx).text().chars().count();
		let form = div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(
				self.field("name", &self.name)
					.label("Name")
					.leading_icon(ui.icon(symbols::PERSON))
					.single_line()
					.ime_action(ImeAction::Next),
			)
			.child(
				self.field("email", &self.email)
					.label("Email")
					.placeholder("name@example.com")
					.leading_icon(ui.icon(symbols::MAIL))
					.single_line()
					.input_type(InputType::Email)
					.ime_action(ImeAction::Next),
			)
			.child(self.password(&ui, cx))
			.child(self.username(&ui, cx))
			.child(
				self.field("bio", &self.bio)
					.label("Bio")
					.placeholder("A line or two about you")
					.supporting_text(format!("{bio_length} / {BIO_LENGTH}"))
					.error(bio_length > BIO_LENGTH),
			);
		let states = div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(
				self.field("account", &self.account)
					.label("Account")
					.supporting_text("Read-only: selectable, not editable")
					.read_only(true),
			)
			.child(self.field("plan", &self.plan).label("Plan").disabled(true));
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(style)
			.child(ui.sample(
				if self.outlined {
					"Outlined form"
				} else {
					"Filled form"
				},
				"The label floats up as a field takes focus. The username checks what is typed.",
				form,
			))
			.child(ui.sample(
				"Read-only and disabled",
				"Fields that show a value the user cannot change.",
				states,
			))
	}
}
