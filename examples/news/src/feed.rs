use std::time::Duration;

use gpui::android::{
	AccessibleElement, AppExt, ListElement, RefreshEvent, TextInputEvent, TextInputState,
};
use gpui::components::{
	Carousel, FilterChip, IconButton, ListItem, PagerState, SearchBar, SizeClass, Tab, TabPager,
	Theme, TypeStyleExt, WindowSizeClass,
};
use gpui::material_symbols::{CHECK, CHECK_CIRCLE, CLOSE, SEARCH};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Context, Div, Entity, EventEmitter, FontWeight, Hsla, ListAlignment,
	ListState, ReadGlobal, Subscription, Window, black, div, list, px, white,
};

use crate::article::{Article, Topic, articles};
use crate::cards::{self, SERIF};
use crate::library::Library;

const REFRESH_TIME: Duration = Duration::from_millis(1200);
const MASTHEAD: f32 = 52.;
const SEARCH_ROOM: f32 = 68.;
const PICKS_HEIGHT: f32 = 156.;
const SUGGESTIONS: usize = 4;

/// A page of the pager: every story, or a topic's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
	TopStories,
	Topic(Topic),
}

pub const PAGES: [Page; 4] = [
	Page::TopStories,
	Page::Topic(Topic::Tech),
	Page::Topic(Topic::Design),
	Page::Topic(Topic::Science),
];

impl Page {
	fn name(self) -> &'static str {
		match self {
			Self::TopStories => "Top Stories",
			Self::Topic(topic) => topic.name(),
		}
	}

	fn includes(self, article: &Article) -> bool {
		match self {
			Self::TopStories => true,
			Self::Topic(topic) => article.topic == topic,
		}
	}

	/// Where the pager shows `topic`'s page.
	pub fn of(topic: Topic) -> usize {
		PAGES
			.iter()
			.position(|&page| page == Self::Topic(topic))
			.expect("every topic has a page")
	}
}

/// What the feed asks of the app.
#[derive(Debug, Clone, Copy)]
pub enum FeedEvent {
	Open(&'static Article),
	/// A refresh ended, and brought this many new stories.
	Refreshed(usize),
}

pub struct Feed {
	library: Entity<Library>,
	pager: Entity<PagerState>,
	lists: [ListState; PAGES.len()],
	query: Entity<TextInputState>,
	searching: bool,
	filters: Vec<Filter>,
	arrived: bool,
	refreshing: bool,
	shown: Option<&'static Article>,
	_subscriptions: [Subscription; 3],
}

impl EventEmitter<FeedEvent> for Feed {}

impl Feed {
	pub fn new(library: &Entity<Library>, cx: &mut Context<Self>) -> Self {
		let pager = cx.new(|cx| PagerState::new(0, cx));
		let query = cx.new(TextInputState::new);
		let subscriptions = [
			cx.observe(library, |feed, _, cx| {
				feed.sync_lists(cx);
				cx.notify();
			}),
			cx.observe(&pager, |feed, pager, cx| {
				let page = PAGES[pager.read(cx).current_page()];
				feed.prefetch(page, cx);
			}),
			cx.subscribe(&query, |feed, _, event, cx| match event {
				TextInputEvent::Changed => cx.notify(),
				TextInputEvent::Submit { .. } => {
					if let Some(&first) = feed.results(cx).first() {
						feed.open(first, cx);
					}
				}
				_ => {}
			}),
		];
		let feed = Self {
			library: library.clone(),
			pager,
			lists: PAGES.map(|_| ListState::new(0, ListAlignment::Top, px(0.))),
			query,
			searching: false,
			filters: Vec::new(),
			arrived: false,
			refreshing: false,
			shown: None,
			_subscriptions: subscriptions,
		};
		feed.sync_lists(cx);
		for article in articles().iter().filter(|article| article.featured) {
			cx.prefetch_image(article.image.clone());
		}
		feed
	}

	pub fn pager(&self) -> &Entity<PagerState> {
		&self.pager
	}

	/// Tints the row of the story that the detail pane shows.
	pub fn show(&mut self, shown: Option<&'static Article>, cx: &mut Context<Self>) {
		self.shown = shown;
		cx.notify();
	}

	fn stories(&self, page: Page, cx: &App) -> Vec<&'static Article> {
		let library = self.library.read(cx);
		articles()
			.iter()
			.filter(|article| self.arrived || !article.fresh)
			.filter(|article| page.includes(article))
			.filter(|article| {
				self.filters
					.iter()
					.all(|filter| filter.keeps(article, library))
			})
			.collect()
	}

	fn results(&self, cx: &App) -> Vec<&'static Article> {
		let query = self.query.read(cx).text().trim().to_lowercase();
		let shown = articles()
			.iter()
			.filter(|article| self.arrived || !article.fresh);
		if query.is_empty() {
			shown.take(SUGGESTIONS).collect()
		} else {
			shown.filter(|article| article.matches(&query)).collect()
		}
	}

	fn sync_lists(&self, cx: &App) {
		for (list, page) in self.lists.iter().zip(PAGES) {
			let rows = self.stories(page, cx).len() + 2;
			if list.item_count() != rows {
				list.reset(rows);
			}
		}
	}

	fn prefetch(&self, page: Page, cx: &App) {
		for article in self.stories(page, cx) {
			cx.prefetch_image(article.image.clone());
		}
	}

	fn open(&mut self, article: &'static Article, cx: &mut Context<Self>) {
		self.searching = false;
		cx.emit(FeedEvent::Open(article));
		cx.notify();
	}

	fn refresh(&mut self, cx: &mut Context<Self>) {
		if self.refreshing {
			return;
		}
		self.refreshing = true;
		if !self.arrived {
			for article in articles().iter().filter(|article| article.fresh) {
				cx.prefetch_image(article.image.clone());
			}
		}
		cx.spawn(async move |feed, cx| {
			cx.background_executor().timer(REFRESH_TIME).await;
			feed.update(cx, Self::refreshed)
		})
		.detach_and_log_err(cx);
		cx.notify();
	}

	fn refreshed(&mut self, cx: &mut Context<Self>) {
		self.refreshing = false;
		let mut brought = 0;
		if !self.arrived {
			let before = PAGES.map(|page| self.stories(page, cx).len());
			self.arrived = true;
			for ((list, page), before) in self.lists.iter().zip(PAGES).zip(before) {
				let added = self.stories(page, cx).len() - before;
				list.splice(1..1, added);
			}
			brought = articles().iter().filter(|article| article.fresh).count();
		}
		cx.emit(FeedEvent::Refreshed(brought));
		cx.notify();
	}

	fn toggle_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
		if let Some(at) = self.filters.iter().position(|&on| on == filter) {
			self.filters.remove(at);
		} else {
			self.filters.push(filter);
		}
		self.sync_lists(cx);
		cx.notify();
	}

	fn row(
		&mut self, page: Page, index: usize, window: &mut Window, cx: &mut Context<Self>,
	) -> AnyElement {
		let stories = self.stories(page, cx);
		let row = match index.checked_sub(1).map(|at| stories.get(at)) {
			None => self.filters(stories.len(), window, cx).into_any_element(),
			Some(None) => end(page, stories.is_empty(), window, cx).into_any_element(),
			Some(Some(&article)) => {
				let open =
					Box::new(cx.listener(move |feed: &mut Self, _, _, cx| feed.open(article, cx)));
				let selected = self.shown.is_some_and(|shown| shown.slug == article.slug);
				let card = if index == 1 {
					cards::lead_card
				} else {
					cards::story_row
				};
				card(article, selected, &self.library, open, window, cx).into_any_element()
			}
		};
		// A list lays an item whose root is a flex container out as wide as what it shows, and
		// one whose root is a block as wide as the list.
		div().child(row).into_any_element()
	}

	fn filters(&self, count: usize, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let chips = [Filter::Unread, Filter::Saved].map(|filter| {
			let on = self.filters.contains(&filter);
			FilterChip::new(filter.label(), filter.label(), on)
				.when(on, |chip| chip.leading_icon(CHECK.svg()))
				.on_click(cx.listener(move |feed, _, _, cx| feed.toggle_filter(filter, cx)))
		});
		let stories = if count == 1 { "story" } else { "stories" };
		div()
			.flex()
			.items_center()
			.gap(px(8.))
			.px(px(16.))
			.children(chips)
			.child(
				div()
					.flex_1()
					.flex()
					.justify_end()
					.type_style(theme.typography.label_medium)
					.text_color(scheme.on_surface_variant)
					.child(format!("{count} {stories}")),
			)
	}

	fn picks(&self, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let picks = articles()
			.iter()
			.filter(|article| article.featured && (self.arrived || !article.fresh))
			.map(|article| {
				div()
					.id(article.slug)
					.test_tag(format!("pick-{}", article.slug))
					.accessibility(|a| a.label(article.title))
					.relative()
					.size_full()
					.on_click(cx.listener(move |feed: &mut Self, _, _, cx| feed.open(article, cx)))
					.child(
						cards::picture(article, &scheme)
							.absolute()
							.inset_0()
							.size_full(),
					)
					// The carousel shows only the middle of an item that is not the large one, so a
					// headline would show as a few letters there: the topic is at the corner instead.
					.child(
						div()
							.absolute()
							.top(px(12.))
							.left(px(12.))
							.px(px(10.))
							.py(px(4.))
							.rounded_full()
							.bg(black().opacity(0.55))
							.text_color(white())
							.type_style(typography.label_medium)
							.font_weight(FontWeight::BOLD)
							.child(article.topic.name().to_uppercase()),
					)
			});
		div()
			.flex()
			.flex_col()
			.gap(px(8.))
			.pb(px(8.))
			.child(
				div()
					.px(px(16.))
					.type_style(typography.title_medium)
					.text_color(scheme.on_surface)
					.child("Editor’s picks"),
			)
			.child(
				Carousel::centered_hero("picks", None)
					.item_spacing(px(8.))
					.mx(px(16.))
					.h(px(PICKS_HEIGHT))
					.children(picks),
			)
	}

	fn search(&self, window: &Window, cx: &Context<Self>) -> SearchBar {
		let scheme = Theme::global(cx).colors.scheme(window);
		let typed = !self.query.read(cx).text().is_empty();
		let results: Vec<AnyElement> = self
			.results(cx)
			.into_iter()
			.map(|article| {
				ListItem::new(article.slug, article.title)
					.overline(article.topic.name())
					.supporting(format!("{} · {}", article.author, article.reading_time()))
					.leading(cards::thumbnail(article, 56., window, cx))
					.on_click(cx.listener(move |feed: &mut Self, _, _, cx| feed.open(article, cx)))
					.into_any_element()
			})
			.collect();
		let none = results.is_empty().then(|| {
			ListItem::new("no-results", "No stories match")
				.supporting("Try a topic, a writer or a word from a headline.")
		});
		let query = self.query.clone();
		SearchBar::docked(
			"search",
			&self.query,
			self.searching,
			cx.listener(|feed, expanded: &bool, _, cx| {
				feed.searching = *expanded;
				cx.notify();
			}),
		)
		.placeholder("Search stories, topics and writers")
		.leading_icon(SEARCH.svg().size(px(24.)).text_color(scheme.on_surface))
		.when(typed, |bar| {
			bar.trailing_icon(
				IconButton::standard("clear", "Clear search", CLOSE.svg())
					.on_click(move |_, _, cx| query.update(cx, |query, cx| query.set_text("", cx))),
			)
		})
		.w_full()
		.max_w(px(720.))
		.children(results)
		.children(none)
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
	Unread,
	Saved,
}

impl Filter {
	fn label(self) -> &'static str {
		match self {
			Self::Unread => "Unread",
			Self::Saved => "Saved",
		}
	}

	fn keeps(self, article: &Article, library: &Library) -> bool {
		match self {
			Self::Unread => !library.is_read(article),
			Self::Saved => library.is_saved(article),
		}
	}
}

fn end(page: Page, empty: bool, window: &Window, cx: &App) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let (title, text) = if empty {
		(
			"Nothing to show",
			format!(
				"No {} stories match these filters. Turn one off to see more.",
				page.name()
			),
		)
	} else {
		(
			"You’re all caught up",
			"Pull down to check for new stories.".to_owned(),
		)
	};
	div()
		.flex()
		.flex_col()
		.items_center()
		.gap(px(4.))
		.px(px(32.))
		.pt(px(24.))
		.pb(px(32.))
		.text_color(scheme.on_surface_variant)
		.child(CHECK_CIRCLE.svg().size(px(28.)).text_color(scheme.primary))
		.child(
			div()
				.type_style(theme.typography.title_small)
				.text_color(scheme.on_surface)
				.child(title),
		)
		.child(
			div()
				.type_style(theme.typography.body_small)
				.text_center()
				.child(text),
		)
}

impl Render for Feed {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let tall_enough = WindowSizeClass::of(window).height != SizeClass::Compact;
		// A short window keeps its height for the stories, and the list pane beside a story is too
		// narrow for four fixed tabs.
		let masthead_height = if tall_enough { MASTHEAD } else { 0. };
		let tabs = if crate::two_pane(window) {
			TabPager::primary_scrollable
		} else {
			TabPager::primary
		};
		let pages = PAGES.iter().zip(&self.lists).map(|(&page, state)| {
			let rows = cx.processor(move |feed: &mut Self, index, window, cx| {
				feed.row(page, index, window, cx)
			});
			div()
				.size_full()
				.test_tag(format!("page-{}", page.name()))
				.child(
					list(state.clone(), rows)
						.row_height_estimate(px(120.))
						.on_refresh(cx.listener(|feed, _: &RefreshEvent, _, cx| feed.refresh(cx)))
						.refreshing(self.refreshing)
						.animated()
						.size_full(),
				)
		});
		let masthead = div()
			.flex()
			.items_center()
			.h(px(MASTHEAD))
			.px(px(16.))
			.font_family(SERIF)
			.type_style(typography.headline_small)
			.font_weight(FontWeight::BOLD)
			.text_color(scheme.on_surface)
			.child("Halftone");
		div()
			.relative()
			.flex()
			.flex_col()
			.size_full()
			.when(tall_enough, |feed| feed.child(masthead))
			// The search bar lies over this room, so that its results hang over the feed.
			.child(div().flex_none().h(px(SEARCH_ROOM)))
			.when(tall_enough, |feed| feed.child(self.picks(window, cx)))
			.child(
				tabs("topics", &self.pager)
					.tabs(PAGES.map(|page| Tab::new(page.name(), page.name())))
					.children(pages)
					.flex_1()
					.min_h(px(0.)),
			)
			.when(self.searching, |feed| {
				feed.child(
					div()
						.id("scrim")
						.absolute()
						.inset_0()
						.bg(Hsla::from(scheme.scrim).opacity(0.32))
						.on_click(cx.listener(|feed, _, _, cx| {
							feed.searching = false;
							cx.notify();
						})),
				)
			})
			.child(
				div()
					.test_tag("search")
					.absolute()
					.top(px(masthead_height))
					.left(px(16.))
					.right(px(16.))
					.flex()
					.justify_center()
					.child(self.search(window, cx)),
			)
	}
}
