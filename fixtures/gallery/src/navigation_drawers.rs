use gpui::prelude::*;
use gpui::{AnyView, App, Entity, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{
	Button, DismissibleNavigationDrawer, DrawerSheet, DrawerState, DrawerValue,
	ModalNavigationDrawer, NavigationDrawerItem, PermanentNavigationDrawer, Theme, TypeStyleExt,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Navigation drawers",
	view,
};

const ITEMS: [(&str, &str); 3] = [
	("Inbox", "icons/add.svg"),
	("Outbox", "icons/search.svg"),
	("Favorites", "icons/visibility.svg"),
];

#[derive(Clone, Copy, PartialEq)]
enum Drawer {
	Modal,
	Dismissible,
	Permanent,
}

impl Drawer {
	fn name(self) -> &'static str {
		match self {
			Self::Modal => "modal",
			Self::Dismissible => "dismissible",
			Self::Permanent => "permanent",
		}
	}
}

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let modal = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		let dismissible = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		cx.observe(&modal, |_, _, cx| cx.notify()).detach();
		cx.observe(&dismissible, |_, _, cx| cx.notify()).detach();
		NavigationDrawers {
			modal,
			dismissible,
			selected: (Drawer::Modal, 0),
		}
	})
	.into()
}

struct NavigationDrawers {
	modal: Entity<DrawerState>,
	dismissible: Entity<DrawerState>,
	selected: (Drawer, usize),
}

impl Render for NavigationDrawers {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let modal_open = self.modal.read(cx).is_open();
		let dismissible_open = self.dismissible.read(cx).target_value() == DrawerValue::Open;
		let (drawer, item) = self.selected;
		let line = format!(
			"Selected: {} in the {} drawer, the modal drawer {}",
			ITEMS[item].0,
			drawer.name(),
			if modal_open { "open" } else { "closed" },
		);
		let toggle = if dismissible_open {
			"Close the dismissible drawer"
		} else {
			"Open the dismissible drawer"
		};
		let modal = ModalNavigationDrawer::new(&self.modal, self.sheet(Drawer::Modal, cx)).child(
			div()
				.flex()
				.items_center()
				.justify_center()
				.h(px(120.))
				.child("Swipe right to open"),
		);
		let dismissible = DismissibleNavigationDrawer::new(
			&self.dismissible,
			self.sheet(Drawer::Dismissible, cx),
		)
		.child(frame_content("Dismissible content"));
		let permanent = PermanentNavigationDrawer::new(self.sheet(Drawer::Permanent, cx))
			.child(frame_content("Permanent content"));
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(line)
			.child(
				Button::filled("open-modal", "Open the modal drawer").on_click(cx.listener(
					|drawers, _, _, cx| {
						drawers
							.modal
							.update(cx, |state, cx| state.open(cx).detach());
					},
				)),
			)
			.child(div().w_full().child(modal))
			.child(
				Button::filled("toggle-dismissible", toggle).on_click(cx.listener(
					move |drawers, _, _, cx| {
						drawers.dismissible.update(cx, |state, cx| {
							if dismissible_open {
								state.close(cx).detach();
							} else {
								state.open(cx).detach();
							}
						});
					},
				)),
			)
			.child(div().w_full().h(px(280.)).child(dismissible))
			.child(div().w_full().h(px(240.)).child(permanent))
	}
}

impl NavigationDrawers {
	fn sheet(&self, drawer: Drawer, cx: &mut Context<Self>) -> DrawerSheet {
		let theme = Theme::global(cx);
		let items = ITEMS.into_iter().enumerate().map(|(index, (label, icon))| {
			NavigationDrawerItem::new(
				(drawer.name(), index),
				label,
				self.selected == (drawer, index),
			)
			.icon(svg().path(icon))
			.when(index == 0, |item| item.badge("24"))
			.mx(px(12.))
			.on_click(cx.listener(move |drawers, _, _, cx| {
				drawers.selected = (drawer, index);
				if drawer == Drawer::Modal {
					drawers
						.modal
						.update(cx, |state, cx| state.close(cx).detach());
				}
				cx.notify();
			}))
		});
		DrawerSheet::new()
			.child(
				div()
					.px(px(28.))
					.py(px(16.))
					.type_style(theme.typography.title_small)
					.child(format!("Mail, {}", drawer.name())),
			)
			.children(items)
	}
}

fn frame_content(text: &'static str) -> impl IntoElement {
	div()
		.flex()
		.flex_1()
		.items_center()
		.justify_center()
		.child(text)
}
