use gpui::android::{BackHandlingElement, Overlay, SafeAreaElement, Sides, overlay};
use gpui::prelude::*;
use gpui::{
	AnyElement, AnyView, App, Div, Entity, ListAlignment, ListOffset, ListState, ReadGlobal,
	ScrollHandle, Window, div, list, px, svg,
};
use gpui_android_components::{Button, IconButton, Theme, TopAppBar, TopAppBarScroll};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Top app bars",
	view,
};

const LINES: usize = 60;

const LINE: f32 = 48.;

const EXAMPLES: [Example; 6] = [
	Example::Pinned,
	Example::Centered,
	Example::Medium,
	Example::Large,
	Example::List,
	Example::Chat,
];

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| TopAppBars {
		open: None,
		searches: 0,
	})
	.into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Example {
	Pinned,
	Centered,
	Medium,
	Large,
	List,
	Chat,
}

struct TopAppBars {
	open: Option<Open>,
	searches: u32,
}

struct Open {
	example: Example,
	page: ScrollHandle,
	list: ListState,
	scroll: Entity<TopAppBarScroll>,
}

impl Example {
	fn name(self) -> &'static str {
		match self {
			Self::Pinned => "Small, pinned",
			Self::Centered => "Centered, enter always",
			Self::Medium => "Medium, exit until collapsed",
			Self::Large => "Large, enter always",
			Self::List => "List, enter always",
			Self::Chat => "Chat, exit until collapsed",
		}
	}

	fn bar(self) -> TopAppBar {
		match self {
			Self::Pinned => TopAppBar::small("Pinned"),
			Self::Centered => TopAppBar::small("Centered").subtitle("Small").centered(),
			Self::Medium => TopAppBar::medium("Exit until collapsed").subtitle("Medium"),
			Self::Large => TopAppBar::large("Enter always"),
			Self::List => TopAppBar::small("List"),
			Self::Chat => TopAppBar::medium("Chat"),
		}
	}

	fn scroll(
		self, page: &ScrollHandle, list: &ListState, cx: &mut Context<TopAppBarScroll>,
	) -> TopAppBarScroll {
		match self {
			Self::Pinned => TopAppBarScroll::pinned(page, cx),
			Self::Centered | Self::Large => TopAppBarScroll::enter_always(page, cx),
			Self::Medium => TopAppBarScroll::exit_until_collapsed(page, cx),
			Self::List => TopAppBarScroll::enter_always_in_list(list, cx),
			Self::Chat => TopAppBarScroll::exit_until_collapsed_in_list(list, cx),
		}
	}
}

impl TopAppBars {
	fn open(&mut self, example: Example, cx: &mut Context<Self>) {
		let page = ScrollHandle::new();
		let alignment = if example == Example::Chat {
			ListAlignment::Bottom
		} else {
			ListAlignment::Top
		};
		let list = ListState::new(LINES + 1, alignment, px(0.));
		let scroll = cx.new(|cx| example.scroll(&page, &list, cx));
		self.open = Some(Open {
			example,
			page,
			list,
			scroll,
		});
		cx.notify();
	}

	fn close(&mut self, cx: &mut Context<Self>) {
		self.open = None;
		cx.notify();
	}
}

impl Open {
	fn list_actions(&self) -> Vec<IconButton> {
		if self.example != Example::List {
			return Vec::new();
		}
		let (top, few) = (self.list.clone(), self.list.clone());
		vec![
			IconButton::standard(
				"top",
				"Go to the top",
				svg().path("icons/arrow_drop_down.svg"),
			)
			.on_click(move |_, _, _| top.scroll_to(ListOffset::default())),
			IconButton::standard("few", "Keep one line", svg().path("icons/edit.svg"))
				.on_click(move |_, _, _| few.splice(2..few.item_count(), 0)),
		]
	}

	fn screen(&self, window: &Window, cx: &mut Context<TopAppBars>) -> Overlay {
		let scheme = Theme::global(cx).colors.scheme(window);
		let close = IconButton::standard("close", "Close", svg().path("icons/close.svg"))
			.on_click(cx.listener(|bars, _, _, cx| bars.close(cx)));
		let search = IconButton::standard("search", "Search", svg().path("icons/search.svg"))
			.on_click(cx.listener(|bars, _, _, cx| {
				bars.searches += 1;
				cx.notify();
			}));
		let bar = self
			.example
			.bar()
			.navigation_icon(close)
			.actions(self.list_actions())
			.action(search)
			.scroll(&self.scroll);
		let expanded = bar.expanded_height();
		let top = move || div().pt(expanded).safe_area_padding_at(Sides::TOP);
		let content: AnyElement = if matches!(self.example, Example::List | Example::Chat) {
			list(self.list.clone(), move |row, _, _| {
				if row == 0 {
					top().into_any_element()
				} else {
					line(row).into_any_element()
				}
			})
			.size_full()
			.into_any_element()
		} else {
			div()
				.id("page")
				.size_full()
				.overflow_y_scroll()
				.track_scroll(&self.page)
				.child(top())
				.children((1..=LINES).map(line))
				.child(div().safe_area_padding_at(Sides::BOTTOM))
				.into_any_element()
		};
		overlay()
			.modal()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.on_back(cx.listener(|bars, _, _, cx| bars.close(cx)))
			.child(content)
			.child(bar)
	}
}

fn line(number: usize) -> Div {
	div()
		.flex()
		.items_center()
		.h(px(LINE))
		.px(px(16.))
		.child(format!("Line {number}"))
}

impl Render for TopAppBars {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let screen = self.open.as_ref().map(|open| open.screen(window, cx));
		let buttons = EXAMPLES.into_iter().map(|example| {
			Button::filled(example.name(), example.name())
				.on_click(cx.listener(move |bars: &mut Self, _, _, cx| bars.open(example, cx)))
		});
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.children(buttons)
			.child(format!("Searches: {}", self.searches))
			.children(screen)
	}
}
