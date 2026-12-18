use gpui::android::{BackHandlingElement, Overlay, SafeAreaElement, Sides, StyledExt};
use gpui::components::{IconButton, ListItem, TopAppBar, TopAppBarScroll};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, ScrollHandle, Window, div, px};

use crate::ui::Ui;

#[derive(Clone, Copy)]
enum Bar {
	Small,
	Centered,
	Medium,
	Large,
}

impl Bar {
	const ALL: [Self; 4] = [Self::Small, Self::Centered, Self::Medium, Self::Large];

	fn name(self) -> &'static str {
		match self {
			Self::Small => "Small",
			Self::Centered => "Center aligned",
			Self::Medium => "Medium flexible",
			Self::Large => "Large flexible",
		}
	}

	fn behavior(self) -> &'static str {
		match self {
			Self::Small => "Pinned: stays as the content scrolls under it",
			Self::Centered => {
				"Enter always: leaves as the content scrolls up, back as it scrolls down"
			}
			Self::Medium | Self::Large => {
				"Exit until collapsed: shrinks to a small bar as the content scrolls"
			}
		}
	}

	fn icon(self) -> Symbol {
		match self {
			Self::Small => symbols::REMOVE,
			Self::Centered => symbols::FULLSCREEN_EXIT,
			Self::Medium => symbols::EXPAND_LESS,
			Self::Large => symbols::FULLSCREEN,
		}
	}

	fn top_app_bar(self) -> TopAppBar {
		match self {
			Self::Small => TopAppBar::small("Inbox"),
			Self::Centered => TopAppBar::small("Photos").centered(),
			Self::Medium => TopAppBar::medium("Weekend trip").subtitle("12 places"),
			Self::Large => TopAppBar::large("Recipes").subtitle("Saved this month"),
		}
	}

	fn scroll(self, page: &ScrollHandle, cx: &mut Context<TopAppBarScroll>) -> TopAppBarScroll {
		match self {
			Self::Small => TopAppBarScroll::pinned(page, cx),
			Self::Centered => TopAppBarScroll::enter_always(page, cx),
			Self::Medium | Self::Large => TopAppBarScroll::exit_until_collapsed(page, cx),
		}
	}
}

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| TopAppBars { open: None }).into()
}

struct TopAppBars {
	open: Option<Open>,
}

struct Open {
	bar: Bar,
	page: ScrollHandle,
	scroll: Entity<TopAppBarScroll>,
}

impl TopAppBars {
	fn open(&mut self, bar: Bar, cx: &mut Context<Self>) {
		let page = ScrollHandle::new();
		let scroll = cx.new(|cx| bar.scroll(&page, cx));
		self.open = Some(Open { bar, page, scroll });
		cx.notify();
	}

	fn close(&mut self, cx: &mut Context<Self>) {
		self.open = None;
		cx.notify();
	}
}

impl Open {
	fn screen(&self, ui: &Ui, cx: &Context<TopAppBars>) -> Overlay {
		let back = IconButton::standard("close", "Back", symbols::ARROW_BACK.svg().auto_mirrored())
			.on_click(cx.listener(|bars, _, _, cx| bars.close(cx)));
		let bar = self
			.bar
			.top_app_bar()
			.navigation_icon(back)
			.actions([
				IconButton::standard("search", "Search", symbols::SEARCH.svg()),
				IconButton::standard("more", "More options", symbols::MORE_VERT.svg()),
			])
			.scroll(&self.scroll);
		let page = div()
			.id("page")
			.size_full()
			.overflow_y_scroll()
			.track_scroll(&self.page)
			.child(
				div()
					.pt(bar.expanded_height())
					.safe_area_padding_at(Sides::TOP),
			)
			.children(ui.rows(24))
			.child(div().safe_area_padding_at(Sides::BOTTOM));
		ui.full_screen()
			.on_back(cx.listener(|bars, _, _, cx| bars.close(cx)))
			.child(page)
			.child(bar)
	}
}

impl Render for TopAppBars {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let bars = Bar::ALL.into_iter().enumerate().map(|(index, bar)| {
			ListItem::new(("bar", index), bar.name())
				.leading(ui.icon(bar.icon()))
				.supporting(bar.behavior())
				.trailing(ui.icon(symbols::CHEVRON_RIGHT).auto_mirrored())
				.on_click(cx.listener(move |bars, _, _, cx| bars.open(bar, cx)))
		});
		let screen = self.open.as_ref().map(|open| open.screen(&ui, cx));
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Top app bars",
				"Open each on a screen of its own and scroll. This screen's own bar is a medium flexible one.",
				Ui::full_width().children(bars),
			))
			.children(screen)
	}
}
