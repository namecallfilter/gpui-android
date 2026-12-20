use gpui::android::{BackEvent, BackHandlingElement};
use gpui::components::{
	ExtendedFloatingActionButton, FloatingActionButton, FloatingActionButtonMenu,
	FloatingActionButtonMenuItem, Switch, ToggleFloatingActionButton,
};
use gpui::material_symbols::{self as symbols, Symbol};
use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Div, SharedString, Stateful, Window, div, px};

use crate::ui::Ui;

const ITEMS: [(&str, Symbol); 4] = [
	("Note", symbols::DESCRIPTION),
	("Photo", symbols::PHOTO_CAMERA),
	("Voice", symbols::MIC),
	("Link", symbols::LINK),
];

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Fabs {
		extended: true,
		menu: false,
		tapped: None,
	})
	.into()
}

struct Fabs {
	extended: bool,
	menu: bool,
	tapped: Option<SharedString>,
}

impl Fabs {
	fn tap(
		label: &'static str, cx: &Context<Self>,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		cx.listener(move |fabs, _, _, cx| {
			fabs.tapped = Some(label.into());
			fabs.menu = false;
			cx.notify();
		})
	}

	fn expand_menu(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.menu = expanded;
		cx.notify();
	}

	fn menu(&self, ui: &Ui, cx: &Context<Self>) -> Stateful<Div> {
		let toggle = ToggleFloatingActionButton::new(
			"menu",
			"New",
			self.menu,
			symbols::ADD.svg(),
			symbols::CLOSE.svg(),
		)
		.on_change(cx.listener(|fabs, expanded: &bool, _, cx| fabs.expand_menu(*expanded, cx)));
		let items = ITEMS.map(|(text, icon)| {
			FloatingActionButtonMenuItem::new(text, text, icon.svg()).on_click(Self::tap(text, cx))
		});
		ui.frame(px(400.))
			.id("fab-menu")
			.when(self.menu, |frame| {
				frame.on_back(cx.listener(|fabs, _: &BackEvent, _, cx| fabs.expand_menu(false, cx)))
			})
			.children(ui.rows(5))
			.child(
				div()
					.absolute()
					.right(px(16.))
					.bottom(px(16.))
					.child(FloatingActionButtonMenu::new("items", self.menu, toggle).items(items)),
			)
	}
}

impl Render for Fabs {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let sizes = div()
			.flex()
			.flex_wrap()
			.items_end()
			.gap(px(16.))
			.child(
				FloatingActionButton::small("small", "Small", symbols::EDIT.svg())
					.on_click(Self::tap("Small FAB", cx)),
			)
			.child(
				FloatingActionButton::new("baseline", "Compose", symbols::EDIT.svg())
					.on_click(Self::tap("FAB", cx)),
			)
			.child(
				FloatingActionButton::medium("medium", "Medium", symbols::EDIT.svg())
					.on_click(Self::tap("Medium FAB", cx)),
			)
			.child(
				FloatingActionButton::large("large", "Large", symbols::EDIT.svg())
					.on_click(Self::tap("Large FAB", cx)),
			);
		let extended = div()
			.flex()
			.items_center()
			.justify_between()
			.gap_x(px(16.))
			.child(
				ExtendedFloatingActionButton::new("extended", "Compose")
					.icon(symbols::EDIT.svg())
					.expanded(self.extended)
					.on_click(Self::tap("Extended FAB", cx)),
			)
			.child(
				div()
					.flex()
					.items_center()
					.gap_x(px(8.))
					.child(ui.label("Expanded"))
					.child(
						Switch::new("expanded", "Expanded", self.extended).on_change(cx.listener(
							|fabs, expanded: &bool, _, cx| {
								fabs.extended = *expanded;
								cx.notify();
							},
						)),
					),
			);
		let tapped = match &self.tapped {
			Some(label) => format!("Tapped {label}"),
			None => "Tap a FAB".to_owned(),
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(
				ui.sample(
					"FABs",
					"Small, baseline, medium and large: the screen's most important action.",
					div()
						.flex()
						.flex_col()
						.gap_y(px(16.))
						.child(sizes)
						.child(ui.status(tapped)),
				),
			)
			.child(ui.sample(
				"Extended FAB",
				"A label beside the icon; it collapses to a FAB, as it does when content scrolls.",
				extended,
			))
			.child(ui.sample(
				"FAB menu",
				"The FAB turns into a close button and opens related actions above it. Back closes it.",
				self.menu(&ui, cx),
			))
	}
}
