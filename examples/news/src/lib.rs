//! Halftone, an adaptive Material 3 news reader with topic feeds, an editor's picks carousel, a
//! collapsing-hero reader, a pinch-to-zoom lightbox, and persisted saved stories. Adapts between
//! a phone navigation bar and a two-pane list-detail layout on expanded screens.

mod article;
mod cards;
mod feed;
mod library;
mod lightbox;
mod reader;
mod saved;
mod topics;

#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::android::{
	AccessibleElement, Animated, BackHandlingElement, CubicBezier, SystemBarIcons, Timing,
	TransitionElement, WindowExt,
};
use gpui::components::{
	ListDetailPaneScaffold, NavigationSuite, NavigationSuiteItem, NavigationSuiteType, Scaffold,
	SizeClass, SnackbarDuration, SnackbarHost, SnackbarHostState, SnackbarResult, SnackbarVisuals,
	Theme, TypeStyleExt, WindowSizeClass,
};
use gpui::material_symbols::{BOOKMARK, CLOSE, DESCRIPTION, HOME, LABEL, MaterialSymbols};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, Entity, FontWeight, ReadGlobal, Result, Subscription, Svg,
	Window, WindowAppearance, WindowHandle, WindowOptions, div, px,
};

use crate::article::{Article, Topic};
use crate::cards::ClickHandler;
use crate::feed::{Feed, FeedEvent, Page};
use crate::library::{Library, LibraryEvent};
use crate::lightbox::{Close, Lightbox};
use crate::reader::{Reader, ReaderEvent};

#[gpui::android::main]
fn main() {
	Application::new().with_assets(MaterialSymbols).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// How a story, or its picture, fades in over what was on the screen: in 250 ms, with Material's
/// emphasized decelerate easing.
#[must_use]
pub fn fade_in() -> Timing {
	Timing::tween(
		Duration::from_millis(250),
		CubicBezier::new(0.05, 0.7, 0.1, 1.),
	)
}

/// Whether the window has room for the list beside the story that is open, as the list-detail
/// pane scaffold lays them out.
pub fn two_pane(window: &Window) -> bool {
	WindowSizeClass::of(window).width == SizeClass::Expanded
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination {
	ForYou,
	Saved,
	Topics,
}

type Action = Box<dyn FnOnce(&mut News, &mut Context<News>)>;

struct Opened {
	reader: Entity<Reader>,
	_events: Subscription,
}

/// The app's window.
pub struct News {
	destination: Destination,
	library: Entity<Library>,
	feed: Entity<Feed>,
	opened: Option<Opened>,
	lightbox: Option<(Entity<Lightbox>, Subscription)>,
	snackbars: Entity<SnackbarHostState>,
	_subscriptions: [Subscription; 3],
}

impl News {
	fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let library = cx.new(Library::new);
		let feed = cx.new(|cx| Feed::new(&library, cx));
		let subscriptions = [
			cx.subscribe_in(&feed, window, |news, _, event, window, cx| match *event {
				FeedEvent::Open(article) => news.open(article, window, cx),
				FeedEvent::Refreshed(0) => news.announce("You’re up to date", None, cx),
				FeedEvent::Refreshed(new) => {
					news.announce(&format!("{new} new stories at the top"), None, cx);
				}
			}),
			cx.subscribe_in(
				&library,
				window,
				|news, _, event, window, cx| match *event {
					LibraryEvent::Saved => {
						let covered = !two_pane(window);
						let view: Action = Box::new(move |news, cx| {
							if covered {
								news.close(cx);
							}
							news.go(Destination::Saved, cx);
						});
						news.announce("Saved for later", Some(("View", view)), cx);
					}
					LibraryEvent::Removed(article) => {
						let undo: Action = Box::new(move |news, cx| {
							news.library
								.update(cx, |library, cx| library.toggle_saved(article, cx));
						});
						news.announce("Removed from saved", Some(("Undo", undo)), cx);
					}
				},
			),
			cx.observe_window_appearance(window, |news, window, _| news.follow_appearance(window)),
		];
		let news = Self {
			destination: Destination::ForYou,
			library,
			feed,
			opened: None,
			lightbox: None,
			snackbars: cx.new(|_| SnackbarHostState::default()),
			_subscriptions: subscriptions,
		};
		news.follow_appearance(window);
		news
	}

	fn shown(&self, cx: &App) -> Option<&'static Article> {
		Some(self.opened.as_ref()?.reader.read(cx).article())
	}

	fn open(&mut self, article: &'static Article, window: &mut Window, cx: &mut Context<Self>) {
		self.library
			.update(cx, |library, cx| library.mark_read(article, cx));
		let reader = cx.new(|cx| Reader::new(article, &self.library, cx));
		let events = cx.subscribe_in(
			&reader,
			window,
			|news, reader, event, window, cx| match *event {
				ReaderEvent::Close => news.close(cx),
				ReaderEvent::Open(other) => news.open(other, window, cx),
				ReaderEvent::Zoom => {
					let article = reader.read(cx).article();
					news.zoom(article, window, cx);
				}
			},
		);
		self.opened = Some(Opened {
			reader,
			_events: events,
		});
		self.feed
			.update(cx, |feed, cx| feed.show(Some(article), cx));
		cx.notify();
	}

	fn close(&mut self, cx: &mut Context<Self>) {
		self.opened = None;
		self.feed.update(cx, |feed, cx| feed.show(None, cx));
		cx.notify();
	}

	fn zoom(&mut self, article: &'static Article, window: &mut Window, cx: &mut Context<Self>) {
		let lightbox = cx.new(|cx| Lightbox::new(article, window, cx));
		let closed = cx.subscribe_in(&lightbox, window, |news, _, _: &Close, window, cx| {
			news.lightbox = None;
			news.follow_appearance(window);
			cx.notify();
		});
		self.lightbox = Some((lightbox, closed));
		window.set_status_bar_icons(SystemBarIcons::Light);
		window.set_navigation_bar_icons(SystemBarIcons::Light);
		cx.notify();
	}

	fn go(&mut self, destination: Destination, cx: &mut Context<Self>) {
		self.destination = destination;
		cx.notify();
	}

	fn choose(&mut self, topic: Topic, cx: &mut Context<Self>) {
		let pager = self.feed.read(cx).pager().clone();
		pager.update(cx, |pager, cx| pager.scroll_to_page(Page::of(topic), cx));
		self.go(Destination::ForYou, cx);
	}

	fn announce(
		&mut self, message: &str, action: Option<(&'static str, Action)>, cx: &mut Context<Self>,
	) {
		let mut visuals =
			SnackbarVisuals::new(message.to_owned()).duration(SnackbarDuration::Short);
		if let Some((label, _)) = &action {
			visuals = visuals
				.action_label(*label)
				.duration(SnackbarDuration::Long);
		}
		let shown = self
			.snackbars
			.update(cx, |snackbars, cx| snackbars.show(visuals, cx));
		cx.spawn(async move |news, cx| {
			let result = shown.await;
			match action {
				Some((_, act)) if result == SnackbarResult::ActionPerformed => {
					news.update(cx, |news, cx| act(news, cx))
				}
				_ => Ok(()),
			}
		})
		.detach_and_log_err(cx);
	}

	fn follow_appearance(&self, window: &mut Window) {
		if self.lightbox.is_some() {
			return;
		}
		let icons = match window.appearance() {
			WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
			WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
		};
		window.set_status_bar_icons(icons);
		window.set_navigation_bar_icons(icons);
	}

	fn navigation(&self, window: &Window, cx: &Context<Self>) -> NavigationSuite {
		let suite_type = if WindowSizeClass::of(window).width == SizeClass::Compact {
			NavigationSuiteType::ShortNavigationBarCompact
		} else {
			NavigationSuiteType::WideNavigationRailCollapsed
		};
		let item = |id: &'static str, label: &'static str, icon: Svg, destination| {
			NavigationSuiteItem::new(id, label, icon, self.destination == destination)
				.on_click(cx.listener(move |news, _, _, cx| news.go(destination, cx)))
		};
		NavigationSuite::new("destinations")
			.suite_type(suite_type)
			.items([
				item("for-you", "For You", HOME.svg(), Destination::ForYou),
				item("saved", "Saved", BOOKMARK.svg(), Destination::Saved),
				item("topics", "Topics", LABEL.svg(), Destination::Topics),
			])
	}

	fn list(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
		match self.destination {
			Destination::ForYou => self.feed.clone().into_any_element(),
			Destination::Saved => {
				let open = |article| -> ClickHandler {
					Box::new(cx.listener(move |news, _, window, cx| news.open(article, window, cx)))
				};
				let browse =
					Box::new(cx.listener(|news, _, _, cx| news.go(Destination::ForYou, cx)));
				saved::screen(&self.library, self.shown(cx), &open, browse, window, cx)
					.into_any_element()
			}
			Destination::Topics => {
				let choose = |topic| -> ClickHandler {
					Box::new(cx.listener(move |news, _, _, cx| news.choose(topic, cx)))
				};
				topics::screen(&choose, window, cx).into_any_element()
			}
		}
	}
}

fn nothing_open(window: &Window, cx: &App) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	div()
		.size_full()
		.flex()
		.flex_col()
		.items_center()
		.justify_center()
		.gap(px(12.))
		.p(px(32.))
		.child(
			div()
				.size(px(96.))
				.flex()
				.items_center()
				.justify_center()
				.rounded_full()
				.bg(scheme.tertiary_container)
				.child(
					DESCRIPTION
						.svg()
						.size(px(40.))
						.text_color(scheme.on_tertiary_container),
				),
		)
		.child(
			div()
				.font_family(cards::SERIF)
				.type_style(theme.typography.headline_small)
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(scheme.on_surface)
				.child("Pick a story"),
		)
		.child(
			div()
				.type_style(theme.typography.body_medium)
				.text_color(scheme.on_surface_variant)
				.text_center()
				.child("Stories you open from the list appear here, with room to read."),
		)
}

impl Render for News {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let two_pane = two_pane(window);
		let reader = self.opened.as_ref().map(|opened| opened.reader.clone());
		let over_list = reader.clone().filter(|_| !two_pane);
		// The snackbars show over the scaffold, or over the story that covers it, but not over the
		// lightbox.
		let snackbars = self
			.lightbox
			.is_none()
			.then(|| SnackbarHost::new("snackbars", self.snackbars.clone(), CLOSE.svg()));
		let (scaffold_snackbars, reader_snackbars) = if over_list.is_some() {
			(None, snackbars)
		} else {
			(snackbars, None)
		};
		let detail = two_pane.then(|| {
			let shown = reader.map_or_else(
				|| nothing_open(window, cx).into_any_element(),
				Entity::into_any_element,
			);
			div().size_full().pr(px(16.)).pb(px(16.)).child(
				div()
					.size_full()
					.overflow_hidden()
					.rounded(theme.shapes.extra_large)
					.border(px(1.))
					.border_color(scheme.outline_variant)
					.bg(scheme.surface)
					.child(shown),
			)
		});
		let panes = ListDetailPaneScaffold::new(self.list(window, cx))
			.when_some(detail, ListDetailPaneScaffold::detail);
		let scaffold = Scaffold::new()
			.type_style(theme.typography.body_large)
			.navigation(self.navigation(window, cx))
			.when_some(scaffold_snackbars, Scaffold::snackbar_host)
			.when(over_list.is_some(), Styled::invisible)
			.child(panes);
		div()
			.relative()
			.size_full()
			.child(scaffold)
			.when_some(over_list, |root, reader| {
				root.child(
					div()
						.id("reading")
						.test_tag("reading")
						.absolute()
						.inset_0()
						.transition(Animated::Opacity, fade_in())
						.entrance(|style| style.opacity(0.))
						.on_back(cx.listener(|news, _, _, cx| news.close(cx)))
						.child(reader),
				)
			})
			.children(reader_snackbars)
			.when_some(self.lightbox.as_ref(), |root, (lightbox, _)| {
				root.child(lightbox.clone())
			})
	}
}

/// Gives the app Material's expressive theme with the system's colors, and opens its window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<News>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx| News::new(window, cx))
	})
}
