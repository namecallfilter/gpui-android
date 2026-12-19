use gpui::android::{BackHandlingElement, SafeAreaElement, Sides, StyledExt};
use gpui::components::{
	DismissRequest, ExtendedFloatingActionButton, IconButton, ListItem, ModalWideNavigationRail,
	TypeStyleExt, WideNavigationRail, WideNavigationRailItem,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, Window, div, px};

use crate::ui::Ui;

const DESTINATIONS: [(&str, Symbol); 5] = [
	("Inbox", symbols::INBOX),
	("Starred", symbols::STAR),
	("Sent", symbols::SEND),
	("Archive", symbols::ARCHIVE),
	("Trash", symbols::DELETE),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rail {
	Standard,
	Modal,
}

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| NavigationRail {
		open: None,
		expanded: false,
		selected: 0,
	})
	.into()
}

struct NavigationRail {
	open: Option<Rail>,
	expanded: bool,
	selected: usize,
}

impl NavigationRail {
	fn open(&mut self, rail: Option<Rail>, cx: &mut Context<Self>) {
		self.open = rail;
		self.expanded = false;
		cx.notify();
	}

	fn expand(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded;
		cx.notify();
	}

	fn items(
		&self, rail: Rail, cx: &Context<Self>,
	) -> impl Iterator<Item = WideNavigationRailItem> {
		DESTINATIONS
			.iter()
			.enumerate()
			.map(move |(index, &(label, icon))| {
				WideNavigationRailItem::new(label, label, icon.svg(), self.selected == index)
					.on_click(cx.listener(move |rails, _, _, cx| {
						rails.selected = index;
						if rail == Rail::Modal {
							rails.expanded = false;
						}
						cx.notify();
					}))
			})
	}

	fn header(&self, cx: &Context<Self>) -> impl IntoElement {
		let menu = IconButton::standard(
			"menu",
			if self.expanded { "Collapse" } else { "Expand" },
			symbols::MENU.svg(),
		)
		.on_click(cx.listener(|rails, _, _, cx| {
			let expanded = !rails.expanded;
			rails.expand(expanded, cx);
		}));
		div().flex().flex_col().gap_y(px(8.)).child(menu).child(
			ExtendedFloatingActionButton::new("compose", "Compose")
				.icon(symbols::EDIT.svg())
				.expanded(self.expanded),
		)
	}

	fn screen(&self, rail: Rail, ui: &Ui, cx: &Context<Self>) -> impl IntoElement {
		let (name, _) = DESTINATIONS[self.selected];
		let content = div()
			.flex_1()
			.min_w_0()
			.flex()
			.flex_col()
			.safe_area_padding_at(Sides::TOP | Sides::RIGHT)
			.child(
				div()
					.flex()
					.items_center()
					.h(px(64.))
					.px(px(16.))
					.type_style(ui.type_scale.title_large)
					.child(name),
			)
			.child(
				div()
					.id(("content", self.selected))
					.flex_1()
					.min_h_0()
					.overflow_y_scroll()
					.children(ui.rows(10 + self.selected).into_iter().skip(self.selected)),
			);
		let screen = ui
			.full_screen()
			.on_back(cx.listener(|rails, _, _, cx| rails.open(None, cx)));
		match rail {
			Rail::Standard => screen.child(
				div()
					.size_full()
					.flex()
					.child(
						WideNavigationRail::new("rail")
							.expanded(self.expanded)
							.header(self.header(cx))
							.items(self.items(rail, cx)),
					)
					.child(content),
			),
			Rail::Modal => {
				let modal = ModalWideNavigationRail::new(
					"modal rail",
					cx.listener(|rails, _: &DismissRequest, _, cx| rails.expand(false, cx)),
				)
				.hide_on_collapse(true)
				.expanded(self.expanded)
				.header(self.header(cx))
				.items(self.items(rail, cx));
				let menu =
					IconButton::standard("open rail", "Open navigation", symbols::MENU.svg())
						.on_click(cx.listener(|rails, _, _, cx| rails.expand(true, cx)));
				screen
					.child(
						div()
							.size_full()
							.flex()
							.child(
								div()
									.pl(px(4.))
									.pt(px(8.))
									.safe_area_padding_at(Sides::TOP | Sides::LEFT)
									.child(menu),
							)
							.child(content),
					)
					.child(modal)
			}
		}
	}
}

impl Render for NavigationRail {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let launchers = [
			(
				Rail::Standard,
				"Standard rail",
				"Beside the content, expanded by its menu button",
			),
			(
				Rail::Modal,
				"Modal rail",
				"Slides over the content, and hides as it collapses",
			),
		]
		.map(|(rail, title, line)| {
			ListItem::new(title, title)
				.leading(ui.icon(symbols::MENU))
				.supporting(line)
				.trailing(ui.icon(symbols::CHEVRON_RIGHT).auto_mirrored())
				.on_click(cx.listener(move |rails, _, _, cx| rails.open(Some(rail), cx)))
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Navigation rail",
				"Destinations along the side of a wider window. Open one and expand it with its menu button.",
				Ui::full_width().children(launchers),
			))
			.children(self.open.map(|rail| self.screen(rail, &ui, cx)))
	}
}
