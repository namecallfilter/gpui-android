//! The smallest gpui-android app: one screen of text.

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	App, Application, Result, SharedString, Window, WindowHandle, WindowOptions, div, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open("Android".into(), cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Hello {
	name: SharedString,
}

impl Render for Hello {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(Greeting {
				name: self.name.clone(),
			})
			.child("Every text on this screen is an Android view, placed by a layout that runs on the main thread.")
	}
}

#[derive(IntoElement)]
struct Greeting {
	name: SharedString,
}

impl RenderOnce for Greeting {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		div()
			.pb_2()
			.text_xl()
			.child(format!("Hello, {}!", self.name))
	}
}

/// Opens the app's window, greeting `name`.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(name: SharedString, cx: &mut App) -> Result<WindowHandle<Hello>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello { name }))
}
