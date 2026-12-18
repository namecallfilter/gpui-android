use gpui::prelude::*;
use gpui::{
	AnyElement, AnyView, App, ClickEvent, Div, ElementId, ReadGlobal, SharedString, Window, div,
	px, svg,
};
use gpui_android_components::{
	BasicAlertDialog, Button, DismissRequest, DropdownMenu, DropdownMenuItem, Theme, TypeStyleExt,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Menus",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Menus {
		open: None,
		dialog: false,
		picked: "nothing yet".into(),
		closed: "nothing yet",
	})
	.into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
	Icons,
	Long,
	InDialog,
}

const LONG_ITEMS: usize = 30;

struct Menus {
	open: Option<Menu>,
	dialog: bool,
	picked: SharedString,
	closed: &'static str,
}

impl Render for Menus {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let icons = vec![
			item("add", "Add", cx).leading_icon(svg().path("icons/add.svg")),
			item("remove", "Remove", cx).leading_icon(svg().path("icons/close.svg")),
			item("sort", "Sort", cx).trailing_icon(svg().path("icons/arrow_down.svg")),
			item("archive", "Archive", cx).disabled(true),
			item("link", "Copy a link that anyone who has it can open", cx),
		];
		let long = (1..=LONG_ITEMS)
			.map(|number| item(number, format!("Item {number}"), cx))
			.collect();
		let show_dialog = cx.listener(|menus: &mut Self, _: &ClickEvent, _, cx| {
			menus.dialog = true;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(self.anchor(
				Button::filled("show-menu", "Show menu"),
				Menu::Icons,
				icons,
				cx,
			))
			.child(self.anchor(
				Button::filled("show-long-menu", "Show long menu"),
				Menu::Long,
				long,
				cx,
			))
			.child(Button::filled("show-dialog", "Show dialog with menu").on_click(show_dialog))
			.child(format!("Picked: {}", self.picked))
			.child(format!("Closed: {}", self.closed))
			.when(self.dialog, |set| set.child(self.dialog(window, cx)))
	}
}

impl Menus {
	fn close(&mut self, closed: &'static str, cx: &mut Context<Self>) {
		self.open = None;
		self.closed = closed;
		cx.notify();
	}

	fn anchor(
		&self, button: Button, menu: Menu, items: Vec<DropdownMenuItem>, cx: &Context<Self>,
	) -> Div {
		let open = cx.listener(move |menus: &mut Self, _: &ClickEvent, _, cx| {
			menus.open = Some(menu);
			cx.notify();
		});
		let dismiss = cx.listener(|menus: &mut Self, request: &DismissRequest, _, cx| {
			let closed = match request {
				DismissRequest::ClickOutside => "menu by a tap outside",
				DismissRequest::Back => "menu by back",
				_ => "menu by something else",
			};
			menus.close(closed, cx);
		});
		div()
			.child(button.on_click(open))
			.when(self.open == Some(menu), |anchor| {
				anchor.child(DropdownMenu::new("menu", dismiss).children(items))
			})
	}

	fn dialog(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let dismiss = cx.listener(|menus: &mut Self, request: &DismissRequest, _, cx| {
			let closed = match request {
				DismissRequest::ClickOutside => "dialog by a tap outside",
				DismissRequest::Back => "dialog by back",
				_ => "dialog by something else",
			};
			menus.dialog = false;
			menus.close(closed, cx);
		});
		let done = cx.listener(|menus: &mut Self, _: &ClickEvent, _, cx| {
			menus.dialog = false;
			menus.close("dialog by Done", cx);
		});
		let items = vec![
			item("rename", "Rename", cx),
			item("duplicate", "Duplicate", cx),
		];
		BasicAlertDialog::new("Edit file", dismiss)
			.child(
				div()
					.flex()
					.flex_col()
					.items_start()
					.gap_y(px(16.))
					.p(px(24.))
					.rounded(theme.shapes.extra_large)
					.bg(scheme.surface_container_high)
					.text_color(scheme.on_surface_variant)
					.type_style(theme.typography.body_medium)
					.child("What to do with the file?")
					.child(self.anchor(
						Button::text("options", "Options"),
						Menu::InDialog,
						items,
						cx,
					))
					.child(Button::text("done", "Done").on_click(done)),
			)
			.into_any_element()
	}
}

fn item(
	id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &Context<Menus>,
) -> DropdownMenuItem {
	let text = text.into();
	let picked = text.clone();
	DropdownMenuItem::new(id, text).on_click(cx.listener(
		move |menus: &mut Menus, _: &ClickEvent, _, cx| {
			menus.picked.clone_from(&picked);
			menus.open = None;
			cx.notify();
		},
	))
}
