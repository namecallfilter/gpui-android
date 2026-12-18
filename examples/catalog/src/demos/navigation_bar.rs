use gpui::android::{BackHandlingElement, SafeAreaElement, Sides, StyledExt};
use gpui::components::{
	IconButton, ListItem, ShortNavigationBar, ShortNavigationBarItem, TopAppBar,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, Window, div, px};

use crate::ui::Ui;

const DESTINATIONS: [(&str, Symbol); 4] = [
	("Home", symbols::HOME),
	("Chats", symbols::CHAT),
	("Groups", symbols::GROUP),
	("Settings", symbols::SETTINGS),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
	Stacked,
	Beside,
}

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| NavigationBar {
		open: None,
		selected: 0,
	})
	.into()
}

struct NavigationBar {
	open: Option<Layout>,
	selected: usize,
}

impl NavigationBar {
	fn open(&mut self, layout: Option<Layout>, cx: &mut Context<Self>) {
		self.open = layout;
		cx.notify();
	}

	fn screen(&self, layout: Layout, ui: &Ui, cx: &Context<Self>) -> impl IntoElement {
		let (name, _) = DESTINATIONS[self.selected];
		let items = DESTINATIONS
			.iter()
			.enumerate()
			.map(|(index, &(label, icon))| {
				let item =
					ShortNavigationBarItem::new(label, label, icon.svg(), self.selected == index)
						.on_click(cx.listener(move |bar, _, _, cx| {
							bar.selected = index;
							cx.notify();
						}));
				match layout {
					Layout::Stacked => item,
					Layout::Beside => item.icon_at_start(),
				}
			});
		let top = TopAppBar::small(name).navigation_icon(
			IconButton::standard("close", "Back", symbols::ARROW_BACK.svg().auto_mirrored())
				.on_click(cx.listener(|bar, _, _, cx| bar.open(None, cx))),
		);
		ui.full_screen()
			.on_back(cx.listener(|bar, _, _, cx| bar.open(None, cx)))
			.child(
				div()
					.size_full()
					.flex()
					.flex_col()
					.child(
						div()
							.id(("destination", self.selected))
							.flex_1()
							.min_h_0()
							.overflow_y_scroll()
							.child(
								div()
									.pt(top.expanded_height())
									.safe_area_padding_at(Sides::TOP),
							)
							.children(ui.rows(12 + self.selected).into_iter().skip(self.selected)),
					)
					.child(ShortNavigationBar::new().items(items))
					.child(top),
			)
	}
}

impl Render for NavigationBar {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let launchers = [
			(
				Layout::Stacked,
				"Icons over labels",
				"For a phone held upright",
			),
			(Layout::Beside, "Icons beside labels", "For a wider window"),
		]
		.map(|(layout, title, line)| {
			ListItem::new(title, title)
				.leading(ui.icon(symbols::APPS))
				.supporting(line)
				.trailing(ui.icon(symbols::CHEVRON_RIGHT).auto_mirrored())
				.on_click(cx.listener(move |bar, _, _, cx| bar.open(Some(layout), cx)))
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Navigation bar",
				"Moves between three to five top destinations from the bottom of the screen. Open one and switch between them.",
				Ui::full_width().children(launchers),
			))
			.children(self.open.map(|layout| self.screen(layout, &ui, cx)))
	}
}
