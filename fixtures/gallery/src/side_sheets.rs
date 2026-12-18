use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Entity, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{
	Button, DrawerState, DrawerValue, IconButton, ModalSideSheet, StandardSideSheet, Theme,
	TypeStyleExt,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Side sheets",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| {
		let modal = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		let standard = cx.new(|cx| DrawerState::new(DrawerValue::Closed, cx));
		cx.observe(&modal, |_, _, cx| cx.notify()).detach();
		cx.observe(&standard, |_, _, cx| cx.notify()).detach();
		SideSheets { modal, standard }
	})
	.into()
}

struct SideSheets {
	modal: Entity<DrawerState>,
	standard: Entity<DrawerState>,
}

impl Render for SideSheets {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let modal_open = self.modal.read(cx).is_open();
		let standard_open = self.standard.read(cx).target_value() == DrawerValue::Open;
		let line = format!(
			"The modal side sheet {}, the standard side sheet {}",
			if modal_open { "open" } else { "closed" },
			if self.standard.read(cx).is_open() {
				"open"
			} else {
				"closed"
			},
		);
		let toggle = if standard_open {
			"Close the standard side sheet"
		} else {
			"Open the standard side sheet"
		};
		let modal = self.modal_sheet(cx);
		let standard = self.standard_sheet(cx);
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(line)
			.child(
				Button::filled("open-modal", "Open the modal side sheet").on_click(cx.listener(
					|sheets, _, _, cx| {
						sheets.modal.update(cx, |state, cx| state.open(cx).detach());
					},
				)),
			)
			.child(modal)
			.child(
				Button::filled("toggle-standard", toggle).on_click(cx.listener(
					move |sheets, _, _, cx| {
						sheets.standard.update(cx, |state, cx| {
							if standard_open {
								state.close(cx).detach();
							} else {
								state.open(cx).detach();
							}
						});
					},
				)),
			)
			.child(
				div()
					.flex()
					.w_full()
					.h(px(280.))
					.child(
						div()
							.flex()
							.flex_1()
							.min_w_0()
							.items_center()
							.justify_center()
							.child("Main content"),
					)
					.child(standard),
			)
	}
}

impl SideSheets {
	fn modal_sheet(&self, cx: &mut Context<Self>) -> ModalSideSheet {
		let close = IconButton::standard("close-sheet", "Close", svg().path("icons/close.svg"))
			.on_click(cx.listener(Self::close_modal));
		let actions = div()
			.flex()
			.gap_x(px(8.))
			.p(px(24.))
			.child(Button::text("apply", "Apply").on_click(cx.listener(Self::close_modal)))
			.child(Button::text("cancel", "Cancel").on_click(cx.listener(Self::close_modal)));
		let typography = &Theme::global(cx).typography;
		ModalSideSheet::new(&self.modal)
			.child(
				div()
					.flex()
					.items_center()
					.justify_between()
					.pl(px(24.))
					.pr(px(12.))
					.py(px(12.))
					.type_style(typography.title_large)
					.child("Filters")
					.child(close),
			)
			.child(
				div()
					.flex_1()
					.px(px(24.))
					.type_style(typography.body_medium)
					.child("Show only what matches."),
			)
			.child(actions)
	}

	fn close_modal(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
		self.modal.update(cx, |state, cx| state.close(cx).detach());
	}

	fn standard_sheet(&self, cx: &App) -> StandardSideSheet {
		let typography = &Theme::global(cx).typography;
		StandardSideSheet::new(&self.standard)
			.child(
				div()
					.px(px(24.))
					.py(px(16.))
					.type_style(typography.title_large)
					.child("Details"),
			)
			.child(
				div()
					.px(px(24.))
					.type_style(typography.body_medium)
					.child("More about what is selected."),
			)
	}
}
