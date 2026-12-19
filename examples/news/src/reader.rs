use gpui::android::{
	AccessibleElement, AppExt, Bound, DrivenElement, DrivenValue, SafeAreaElement, Share, Sides,
	StyledExt,
};
use gpui::components::{Divider, IconButton, SizeClass, Theme, TypeStyleExt, WindowSizeClass};
use gpui::material_symbols::{ARROW_BACK, FULLSCREEN, SHARE};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, Context, Div, Entity, EventEmitter, FontWeight, Hsla, ReadGlobal,
	ScrollHandle, Subscription, Window, black, div, px, white,
};

use crate::article::{Article, Block, articles};
use crate::cards::{self, SERIF};
use crate::library::Library;

const HERO: f32 = 300.;
const SHORT_HERO: f32 = 180.;
const BAR: f32 = 64.;
const BAR_FADE: f32 = 72.;
const PARALLAX: f32 = 0.4;
const MEASURE: f32 = 680.;
const MORE: usize = 2;

/// What a reader asks of the app.
#[derive(Debug, Clone, Copy)]
pub enum ReaderEvent {
	Close,
	/// Show the story's picture full screen.
	Zoom,
	Open(&'static Article),
}

pub struct Reader {
	article: &'static Article,
	library: Entity<Library>,
	scroll: ScrollHandle,
	scrolled: Entity<DrivenValue>,
	_library: Subscription,
}

impl EventEmitter<ReaderEvent> for Reader {}

impl Reader {
	pub fn new(
		article: &'static Article, library: &Entity<Library>, cx: &mut Context<Self>,
	) -> Self {
		let scroll = ScrollHandle::new();
		let scrolled = cx.new(|cx| DrivenValue::scroll_offset(&scroll, Axis::Vertical, cx));
		Self {
			article,
			library: library.clone(),
			scroll,
			scrolled,
			_library: cx.observe(library, |_, _, cx| cx.notify()),
		}
	}

	pub fn article(&self) -> &'static Article {
		self.article
	}

	fn share(&self, cx: &mut Context<Self>) {
		let article = self.article;
		let text = format!("{}\n{}", article.title, article.link());
		let share = cx.call_host(&Share::text(&text));
		cx.spawn(async move |_, _| share.await)
			.detach_and_log_err(cx);
	}

	fn top_bar(&self, hero: f32, full_screen: bool, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let covered = hero - BAR;
		let container = Hsla::from(scheme.surface_container);
		let action = |button: IconButton| div().flex_none().child(button);
		let row = div()
			.flex()
			.items_center()
			.gap(px(4.))
			.h(px(BAR))
			.px(px(4.))
			.bind(
				&self.scrolled,
				Bound::background([
					(covered - BAR_FADE, container.opacity(0.)),
					(covered, container),
				]),
			)
			.when(full_screen, |row| {
				row.child(action(
					IconButton::tonal("back", "Back", ARROW_BACK.svg().auto_mirrored())
						.on_click(cx.listener(|_, _, _, cx| cx.emit(ReaderEvent::Close))),
				))
			})
			.child(
				div()
					.flex_1()
					.min_w(px(0.))
					.px(px(8.))
					.font_family(SERIF)
					.type_style(theme.typography.title_medium)
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(scheme.on_surface)
					.line_clamp(1)
					.text_ellipsis()
					.bind(
						&self.scrolled,
						Bound::opacity([(covered - 8., 0.), (covered + 24., 1.)]),
					)
					.child(self.article.title),
			)
			.child(action(
				IconButton::tonal("share", "Share", SHARE.svg())
					.on_click(cx.listener(|reader, _, _, cx| reader.share(cx))),
			))
			.child(action(cards::bookmark_button(
				self.article,
				&self.library,
				IconButton::tonal,
				cx,
			)));
		div()
			.absolute()
			.top_0()
			.left_0()
			.right_0()
			.occlude()
			.when(full_screen, |bar| {
				bar.child(div().safe_area_padding_at(Sides::TOP).bind(
					&self.scrolled,
					Bound::background([
						(covered - BAR_FADE, Hsla::from(scheme.surface)),
						(covered, container),
					]),
				))
			})
			.child(row.when(full_screen, |row| {
				row.safe_area_padding_at(Sides::LEFT | Sides::RIGHT)
			}))
	}

	fn hero(&self, hero: f32, window: &Window, cx: &Context<Self>) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		div()
			.id("hero")
			.test_tag("hero")
			.relative()
			.flex_none()
			.w_full()
			.h(px(hero))
			.overflow_hidden()
			.accessibility(|a| a.label("Picture, full screen"))
			.on_click(cx.listener(|_, _, _, cx| cx.emit(ReaderEvent::Zoom)))
			.child(
				cards::picture(self.article, &scheme)
					.absolute()
					.inset_0()
					.size_full()
					.bind(
						&self.scrolled,
						Bound::translate_y([(0., px(0.)), (hero, px(hero * PARALLAX))]),
					),
			)
			.child(
				div()
					.absolute()
					.right(px(12.))
					.bottom(px(12.))
					.size(px(36.))
					.flex()
					.items_center()
					.justify_center()
					.rounded_full()
					.bg(black().opacity(0.45))
					.child(FULLSCREEN.svg().size(px(20.)).text_color(white())),
			)
	}

	fn byline(&self, window: &Window, cx: &App) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let article = self.article;
		let initials: String = article
			.author
			.split_whitespace()
			.filter_map(|name| name.chars().next())
			.collect();
		div()
			.flex()
			.items_center()
			.gap(px(12.))
			.child(
				div()
					.flex_none()
					.size(px(40.))
					.flex()
					.items_center()
					.justify_center()
					.rounded_full()
					.bg(scheme.tertiary_container)
					.text_color(scheme.on_tertiary_container)
					.type_style(theme.typography.title_small)
					.child(initials),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.child(
						div()
							.type_style(theme.typography.label_large)
							.text_color(scheme.on_surface)
							.child(format!("By {}", article.author)),
					)
					.child(
						div()
							.type_style(theme.typography.label_medium)
							.text_color(scheme.on_surface_variant)
							.child(format!(
								"{} · {}",
								article.published,
								article.reading_time()
							)),
					),
			)
	}

	fn block(block: Block, window: &Window, cx: &App) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		match block {
			Block::Paragraph(text) => div()
				.font_family(SERIF)
				.text_size(px(17.))
				.line_height(px(28.))
				.text_color(scheme.on_surface)
				.child(text),
			Block::Heading(text) => div()
				.pt(px(8.))
				.type_style(typography.title_large)
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(scheme.on_surface)
				.child(text),
			Block::Quote { text, by } => div()
				.flex()
				.flex_col()
				.gap(px(8.))
				.my(px(8.))
				.pl(px(20.))
				.border_l(px(4.))
				.border_color(scheme.primary)
				.child(
					div()
						.font_family(SERIF)
						.italic()
						.type_style(typography.headline_small)
						.text_color(scheme.primary)
						.child(format!("“{text}”")),
				)
				.when(!by.is_empty(), |quote| {
					quote.child(
						div()
							.type_style(typography.label_large)
							.text_color(scheme.on_surface_variant)
							.child(format!("— {by}")),
					)
				}),
		}
	}

	fn more(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
		let article = self.article;
		articles()
			.iter()
			.filter(|other| {
				other.topic == article.topic && other.slug != article.slug && !other.fresh
			})
			.take(MORE)
			.map(|other| {
				let open =
					Box::new(cx.listener(move |_, _, _, cx| cx.emit(ReaderEvent::Open(other))));
				cards::story_row(other, false, &self.library, open, window, cx).into_any_element()
			})
			.collect()
	}
}

impl Render for Reader {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let article = self.article;
		let full_screen = !crate::two_pane(window);
		let hero = if WindowSizeClass::of(window).height == SizeClass::Compact {
			SHORT_HERO
		} else {
			HERO
		};
		let story = div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.w_full()
			.max_w(px(MEASURE))
			.px(px(20.))
			.pt(px(12.))
			.child(
				div()
					.type_style(typography.body_small)
					.italic()
					.text_color(scheme.on_surface_variant)
					.child(article.caption),
			)
			.child(
				div()
					.pt(px(8.))
					.type_style(typography.label_large)
					.font_weight(FontWeight::BOLD)
					.text_color(scheme.primary)
					.child(article.topic.name().to_uppercase()),
			)
			.child(
				div()
					.test_tag("headline")
					.font_family(SERIF)
					.type_style(typography.headline_large)
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(scheme.on_surface)
					.child(article.title),
			)
			.child(
				div()
					.type_style(typography.title_medium)
					.font_weight(FontWeight::NORMAL)
					.text_color(scheme.on_surface_variant)
					.child(article.dek),
			)
			.child(self.byline(window, cx))
			.child(Divider::horizontal())
			.children(
				article
					.body
					.iter()
					.map(|&block| Self::block(block, window, cx)),
			)
			.child(Divider::horizontal())
			.child(
				div()
					.type_style(typography.title_medium)
					.text_color(scheme.on_surface)
					.child(format!("More in {}", article.topic.name())),
			);
		div()
			.relative()
			.size_full()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.child(
				div()
					.id("story")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&self.scroll)
					.when(full_screen, |page| {
						page.safe_area_padding_at(Sides::TOP | Sides::LEFT | Sides::RIGHT)
					})
					.child(self.hero(hero, window, cx))
					.child(div().flex().justify_center().child(story))
					.child(
						div()
							.flex()
							.flex_col()
							.w_full()
							.max_w(px(MEASURE + 16.))
							.mx_auto()
							.pt(px(4.))
							.pb(px(24.))
							.children(self.more(window, cx))
							.when(full_screen, |more| more.safe_area_padding_at(Sides::BOTTOM)),
					),
			)
			.child(self.top_bar(hero, full_screen, window, cx))
	}
}
