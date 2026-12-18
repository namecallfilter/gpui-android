use gpui::android::{TextInputEvent, TextInputState};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, SharedString, Subscription, Window, div, px, svg};
use gpui_android_components::{ListItem, SearchBar};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Search bars",
	view,
};

const FRUITS: [&str; 8] = [
	"Apple", "Apricot", "Banana", "Cherry", "Grape", "Mango", "Orange", "Pear",
];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx: &mut Context<SearchBars>| {
		let query = cx.new(TextInputState::new);
		let submitted = cx.subscribe(&query, |bars, _, event, cx| {
			if let TextInputEvent::Submit { text } = event {
				bars.searched = Some(text.clone());
				bars.expanded = false;
				cx.notify();
			}
		});
		SearchBars {
			query,
			expanded: false,
			searched: None,
			_submitted: submitted,
		}
	})
	.into()
}

struct SearchBars {
	query: Entity<TextInputState>,
	expanded: bool,
	searched: Option<SharedString>,
	_submitted: Subscription,
}

impl Render for SearchBars {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let typed = self.query.read(cx).text().to_lowercase();
		let results = FRUITS
			.into_iter()
			.filter(|fruit| fruit.to_lowercase().contains(&typed))
			.map(|fruit| {
				ListItem::new(fruit, fruit).on_click(cx.listener(move |bars, _, _, cx| {
					bars.query
						.update(cx, |state, cx| state.replace_text(fruit, cx));
					bars.searched = Some(fruit.into());
					bars.expanded = false;
					cx.notify();
				}))
			});
		let search = SearchBar::docked(
			"fruits",
			&self.query,
			self.expanded,
			cx.listener(|bars, expanded: &bool, _, cx| {
				bars.expanded = *expanded;
				cx.notify();
			}),
		)
		.placeholder("Search fruits")
		.leading_icon(svg().path("icons/search.svg"))
		.children(results);
		let expanded = if self.expanded {
			"expanded"
		} else {
			"collapsed"
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(search)
			.child(format!("Search bar: {expanded}"))
			.child(format!(
				"Searched: {}",
				self.searched
					.as_ref()
					.map_or("nothing", SharedString::as_str)
			))
	}
}
