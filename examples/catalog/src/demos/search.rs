use gpui::android::{TextInputEvent, TextInputState};
use gpui::components::{IconButton, ListItem, SearchBar};
use gpui::prelude::*;
use gpui::{
	AnyView, App, Entity, SharedString, Subscription, Window, div, material_symbols as symbols, px,
};

use crate::ui::Ui;

const CONTACTS: [(&str, &str); 8] = [
	("Ali Connors", "Product design"),
	("Britta Holt", "Engineering"),
	("Elena Ruiz", "Marketing"),
	("Jonas Berg", "Customer success"),
	("Mei Tanaka", "Research"),
	("Sandra Adams", "Engineering"),
	("Trevor Hansen", "Finance"),
	("Yusuf Okafor", "Product design"),
];

const RECENT: usize = 4;

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx: &mut Context<Search>| {
		let query = cx.new(TextInputState::new);
		let subscription = cx.subscribe(&query, |search, _, event, cx| match event {
			TextInputEvent::Submit { text } => search.submit(text.clone(), cx),
			TextInputEvent::Changed => cx.notify(),
			_ => {}
		});
		Search {
			query,
			expanded: false,
			recent: vec!["Design".into(), "Sandra".into()],
			found: None,
			_query: subscription,
		}
	})
	.into()
}

struct Search {
	query: Entity<TextInputState>,
	expanded: bool,
	recent: Vec<SharedString>,
	found: Option<&'static str>,
	_query: Subscription,
}

impl Search {
	fn expand(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded;
		cx.notify();
	}

	fn submit(&mut self, text: SharedString, cx: &mut Context<Self>) {
		if !text.trim().is_empty() {
			self.recent.retain(|recent| *recent != text);
			self.recent.insert(0, text);
			self.recent.truncate(RECENT);
		}
		self.expand(false, cx);
	}

	fn results(&self, ui: &Ui, cx: &Context<Self>) -> Vec<ListItem> {
		let query = self.query.read(cx).text().to_lowercase();
		if query.is_empty() {
			return self
				.recent
				.iter()
				.enumerate()
				.map(|(index, recent)| {
					let text = recent.clone();
					ListItem::new(("recent", index), recent.clone())
						.leading(ui.icon(symbols::HISTORY))
						.on_click(cx.listener(move |search, _, _, cx| {
							search
								.query
								.update(cx, |query, cx| query.replace_text(text.clone(), cx));
						}))
				})
				.collect();
		}
		CONTACTS
			.iter()
			.enumerate()
			.filter(|(_, (name, team))| {
				name.to_lowercase().contains(&query) || team.to_lowercase().contains(&query)
			})
			.map(|(index, &(name, team))| {
				ListItem::new(("contact", index), name)
					.leading(ui.icon(symbols::ACCOUNT_CIRCLE))
					.supporting(team)
					.on_click(cx.listener(move |search, _, _, cx| {
						search.found = Some(name);
						search.submit(name.into(), cx);
					}))
			})
			.collect()
	}
}

impl Render for Search {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let empty = self.query.read(cx).text().is_empty();
		let trailing = if empty {
			IconButton::standard("voice", "Search by voice", symbols::MIC.svg())
		} else {
			let query = self.query.clone();
			IconButton::standard("clear", "Clear search", symbols::CLOSE.svg())
				.on_click(move |_, _, cx| query.update(cx, |query, cx| query.set_text("", cx)))
		};
		let bar = SearchBar::docked(
			"contacts",
			&self.query,
			self.expanded,
			cx.listener(|search, expanded: &bool, _, cx| search.expand(*expanded, cx)),
		)
		.w_full()
		.placeholder("Search contacts")
		.leading_icon(ui.icon(symbols::SEARCH))
		.trailing_icon(trailing)
		.children(self.results(&ui, cx));
		let found = self.found.map_or_else(
			|| "Search for a name or a team".to_owned(),
			|name| format!("Opened {name}"),
		);
		div().flex().flex_col().gap_y(px(28.)).child(ui.sample(
			"Docked search bar",
			"Tap the field to see recent searches, then type to find contacts. The search key keeps what was searched.",
			div().flex().flex_col().gap_y(px(12.)).child(bar).child(ui.status(found)),
		))
	}
}
