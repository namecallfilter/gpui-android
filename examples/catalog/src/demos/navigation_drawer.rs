use gpui::android::{BackHandlingElement, SafeAreaElement, Sides, StyledExt};
use gpui::components::{
	Divider, DrawerSheet, DrawerState, DrawerValue, IconButton, ListItem, ModalNavigationDrawer,
	NavigationDrawerItem, TopAppBar, TypeStyleExt,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, Window, div, px};

use crate::ui::Ui;

const FOLDERS: [(&str, Symbol, Option<&str>); 4] = [
	("Inbox", symbols::INBOX, Some("24")),
	("Starred", symbols::STAR, None),
	("Sent", symbols::SEND, None),
	("Archive", symbols::ARCHIVE, Some("3")),
];

const LABELS: [&str; 3] = ["Family", "Travel", "Receipts"];

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let drawer = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		cx.observe(&drawer, |_, _, cx| cx.notify()).detach();
		NavigationDrawer {
			open: false,
			drawer,
			selected: 0,
		}
	})
	.into()
}

struct NavigationDrawer {
	open: bool,
	drawer: Entity<DrawerState>,
	selected: usize,
}

impl NavigationDrawer {
	fn show(&mut self, open: bool, cx: &mut Context<Self>) {
		self.open = open;
		cx.notify();
	}

	fn name(&self) -> &'static str {
		FOLDERS
			.get(self.selected)
			.map_or_else(|| LABELS[self.selected - FOLDERS.len()], |&(name, ..)| name)
	}

	fn sheet(&self, ui: &Ui, cx: &Context<Self>) -> DrawerSheet {
		let item = |index: usize, label: &'static str, icon: Symbol| {
			NavigationDrawerItem::new(("destination", index), label, self.selected == index)
				.icon(icon.svg())
				.mx(px(12.))
				.on_click(cx.listener(move |drawer, _, _, cx| {
					drawer.selected = index;
					drawer
						.drawer
						.update(cx, |state, cx| state.close(cx).detach());
					cx.notify();
				}))
		};
		let heading = |text: &'static str| {
			div()
				.px(px(28.))
				.py(px(16.))
				.text_color(ui.scheme.on_surface_variant)
				.type_style(ui.type_scale.title_small)
				.child(text)
		};
		let folders = FOLDERS
			.iter()
			.enumerate()
			.map(|(index, &(label, icon, badge))| {
				item(index, label, icon).when_some(badge, NavigationDrawerItem::badge)
			});
		let labels = LABELS
			.iter()
			.enumerate()
			.map(|(index, &label)| item(FOLDERS.len() + index, label, symbols::LABEL));
		DrawerSheet::new()
			.child(heading("Mail"))
			.children(folders)
			.child(div().px(px(28.)).py(px(8.)).child(Divider::horizontal()))
			.child(heading("Labels"))
			.children(labels)
	}

	fn screen(&self, ui: &Ui, cx: &Context<Self>) -> impl IntoElement {
		let menu = IconButton::standard("menu", "Open navigation menu", symbols::MENU.svg())
			.on_click(cx.listener(|drawer, _, _, cx| {
				drawer
					.drawer
					.update(cx, |state, cx| state.open(cx).detach());
			}));
		let close = IconButton::standard("close", "Close", symbols::CLOSE.svg())
			.on_click(cx.listener(|drawer, _, _, cx| drawer.show(false, cx)));
		let top = TopAppBar::small(self.name())
			.navigation_icon(menu)
			.action(close);
		let content = div()
			.size_full()
			.child(
				div()
					.id(("folder", self.selected))
					.size_full()
					.overflow_y_scroll()
					.child(
						div()
							.pt(top.expanded_height())
							.safe_area_padding_at(Sides::TOP),
					)
					.children(ui.rows(12 + self.selected).into_iter().skip(self.selected))
					.child(div().safe_area_padding_at(Sides::BOTTOM)),
			)
			.child(top);
		ui.full_screen()
			.on_back(cx.listener(|drawer, _, _, cx| drawer.show(false, cx)))
			.child(ModalNavigationDrawer::new(&self.drawer, self.sheet(ui, cx)).child(content))
	}
}

impl Render for NavigationDrawer {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let launcher = ListItem::new("open", "Mail with a drawer")
			.leading(ui.icon(symbols::MENU))
			.supporting("Open the drawer with the menu button, or swipe in from the edge")
			.trailing(ui.icon(symbols::CHEVRON_RIGHT).auto_mirrored())
			.on_click(cx.listener(|drawer, _, _, cx| drawer.show(true, cx)));
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Modal navigation drawer",
				"Destinations in a sheet that slides over the screen, with a scrim behind it. Back and a tap on the scrim close it.",
				Ui::full_width().child(launcher),
			))
			.when(self.open, |column| column.child(self.screen(&ui, cx)))
	}
}
