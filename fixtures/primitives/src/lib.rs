//! A gpui-android app that uses what Android has for every app, with no Android code of its own.
//! Its buttons copy a text with metadata that only an app like this one reads, paste what is on the
//! clipboard into a line if it is text, open a web page in the browser and in a Custom Tab, give
//! haptic feedback, show a toast and copy a secret.

use gpui::android::{AppExt, HapticFeedback, SafeAreaElement, ToastDuration};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, ClipboardItem, Result, SharedString, Window, WindowHandle,
	WindowOptions, black, div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const PAGE: &str = "https://example.com/gpui";

/// The app's one screen.
pub struct Screen {
	pasted: SharedString,
}

impl Screen {
	fn paste(&mut self, cx: &mut Context<Self>) {
		let item = if cx.has_clipboard_text() {
			cx.read_from_clipboard()
		} else {
			None
		};
		self.pasted = match item {
			Some(item) => {
				let text = item.text().unwrap_or_default();
				match item.metadata() {
					Some(metadata) => format!("Pasted: {text}, with {metadata}").into(),
					None => format!("Pasted: {text}").into(),
				}
			}
			None => "Pasted: no text".into(),
		};
	}
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child(self.pasted.clone())
			.child(button(cx, "Copy", |_, cx| {
				let metadata = "metadata".to_owned();
				cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
					"Grüße 👋".to_owned(),
					metadata,
				));
			}))
			.child(button(cx, "Paste", Self::paste))
			.child(button(cx, "Open page", |_, cx| cx.open_url(PAGE)))
			.child(button(cx, "Open tab", |_, cx| cx.open_custom_tab(PAGE)))
			.child(button(cx, "Confirm", |_, cx| {
				cx.perform_haptic_feedback(HapticFeedback::Confirm);
			}))
			.child(button(cx, "Toast", |_, cx| {
				cx.show_toast("Hello from Rust", ToastDuration::Short);
			}))
			.child(button(cx, "Copy secret", |_, cx| {
				cx.write_sensitive_to_clipboard(ClipboardItem::new_string("hunter2".to_owned()));
			}))
	}
}

fn button(
	cx: &mut Context<Screen>, label: &'static str, click: fn(&mut Screen, &mut Context<Screen>),
) -> impl IntoElement + use<> {
	div()
		.id(label)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(
			cx.listener(move |screen: &mut Screen, _: &ClickEvent, _, cx| {
				click(screen, cx);
				cx.notify();
			}),
		)
}

/// Opens the app's window, with nothing pasted.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Screen {
			pasted: "Pasted: nothing yet".into(),
		})
	})
}
