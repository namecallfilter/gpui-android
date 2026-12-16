//! A page in the `WebView` of the `gpui-native-webview` plugin, which buttons above it change. The
//! view loads each page from a `data:` URL, so the example needs no network.

use gpui::native::SafeAreaElement;
use gpui::prelude::*;
use gpui::{App, Application, Result, Window, WindowHandle, WindowOptions, div, rgb};
use gpui_native_webview::web_view;

#[gpui::native::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The titles of the pages that the buttons load, in their order.
pub const PAGES: [&str; 2] = ["One", "Two"];

/// The app's one screen.
#[derive(Debug)]
pub struct Pages {
	shown: &'static str,
}

impl Render for Pages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let buttons = PAGES.map(|title| {
			div()
				.id(title)
				.p_4()
				.bg(rgb(0x58_65f2))
				.text_color(rgb(0xff_ffff))
				.on_click(cx.listener(move |pages: &mut Self, _, _, cx| {
					pages.shown = title;
					cx.notify();
				}))
				.child(format!("Page {title}"))
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0xff_ffff))
			.child(div().flex().gap_2().p_2().children(buttons))
			.child(
				web_view(&format!(
					"data:text/html,<title>{0}</title><h1>Page {0}</h1>",
					self.shown
				))
				.w_full()
				.flex_1(),
			)
	}
}

/// Opens the app's window, which shows the first page.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Pages>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Pages { shown: PAGES[0] })
	})
}
