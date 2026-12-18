use gpui::android::{TextInputEvent, TextInputState};
use gpui::components::{DropdownMenuItem, ExposedDropdownMenu, TextField};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Subscription, Window, div, material_symbols as symbols, px};

use crate::ui::Ui;

const LANGUAGES: [&str; 5] = ["English", "Español", "Français", "Deutsch", "Português"];

const CITIES: [&str; 8] = [
	"Amsterdam",
	"Berlin",
	"Lisbon",
	"London",
	"Madrid",
	"Paris",
	"Prague",
	"Rome",
];

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx: &mut Context<ExposedDropdowns>| {
		let city = cx.new(TextInputState::new);
		let typing = cx.subscribe(&city, |dropdowns, _, event, cx| {
			if matches!(event, TextInputEvent::Changed) {
				dropdowns.expanded = Some(Field::City);
				cx.notify();
			}
		});
		ExposedDropdowns {
			language: with_text("English", cx),
			city,
			plan: with_text("Family", cx),
			expanded: None,
			_typing: typing,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
	Language,
	City,
}

struct ExposedDropdowns {
	language: Entity<TextInputState>,
	city: Entity<TextInputState>,
	plan: Entity<TextInputState>,
	expanded: Option<Field>,
	_typing: Subscription,
}

impl ExposedDropdowns {
	fn expand(&mut self, field: Field, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded.then_some(field);
		cx.notify();
	}
}

impl Render for ExposedDropdowns {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let languages = LANGUAGES.map(|language| {
			DropdownMenuItem::new(language, language).on_click(cx.listener(
				move |dropdowns, _, _, cx| {
					dropdowns
						.language
						.update(cx, |state, cx| state.set_text(language, cx));
					dropdowns.expand(Field::Language, false, cx);
				},
			))
		});
		let typed = self.city.read(cx).text().to_lowercase();
		let cities: Vec<DropdownMenuItem> = CITIES
			.into_iter()
			.filter(|city| city.to_lowercase().contains(&typed))
			.map(|city| {
				DropdownMenuItem::new(city, city)
					.leading_icon(symbols::LOCATION_ON.svg())
					.on_click(cx.listener(move |dropdowns, _, _, cx| {
						dropdowns
							.city
							.update(cx, |state, cx| state.replace_text(city, cx));
						dropdowns.expand(Field::City, false, cx);
					}))
			})
			.collect();
		let language = ExposedDropdownMenu::new(
			"language",
			TextField::filled("language field", &self.language)
				.label("Language")
				.leading_icon(symbols::LANGUAGE.svg()),
			self.expanded == Some(Field::Language),
			cx.listener(|dropdowns, expanded: &bool, _, cx| {
				dropdowns.expand(Field::Language, *expanded, cx);
			}),
		)
		.trailing_icon(symbols::ARROW_DROP_DOWN.svg())
		.items(languages);
		let city = ExposedDropdownMenu::new(
			"city",
			TextField::outlined("city field", &self.city)
				.label("City")
				.placeholder("Start typing a city")
				.single_line(),
			self.expanded == Some(Field::City),
			cx.listener(|dropdowns, expanded: &bool, _, cx| {
				dropdowns.expand(Field::City, *expanded, cx);
			}),
		)
		.editable(true)
		.trailing_icon(symbols::ARROW_DROP_DOWN.svg())
		.items(cities);
		let plan = ExposedDropdownMenu::new(
			"plan",
			TextField::filled("plan field", &self.plan)
				.label("Plan")
				.supporting_text("Plans change at renewal"),
			false,
			|_, _, _| {},
		)
		.disabled(true)
		.trailing_icon(symbols::ARROW_DROP_DOWN.svg());
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Read-only",
				"A tap anywhere on the field opens its menu of options.",
				language,
			))
			.child(ui.sample(
				"Editable",
				"Type to narrow the menu to the cities that match.",
				city,
			))
			.child(ui.sample(
				"Disabled",
				"A disabled field shows its value but opens no menu.",
				plan,
			))
	}
}
