use gpui::prelude::*;
use gpui::{AnyView, App, Window, div, px, svg};
use gpui_android_components::{
	Button, DismissRequest, IconButton, ModalWideNavigationRail, WideNavigationRail,
	WideNavigationRailItem,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Navigation rails",
	view,
};

const DISABLED: &str = "Disabled";

const ITEMS: [(&str, &str); 4] = [
	("Add", "icons/add.svg"),
	("Search all your files", "icons/search.svg"),
	("Close", "icons/close.svg"),
	(DISABLED, "icons/close.svg"),
];

const MODAL_ITEMS: [(&str, &str); 2] = [
	("Visible", "icons/visibility.svg"),
	("Hidden", "icons/visibility_off.svg"),
];

const HIDING_ITEMS: [(&str, &str); 2] = [("New", "icons/add.svg"), ("Find", "icons/search.svg")];

const HEIGHT: f32 = 480.;

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| NavigationRails {
		expanded: false,
		selected: 0,
		modal: ModalRail::default(),
		hiding: ModalRail::default(),
		clicks: 0,
		clicked: None,
		collapse_asked_by: "nothing yet",
	})
	.into()
}

struct NavigationRails {
	expanded: bool,
	selected: usize,
	modal: ModalRail,
	hiding: ModalRail,
	clicks: u32,
	clicked: Option<&'static str>,
	collapse_asked_by: &'static str,
}

#[derive(Default)]
struct ModalRail {
	expanded: bool,
	selected: usize,
}

impl Render for NavigationRails {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle = if self.expanded { "Collapse" } else { "Expand" };
		let header = IconButton::standard("toggle", toggle, svg().path("icons/menu.svg")).on_click(
			cx.listener(|rails, _, _, cx| {
				rails.expanded = !rails.expanded;
				cx.notify();
			}),
		);
		let items = ITEMS.into_iter().enumerate().map(|(index, (label, icon))| {
			WideNavigationRailItem::new(label, label, svg().path(icon), index == self.selected)
				.disabled(label == DISABLED)
				.on_click(cx.listener(move |rails, _, _, cx| {
					rails.selected = index;
					rails.clicks += 1;
					rails.clicked = Some(label);
					cx.notify();
				}))
		});
		let rail = WideNavigationRail::new("rail")
			.expanded(self.expanded)
			.header(header)
			.items(items);
		let modal_toggle = if self.modal.expanded {
			"Collapse the modal rail"
		} else {
			"Expand the modal rail"
		};
		let modal_header =
			IconButton::standard("modal-toggle", modal_toggle, svg().path("icons/menu.svg"))
				.on_click(cx.listener(|rails, _, _, cx| {
					rails.modal.expanded = !rails.modal.expanded;
					cx.notify();
				}));
		let modal = self
			.modal("modal", |rails| &mut rails.modal, MODAL_ITEMS, cx)
			.header(modal_header)
			.pane_title("Modal rail");
		let hiding = self
			.modal("hiding", |rails| &mut rails.hiding, HIDING_ITEMS, cx)
			.hide_on_collapse(true)
			.pane_title("Hiding rail");
		let line = match self.clicked {
			Some(label) => format!("Clicks: {}, the last on {label}", self.clicks),
			None => "Clicks: 0".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(
				Button::filled("show-hiding", "Show hiding rail").on_click(cx.listener(
					|rails, _, _, cx| {
						rails.hiding.expanded = true;
						cx.notify();
					},
				)),
			)
			.child(line)
			.child(format!("Collapse asked by: {}", self.collapse_asked_by))
			.child(
				div()
					.flex()
					.h(px(HEIGHT))
					.child(rail)
					.child(modal)
					.child(hiding),
			)
	}
}

impl NavigationRails {
	fn modal(
		&mut self, id: &'static str, rail: fn(&mut Self) -> &mut ModalRail,
		items: [(&'static str, &'static str); 2], cx: &mut Context<Self>,
	) -> ModalWideNavigationRail {
		let ModalRail { expanded, selected } = *rail(self);
		let items = items.into_iter().enumerate().map(|(index, (label, icon))| {
			WideNavigationRailItem::new(label, label, svg().path(icon), index == selected).on_click(
				cx.listener(move |rails, _, _, cx| {
					*rail(rails) = ModalRail {
						expanded: false,
						selected: index,
					};
					rails.clicks += 1;
					rails.clicked = Some(label);
					cx.notify();
				}),
			)
		});
		let collapse = cx.listener(move |rails, request: &DismissRequest, _, cx| {
			rails.collapse_asked_by = match request {
				DismissRequest::ClickOutside => "a tap outside",
				DismissRequest::Back => "back",
				DismissRequest::Drag => "a drag",
				_ => "something else",
			};
			rail(rails).expanded = false;
			cx.notify();
		});
		ModalWideNavigationRail::new(id, collapse)
			.expanded(expanded)
			.items(items)
	}
}
