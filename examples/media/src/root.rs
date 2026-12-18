use gpui::android::{
	BackHandlingElement, Bound, ContextExt, DrivenElement, DrivenValue, SafeAreaElement, Sides,
	StyledExt, SystemBarIcons, WindowExt,
};
use gpui::components::{
	IconButton, ShortNavigationBar, ShortNavigationBarItem, Theme, TopAppBar, TopAppBarScroll,
	TypeStyleExt,
};
use gpui::material_symbols::{ARROW_BACK, DELETE};
use gpui::prelude::*;
use gpui::{
	App, Div, Entity, Pixels, ReadGlobal, ScrollHandle, SharedString, Subscription, Window,
	WindowAppearance, div, point, px, relative, svg,
};

use crate::catalog::{ON_START, QUEUED_ON_START, ShowId};
use crate::discover::{self, Filter};
use crate::now_playing::{self, NAVIGATION_BAR_HEIGHT, NowPlaying};
use crate::session::{self, Session};
use crate::{icons, library, queue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
	Discover,
	Library,
	Queue,
}

impl Tab {
	const ALL: [Self; 3] = [Self::Discover, Self::Library, Self::Queue];

	fn label(self) -> &'static str {
		match self {
			Self::Discover => "Discover",
			Self::Library => "Library",
			Self::Queue => "Queue",
		}
	}

	fn icon(self, selected: bool) -> &'static str {
		match (self, selected) {
			(Self::Discover, false) => icons::EXPLORE,
			(Self::Discover, true) => icons::EXPLORE_FILLED,
			(Self::Library, false) => icons::LIBRARY_MUSIC,
			(Self::Library, true) => icons::LIBRARY_MUSIC_FILLED,
			(Self::Queue, false) => icons::QUEUE_MUSIC,
			(Self::Queue, true) => icons::QUEUE_MUSIC_FILLED,
		}
	}
}

struct Page {
	scroll: ScrollHandle,
	bar: Entity<TopAppBarScroll>,
}

impl Page {
	fn new(cx: &mut App) -> Self {
		let scroll = ScrollHandle::new();
		let bar = cx.new(|cx| TopAppBarScroll::exit_until_collapsed(&scroll, cx));
		Self { scroll, bar }
	}

	fn render(
		&self, id: &'static str, bar: TopAppBar, content: impl IntoElement, bottom: Pixels,
	) -> Div {
		let bar = bar.scroll(&self.bar);
		let top = bar.expanded_height();
		div()
			.relative()
			.size_full()
			.child(
				div()
					.id(id)
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&self.scroll)
					.child(div().pt(top).safe_area_padding_at(Sides::TOP))
					.child(
						div()
							.safe_area_padding_at(Sides::LEFT | Sides::RIGHT)
							.child(content),
					)
					.child(div().h(bottom)),
			)
			.child(bar)
	}
}

/// The app's window.
pub struct Root {
	session: Entity<Session>,
	now_playing: Entity<NowPlaying>,
	sheet: Entity<DrivenValue>,
	tab: Tab,
	filter: Filter,
	show: Option<ShowId>,
	discover: Page,
	library: Page,
	show_page: Page,
	queue: Page,
	_session_changes: Subscription,
	_activity_start: Subscription,
}

impl Root {
	pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let session = cx.new(|cx| Session::new(ON_START, QUEUED_ON_START.to_vec(), cx));
		let sheet = cx.new(|cx| DrivenValue::free(0., cx));
		let now_playing = cx.new(|cx| NowPlaying::new(session.clone(), sheet.clone(), cx));
		Self {
			_session_changes: cx.observe(&session, |_, _, cx| cx.notify()),
			_activity_start: cx.observe_activity_start(window, |root, window, cx| {
				if !window.is_activity_started() {
					root.session.update(cx, Session::pause_video);
				}
			}),
			session,
			now_playing,
			sheet,
			tab: Tab::Discover,
			filter: Filter::default(),
			show: None,
			discover: Page::new(cx),
			library: Page::new(cx),
			show_page: Page::new(cx),
			queue: Page::new(cx),
		}
	}

	pub(crate) fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
		self.filter = filter;
		cx.notify();
	}

	pub(crate) fn open_show(&mut self, show: ShowId, cx: &mut Context<Self>) {
		self.tab = Tab::Library;
		self.show = Some(show);
		self.show_page.scroll.set_offset(point(px(0.), px(0.)));
		cx.notify();
	}

	pub(crate) fn expand_player(&mut self, cx: &mut Context<Self>) {
		self.now_playing.update(cx, NowPlaying::expand);
	}

	fn select(&mut self, tab: Tab, cx: &mut Context<Self>) {
		if tab == Tab::Library && self.tab == Tab::Library {
			self.show = None;
		}
		self.tab = tab;
		cx.notify();
	}

	fn close_show(&mut self, cx: &mut Context<Self>) {
		self.show = None;
		cx.notify();
	}

	fn navigation_bar(&self, window: &Window, cx: &Context<Self>) -> Div {
		let items = Tab::ALL.map(|tab| {
			let selected = self.tab == tab;
			ShortNavigationBarItem::new(
				tab.label(),
				tab.label(),
				svg().path(tab.icon(selected)),
				selected,
			)
			.on_click(cx.listener(move |root: &mut Self, _, _, cx| root.select(tab, cx)))
		});
		div()
			.absolute()
			.bottom_0()
			.left_0()
			.w_full()
			.bind(
				&self.sheet,
				Bound::translate_y([(0., relative(0.)), (1., relative(1.))]),
			)
			.bind(&self.sheet, Bound::hidden_at(1.))
			.child(
				ShortNavigationBar::new()
					.h(px(NAVIGATION_BAR_HEIGHT) + window.safe_area_insets().bottom)
					.items(items),
			)
	}

	fn page(&self, session: &Session, bottom: Pixels, window: &Window, cx: &Context<Self>) -> Div {
		let entity = &self.session;
		match (self.tab, self.show) {
			(Tab::Discover, _) => self.discover.render(
				"discover",
				TopAppBar::large("Discover"),
				discover::content(self.filter, entity, session, window, cx),
				bottom,
			),
			(Tab::Library, None) => self.library.render(
				"library",
				TopAppBar::large("Library"),
				library::content(entity, session, window, cx),
				bottom,
			),
			(Tab::Library, Some(show)) => {
				let back = IconButton::standard("back", "Back", ARROW_BACK.svg().auto_mirrored())
					.on_click(cx.listener(|root: &mut Self, _, _, cx| root.close_show(cx)));
				self.show_page
					.render(
						"show",
						TopAppBar::medium(show.show().title).navigation_icon(back),
						library::show_page(show, entity, session, window, cx),
						bottom,
					)
					.on_back(cx.listener(|root: &mut Self, _, _, cx| root.close_show(cx)))
			}
			(Tab::Queue, _) => {
				let count = session.queue().len();
				let subtitle: SharedString = match count {
					0 => "Nothing up next".into(),
					1 => "1 episode up next".into(),
					count => format!("{count} episodes up next").into(),
				};
				let bar = TopAppBar::large("Queue")
					.subtitle(subtitle)
					.actions((count > 0).then(|| {
						IconButton::standard("clear-queue", "Clear queue", DELETE.svg()).on_click(
							session::command(entity, |session, _, cx| session.clear_queue(cx)),
						)
					}));
				self.queue.render(
					"queue",
					bar,
					queue::content(entity, session, window, cx),
					bottom,
				)
			}
		}
	}
}

impl Render for Root {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let session = self.session.read(cx);
		let full = session.in_picture_in_picture() || window.is_fullscreen();
		// The app draws under the system bars, so their icons must show on what it draws there.
		let icons = match window.appearance() {
			_ if full => SystemBarIcons::Light,
			WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
			WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
		};
		window.set_status_bar_icons(icons);
		window.set_navigation_bar_icons(icons);
		if full {
			return div().size_full().child(self.now_playing.clone());
		}

		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let on = session.current().is_some();
		let bottom = if on {
			now_playing::docked_height(window)
		} else {
			px(NAVIGATION_BAR_HEIGHT) + window.safe_area_insets().bottom
		};
		div()
			.relative()
			.size_full()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.type_style(theme.typography.body_large)
			.child(
				self.page(session, bottom, window, cx)
					.bind(&self.sheet, Bound::hidden_at(1.)),
			)
			.children(on.then(|| self.now_playing.clone()))
			.child(self.navigation_bar(window, cx))
	}
}

pub(crate) fn heading(title: &'static str, theme: &Theme) -> Div {
	div()
		.px(px(16.))
		.pt(px(8.))
		.type_style(theme.typography.title_large_emphasized)
		.child(title)
}
