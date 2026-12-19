use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, Entity, Window, div, px, svg};
use gpui_android_components::{
	Button, SnackbarHost, SnackbarHostState, SnackbarResult, SnackbarVisuals,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Snackbars",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| Snackbars {
		state: cx.new(|_| SnackbarHostState::default()),
		result: "nothing yet",
	})
	.into()
}

struct Snackbars {
	state: Entity<SnackbarHostState>,
	result: &'static str,
}

impl Render for Snackbars {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let show = |visuals: fn() -> SnackbarVisuals| {
			cx.listener(move |snackbars: &mut Self, _: &ClickEvent, _, cx| {
				snackbars.show(visuals(), cx);
			})
		};
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(
				Button::filled("show", "Show snackbar")
					.on_click(show(|| SnackbarVisuals::new("Photo archived"))),
			)
			.child(
				Button::filled("show-action", "Show snackbar with action").on_click(show(|| {
					SnackbarVisuals::new("Draft deleted")
						.action_label("Undo")
						.with_dismiss_action(true)
				})),
			)
			.child(format!("Result: {}", self.result))
			.child(
				SnackbarHost::new("snackbars", self.state.clone())
					.dismiss_icon(svg().path("icons/close.svg")),
			)
	}
}

impl Snackbars {
	fn show(&mut self, visuals: SnackbarVisuals, cx: &mut Context<Self>) {
		let shown = self.state.update(cx, |state, cx| state.show(visuals, cx));
		cx.spawn(async move |snackbars, cx| {
			let result = match shown.await {
				SnackbarResult::Dismissed => "Dismissed",
				SnackbarResult::ActionPerformed => "Action performed",
			};
			let _ = snackbars.update(cx, |snackbars, cx| {
				snackbars.result = result;
				cx.notify();
			});
		})
		.detach();
	}
}
