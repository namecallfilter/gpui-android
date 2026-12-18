use gpui::prelude::*;
use gpui::{AnyView, App, ClickEvent, ReadGlobal, Window, div, px, svg};
use gpui_android_components::{
	AlertDialog, BasicAlertDialog, Button, DismissRequest, Theme, TypeStyleExt,
};

use crate::Section;

pub(crate) const SECTION: Section = Section {
	name: "Dialogs",
	view,
};

fn view(_: &mut Window, cx: &mut App) -> AnyView {
	cx.new(|_| Dialogs {
		shown: None,
		closed_by: "nothing yet",
	})
	.into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
	Alert,
	WithIcon,
	Basic,
}

struct Dialogs {
	shown: Option<Dialog>,
	closed_by: &'static str,
}

impl Render for Dialogs {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let show = |dialog: Dialog| {
			cx.listener(move |dialogs: &mut Self, _: &ClickEvent, _, cx| {
				dialogs.shown = Some(dialog);
				cx.notify();
			})
		};
		let close = |by: &'static str| {
			cx.listener(move |dialogs: &mut Self, _: &ClickEvent, _, cx| dialogs.close(by, cx))
		};
		let dismiss = cx.listener(|dialogs: &mut Self, request: &DismissRequest, _, cx| {
			let by = match request {
				DismissRequest::ClickOutside => "a tap outside",
				DismissRequest::Back => "back",
				_ => "something else",
			};
			dialogs.close(by, cx);
		});
		let dialog = self.shown.map(|dialog| match dialog {
			Dialog::Alert => AlertDialog::new(
				dismiss,
				Button::text("discard", "Discard").on_click(close("Discard")),
			)
			.dismiss_button(Button::text("cancel", "Cancel").on_click(close("Cancel")))
			.title("Discard draft?")
			.text("Your draft will be lost.")
			.into_any_element(),
			Dialog::WithIcon => {
				AlertDialog::new(dismiss, Button::text("add", "Add").on_click(close("Add")))
					.dismiss_button(Button::text("not-now", "Not now").on_click(close("Not now")))
					.icon(svg().path("icons/add.svg"))
					.title("Add a contact?")
					.text("Contacts that you add are kept on this device.")
					.into_any_element()
			}
			Dialog::Basic => {
				let theme = Theme::global(cx);
				let scheme = theme.colors.scheme(window);
				BasicAlertDialog::new("Pick a color", dismiss)
					.child(
						div()
							.flex()
							.flex_col()
							.gap_y(px(16.))
							.p(px(24.))
							.rounded(theme.shapes.extra_large)
							.bg(scheme.surface_container_high)
							.text_color(scheme.on_surface_variant)
							.type_style(theme.typography.body_medium)
							.child("Red, green or blue?")
							.child(
								div()
									.flex()
									.justify_end()
									.child(Button::text("done", "Done").on_click(close("Done"))),
							),
					)
					.into_any_element()
			}
		});
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.child(Button::filled("show-alert", "Show alert dialog").on_click(show(Dialog::Alert)))
			.child(
				Button::filled("show-icon", "Show dialog with icon")
					.on_click(show(Dialog::WithIcon)),
			)
			.child(Button::filled("show-basic", "Show basic dialog").on_click(show(Dialog::Basic)))
			.child(format!("Closed by: {}", self.closed_by))
			.children(dialog)
	}
}

impl Dialogs {
	fn close(&mut self, by: &'static str, cx: &mut Context<Self>) {
		self.shown = None;
		self.closed_by = by;
		cx.notify();
	}
}
