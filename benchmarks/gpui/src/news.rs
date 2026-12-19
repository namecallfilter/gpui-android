use gpui::android::{AccessibleElement, ListElement};
use gpui::components::{
	ColorScheme, FilterChip, IconButton, Scaffold, ShortNavigationBar, ShortNavigationBarItem, Tab,
	TabRow, Theme, TypeStyleExt,
};
use gpui::material_symbols::{BOOKMARK, CHECK, HOME, LABEL, MORE_VERT, SCHEDULE, SEARCH};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, FontWeight, ListAlignment, ListState, ReadGlobal, Stateful, Task, Window,
	div, list, px,
};

use crate::avatar::avatar;
use crate::content::{self, Story, Topic};
use crate::picture::{framed, picture};

const TABS: [(&str, Option<Topic>); 4] = [
	("Top Stories", None),
	("Tech", Some(Topic::Tech)),
	("Design", Some(Topic::Design)),
	("Science", Some(Topic::Science)),
];

const CHIPS: [&str; 3] = ["Latest", "Popular", "Saved"];
const CARD_EVERY: usize = 8;
const THUMBNAIL: f32 = 96.;
const ASPECT: f32 = 1.6;
const SERIF: &str = "serif";

#[derive(Debug, Clone, Copy)]
struct Entry {
	index: usize,
	story: &'static Story,
}

pub struct News {
	stories: Option<&'static [Story]>,
	tab: usize,
	listed: Vec<Entry>,
	chips: [bool; CHIPS.len()],
	saved: Vec<bool>,
	list: ListState,
	_load: Task<()>,
}

impl News {
	pub fn new(cx: &mut Context<Self>) -> Self {
		let load = cx.spawn(async move |news, cx| {
			let stories = cx
				.background_executor()
				.spawn(async { content::stories() })
				.await;
			// Ignore if the feed view was dropped while loading.
			let _ = news.update(cx, |news, cx| {
				news.stories = Some(stories);
				news.saved = vec![false; stories.len()];
				news.select(news.tab, cx);
			});
		});
		Self {
			stories: None,
			tab: 0,
			listed: Vec::new(),
			chips: [true, false, false],
			saved: Vec::new(),
			list: ListState::new(0, ListAlignment::Top, px(0.)),
			_load: load,
		}
	}

	pub fn has_loaded(&self) -> bool {
		self.stories.is_some()
	}

	fn select(&mut self, tab: usize, cx: &mut Context<Self>) {
		self.tab = tab;
		if let Some(stories) = self.stories {
			let (_, topic) = TABS[tab];
			self.listed = stories
				.iter()
				.enumerate()
				.map(|(index, story)| Entry { index, story })
				.filter(|entry| topic.is_none_or(|topic| entry.story.topic == topic))
				.collect();
			self.list.reset(self.listed.len() + 1);
		}
		cx.notify();
	}

	fn row(&self, item: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
		let row = match item.checked_sub(1) {
			None => self.chips(window, cx).into_any_element(),
			Some(at) if at.is_multiple_of(CARD_EVERY) => {
				self.card(self.listed[at], window, cx).into_any_element()
			}
			Some(at) => self
				.story_row(self.listed[at], window, cx)
				.into_any_element(),
		};
		// Block root stretches to list width; a flex root would shrink-wrap its content.
		div().child(row).into_any_element()
	}

	fn chips(&self, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let chips = CHIPS.iter().enumerate().map(|(at, &label)| {
			let on = self.chips[at];
			FilterChip::new(label, label, on)
				.when(on, |chip| chip.leading_icon(CHECK.svg()))
				.on_click(cx.listener(move |news, _, _, cx| {
					news.chips[at] = !news.chips[at];
					cx.notify();
				}))
		});
		div()
			.flex()
			.items_center()
			.gap(px(8.))
			.px(px(16.))
			.py(px(8.))
			.children(chips)
			.child(
				div()
					.flex_1()
					.flex()
					.justify_end()
					.type_style(theme.typography.label_medium)
					.text_color(scheme.on_surface_variant)
					.child(format!("{} stories", self.listed.len())),
			)
	}

	fn story_row(&self, entry: Entry, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		div()
			.id(("story", entry.index))
			.flex()
			.gap(px(16.))
			.px(px(16.))
			.py(px(12.))
			.child(
				div()
					.flex()
					.flex_col()
					.flex_1()
					.min_w(px(0.))
					.gap(px(6.))
					.child(overline(entry, &scheme, cx))
					.child(
						div()
							.font_family(SERIF)
							.type_style(theme.typography.title_medium)
							.font_weight(FontWeight::SEMIBOLD)
							.text_color(scheme.on_surface)
							.line_clamp(3)
							.text_ellipsis()
							.child(entry.story.title),
					)
					.child(self.byline(entry, window, cx)),
			)
			.child(
				picture(entry.story, &scheme)
					.flex_none()
					.size(px(THUMBNAIL))
					.rounded(theme.shapes.medium),
			)
	}

	fn card(&self, entry: Entry, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let cover = framed(entry.story, ASPECT, &scheme)
			.w_full()
			.rounded(theme.shapes.large);
		div()
			.id(("story", entry.index))
			.flex()
			.flex_col()
			.gap(px(10.))
			.px(px(16.))
			.pt(px(8.))
			.pb(px(12.))
			.child(cover)
			.child(overline(entry, &scheme, cx))
			.child(
				div()
					.font_family(SERIF)
					.type_style(typography.headline_small)
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(scheme.on_surface)
					.child(entry.story.title),
			)
			.child(
				div()
					.type_style(typography.body_medium)
					.text_color(scheme.on_surface_variant)
					.line_clamp(2)
					.text_ellipsis()
					.child(entry.story.dek),
			)
			.child(self.byline(entry, window, cx))
	}

	fn byline(&self, entry: Entry, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let saved = self.saved[entry.index];
		let (label, icon) = if saved {
			("Remove from saved", BOOKMARK.svg_filled())
		} else {
			("Save for later", BOOKMARK.svg())
		};
		let index = entry.index;
		div()
			.flex()
			.items_center()
			.gap(px(8.))
			.child(avatar(
				entry.story.initials(),
				entry.index,
				px(24.),
				window,
				cx,
			))
			.child(
				div()
					.flex_1()
					.min_w(px(0.))
					.type_style(typography.label_medium)
					.text_color(scheme.on_surface_variant)
					.line_clamp(1)
					.text_ellipsis()
					.child(entry.story.author),
			)
			.child(
				div()
					.flex()
					.items_center()
					.gap(px(4.))
					.px(px(8.))
					.py(px(2.))
					.rounded_full()
					.bg(scheme.secondary_container)
					.text_color(scheme.on_secondary_container)
					.type_style(typography.label_small)
					.child(
						SCHEDULE
							.svg()
							.size(px(14.))
							.text_color(scheme.on_secondary_container),
					)
					.child(format!("{} min", entry.story.minutes)),
			)
			.child(
				IconButton::standard(("bookmark", index), label, icon).on_click(cx.listener(
					move |news, _, _, cx| {
						news.saved[index] = !news.saved[index];
						cx.notify();
					},
				)),
			)
	}
}

fn overline(entry: Entry, scheme: &ColorScheme, cx: &App) -> Div {
	let typography = &Theme::global(cx).typography;
	div()
		.flex()
		.items_center()
		.gap(px(6.))
		.type_style(typography.label_medium)
		.when(entry.index.is_multiple_of(3), |line| {
			line.child(div().size(px(6.)).rounded_full().bg(scheme.primary))
		})
		.child(
			div()
				.text_color(scheme.primary)
				.font_weight(FontWeight::BOLD)
				.child(entry.story.topic.name().to_uppercase()),
		)
		.child(
			div()
				.text_color(scheme.on_surface_variant)
				.child(format!("· {}", entry.story.published)),
		)
}

impl Render for News {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let masthead = div()
			.flex()
			.items_center()
			.h(px(64.))
			.pl(px(16.))
			.pr(px(4.))
			.child(
				div()
					.flex_1()
					.font_family(SERIF)
					.type_style(typography.headline_small)
					.font_weight(FontWeight::BOLD)
					.text_color(scheme.on_surface)
					.child("Halftone"),
			)
			.child(IconButton::standard("search", "Search", SEARCH.svg()))
			.child(IconButton::standard(
				"more",
				"More options",
				MORE_VERT.svg(),
			));
		let tabs = TABS.iter().enumerate().map(|(at, &(name, _))| {
			Tab::new(name, name).on_click(cx.listener(move |news, _, _, cx| news.select(at, cx)))
		});
		let rows = cx.processor(|news: &mut Self, item, window, cx| news.row(item, window, cx));
		let navigation = ShortNavigationBar::new().items([
			ShortNavigationBarItem::new("for-you", "For you", HOME.svg(), true),
			ShortNavigationBarItem::new("topics", "Topics", LABEL.svg(), false),
			ShortNavigationBarItem::new("saved", "Saved", BOOKMARK.svg(), false),
		]);
		Scaffold::new()
			.bottom_bar(navigation)
			.child(masthead)
			.child(TabRow::primary("tabs", self.tab).tabs(tabs))
			.child(
				div().flex_1().min_h(px(0.)).test_tag("feed").child(
					list(self.list.clone(), rows)
						.row_height_estimate(px(120.))
						.size_full(),
				),
			)
	}
}
