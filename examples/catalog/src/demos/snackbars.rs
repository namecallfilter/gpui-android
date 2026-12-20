use gpui::components::{
	Button, SnackbarDuration, SnackbarHost, SnackbarHostState, SnackbarResult, SnackbarVisuals,
};
use gpui::prelude::*;
use gpui::{
	AnyView, App, ClickEvent, Entity, SharedString, Window, div, material_symbols as symbols, px,
};

use crate::ui::Ui;

pub(crate) fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|cx| Snackbars {
		state: cx.new(|_| SnackbarHostState::default()),
		result: None,
	})
	.into()
}

struct Snackbars {
	state: Entity<SnackbarHostState>,
	result: Option<SharedString>,
}

impl Snackbars {
	fn show(&mut self, visuals: SnackbarVisuals, cx: &mut Context<Self>) {
		let shown = self.state.update(cx, |state, cx| state.show(visuals, cx));
		cx.spawn(async move |snackbars, cx| {
			let result = match shown.await {
				SnackbarResult::Dismissed => "Snackbar dismissed",
				SnackbarResult::ActionPerformed => "Action tapped",
			};
			snackbars
				.update(cx, |snackbars, cx| {
					snackbars.result = Some(result.into());
					cx.notify();
				})
				.ok();
		})
		.detach();
	}
}

impl Render for Snackbars {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let ui = Ui::of(window, cx);
		let show = |visuals: fn() -> SnackbarVisuals| {
			cx.listener(move |snackbars: &mut Self, _: &ClickEvent, _, cx| {
				snackbars.show(visuals(), cx);
			})
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(28.))
			.child(ui.sample(
				"Snackbars",
				"Brief messages about what the app did, at the bottom of the screen. Each waits for the one before it.",
				div()
					.flex()
					.flex_col()
					.items_start()
					.gap_y(px(12.))
					.child(Button::filled("message", "Message only").on_click(show(|| SnackbarVisuals::new("Photo archived"))))
					.child(Button::tonal("action", "With an action").on_click(show(|| {
						SnackbarVisuals::new("Draft deleted").action_label("Undo")
					})))
					.child(Button::outlined("long", "Long, with close").on_click(show(|| {
						SnackbarVisuals::new("Can't send the photo right now. It will go as soon as you are back online.")
							.action_label("Retry")
							.with_dismiss_action(true)
							.duration(SnackbarDuration::Indefinite)
					})))
					.child(ui.status(self.result.clone().unwrap_or_else(|| "Show a snackbar".into()))),
			))
			.child(SnackbarHost::new("snackbars", self.state.clone()).dismiss_icon(symbols::CLOSE.svg()))
	}
}
