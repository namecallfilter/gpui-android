use gpui::android::{AccessibleElement, ImageCachePolicy, ImageElement, RippleElement};
use gpui::components::{ColorScheme, IconButton, Theme, TypeStyleExt};
use gpui::material_symbols::{BOOKMARK, IMAGE, SCHEDULE};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, Img, ObjectFit,
	ReadGlobal, Rgba, Stateful, Svg, Window, div, img, px,
};

use crate::article::Article;
use crate::library::Library;

/// The family of the headlines, which Android draws in Noto Serif.
pub const SERIF: &str = "serif";

const THUMBNAIL: f32 = 96.;

/// The width of every story's picture over its height.
pub const ASPECT: f32 = 1.6;

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The story's picture, covering its element, with a placeholder while it loads and a tinted
/// stand-in if it cannot. The pictures are in the APK, so Coil keeps them in memory only.
pub fn picture(article: &Article, scheme: &ColorScheme) -> Img {
	let loading = scheme.surface_container_highest;
	let (fallback, icon) = (scheme.tertiary_container, scheme.on_tertiary_container);
	img(article.image.clone())
		.object_fit(ObjectFit::Cover)
		.cache_policy(ImageCachePolicy::Memory)
		.with_loading(move || div().size_full().bg(loading).into_any_element())
		.with_fallback(move || {
			div()
				.size_full()
				.flex()
				.items_center()
				.justify_center()
				.bg(fallback)
				.child(IMAGE.svg().size(px(32.)).text_color(icon))
				.into_any_element()
		})
}

/// The topic and date over a headline, with a dot before them while the story is unread.
pub fn overline(article: &Article, unread: bool, scheme: &ColorScheme, cx: &App) -> Div {
	let typography = &Theme::global(cx).typography;
	div()
		.flex()
		.items_center()
		.gap(px(6.))
		.type_style(typography.label_medium)
		.when(unread, |line| {
			line.child(div().size(px(6.)).rounded_full().bg(scheme.primary))
		})
		.child(
			div()
				.text_color(scheme.primary)
				.font_weight(FontWeight::BOLD)
				.child(article.topic.name().to_uppercase()),
		)
		.child(
			div()
				.text_color(scheme.on_surface_variant)
				.child(format!("· {}", article.published)),
		)
}

/// A pill with a clock and how long the story takes to read.
pub fn reading_badge(article: &Article, scheme: &ColorScheme, cx: &App) -> Div {
	let typography = &Theme::global(cx).typography;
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
		.child(article.reading_time())
}

/// The button that saves `article` for later, or takes it out of the saved stories, made by
/// `button` from its id, its label and its icon.
pub fn bookmark_button(
	article: &'static Article, library: &Entity<Library>,
	button: impl FnOnce(ElementId, &'static str, Svg) -> IconButton, cx: &App,
) -> IconButton {
	let saved = library.read(cx).is_saved(article);
	let (label, icon) = if saved {
		("Remove from saved", BOOKMARK.svg_filled())
	} else {
		("Save for later", BOOKMARK.svg())
	};
	let library = library.clone();
	button("bookmark".into(), label, icon).on_click(move |_, _, cx| {
		// The button is in the rows that open the story, which a click goes on to otherwise.
		cx.stop_propagation();
		library.update(cx, |library, cx| library.toggle_saved(article, cx));
	})
}

/// A row that opens `article`: its overline, its headline, its badge and bookmark, and its
/// thumbnail. A `selected` row, whose story the detail pane shows, is tinted.
pub fn story_row(
	article: &'static Article, selected: bool, library: &Entity<Library>, open: ClickHandler,
	window: &Window, cx: &App,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let unread = !library.read(cx).is_read(article);
	div()
		.id(article.slug)
		.test_tag(format!("story-{}", article.slug))
		.flex()
		.gap(px(16.))
		.mx(px(8.))
		.px(px(8.))
		.py(px(12.))
		.rounded(theme.shapes.large)
		.when(selected, |row| row.bg(scheme.secondary_container))
		.ripple(ripple(scheme.on_surface))
		.on_click(open)
		.child(
			div()
				.flex()
				.flex_col()
				.flex_1()
				.min_w(px(0.))
				.gap(px(6.))
				.child(overline(article, unread, &scheme, cx))
				.child(
					div()
						.font_family(SERIF)
						.type_style(theme.typography.title_medium)
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(scheme.on_surface)
						.line_clamp(3)
						.text_ellipsis()
						.child(article.title),
				)
				.child(
					div()
						.flex()
						.items_center()
						.justify_between()
						.child(reading_badge(article, &scheme, cx))
						.child(bookmark_button(article, library, IconButton::standard, cx)),
				),
		)
		.child(
			picture(article, &scheme)
				.flex_none()
				.size(px(THUMBNAIL))
				.rounded(theme.shapes.medium),
		)
}

/// The first story of a page, larger: its picture across the page over its overline, headline,
/// dek, byline, badge and bookmark.
pub fn lead_card(
	article: &'static Article, selected: bool, library: &Entity<Library>, open: ClickHandler,
	window: &Window, cx: &App,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let typography = &theme.typography;
	let unread = !library.read(cx).is_read(article);
	let mut cover = div()
		.w_full()
		.relative()
		.overflow_hidden()
		.rounded(theme.shapes.large)
		.child(picture(article, &scheme).absolute().inset_0().size_full());
	cover.style().aspect_ratio = Some(ASPECT);
	div()
		.id(article.slug)
		.test_tag(format!("story-{}", article.slug))
		.flex()
		.flex_col()
		.gap(px(10.))
		.mx(px(8.))
		.mt(px(4.))
		.p(px(8.))
		.rounded(theme.shapes.extra_large)
		.when(selected, |card| card.bg(scheme.secondary_container))
		.ripple(ripple(scheme.on_surface))
		.on_click(open)
		.child(cover)
		.child(
			div()
				.px(px(4.))
				.child(overline(article, unread, &scheme, cx)),
		)
		.child(
			div()
				.px(px(4.))
				.font_family(SERIF)
				.type_style(typography.headline_small)
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(scheme.on_surface)
				.child(article.title),
		)
		.child(
			div()
				.px(px(4.))
				.type_style(typography.body_medium)
				.text_color(scheme.on_surface_variant)
				.line_clamp(2)
				.text_ellipsis()
				.child(article.dek),
		)
		.child(
			div()
				.flex()
				.items_center()
				.gap(px(8.))
				.pl(px(4.))
				.child(
					div()
						.flex_1()
						.type_style(typography.label_large)
						.text_color(scheme.on_surface)
						.child(format!("By {}", article.author)),
				)
				.child(reading_badge(article, &scheme, cx))
				.child(bookmark_button(article, library, IconButton::standard, cx)),
		)
}

/// The title of a screen in the masthead's serif, over a line that says what it holds.
pub fn heading(title: &'static str, subtitle: &str, window: &Window, cx: &App) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	div()
		.flex()
		.flex_col()
		.gap(px(2.))
		.px(px(16.))
		.pt(px(12.))
		.pb(px(16.))
		.child(
			div()
				.font_family(SERIF)
				.type_style(theme.typography.headline_large)
				.font_weight(FontWeight::BOLD)
				.text_color(scheme.on_surface)
				.child(title),
		)
		.child(
			div()
				.type_style(theme.typography.body_medium)
				.text_color(scheme.on_surface_variant)
				.child(subtitle.to_owned()),
		)
}

/// A small picture for a search result or a saved story.
pub fn thumbnail(article: &Article, side: f32, window: &Window, cx: &App) -> AnyElement {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	picture(article, &scheme)
		.flex_none()
		.size(px(side))
		.rounded(theme.shapes.small)
		.into_any_element()
}

/// The color of a press on content in `content`'s color, Material's pressed state layer.
pub fn ripple(content: Rgba) -> Hsla {
	Hsla::from(content).opacity(0.1)
}
