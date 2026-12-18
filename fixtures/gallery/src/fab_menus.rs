use gpui::android::{BackEvent, BackHandlingElement};
use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Window, div, px, svg};
use gpui_android_components::{
	FloatingActionButtonMenu, FloatingActionButtonMenuItem, ToggleFloatingActionButton,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "FAB menus",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| FabMenus {
		expanded: false,
		clicked: "nothing yet",
	})
	.into()
}

struct FabMenus {
	expanded: bool,
	clicked: &'static str,
}

impl Render for FabMenus {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let item = |text: &'static str, icon: &'static str| {
			FloatingActionButtonMenuItem::new(text, text, svg().path(icon)).on_click(cx.listener(
				move |menus: &mut Self, _: &ClickEvent, _, cx| {
					menus.clicked = text;
					menus.expand(false, cx);
				},
			))
		};
		let toggle = ToggleFloatingActionButton::new(
			"toggle",
			"Menu",
			self.expanded,
			svg().path("icons/add.svg"),
			svg().path("icons/close.svg"),
		)
		.on_change(cx.listener(|menus: &mut Self, expanded: &bool, _, cx| {
			menus.expand(*expanded, cx);
		}));
		let collapse =
			cx.listener(|menus: &mut Self, _: &BackEvent, _, cx| menus.expand(false, cx));
		div()
			.id("fab-menus")
			.flex()
			.flex_col()
			.justify_between()
			.h(px(360.))
			.when(self.expanded, |set| set.on_back(collapse))
			.child(format!("Clicked: {}", self.clicked))
			.child(
				FloatingActionButtonMenu::new("menu", self.expanded, toggle).items([
					item("New", "icons/add.svg"),
					item("Download", "icons/arrow_down.svg"),
					item("Add to list", "icons/add.svg"),
				]),
			)
	}
}

impl FabMenus {
	fn expand(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded;
		cx.notify();
	}
}
