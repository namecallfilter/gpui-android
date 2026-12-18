//! A gpui-android app with a list: the people waiting, and the buttons that add one and serve the
//! first.

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Result, Stateful, Window, WindowHandle, WindowOptions, div, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Queue {
	waiting: Vec<String>,
	joined: u32,
}

impl Render for Queue {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let add = cx.listener(|queue: &mut Self, _, _, cx| {
			queue.joined += 1;
			queue.waiting.push(format!("Guest {}", queue.joined));
			cx.notify();
		});
		// The button serves the guest it names, so a second tap on it made before the screen
		// names the next guest serves nobody.
		let serve = self.waiting.first().cloned().map(|first| {
			let label = format!("Serve {first}");
			let serve = cx.listener(move |queue: &mut Self, _, _, cx| {
				queue.waiting.retain(|guest| *guest != first);
				cx.notify();
			});
			div().pt_2().child(button("serve", label).on_click(serve))
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(button("add", "Add a guest").on_click(add))
			.children(serve)
			.child(
				div()
					.id("waiting")
					.flex()
					.flex_col()
					.pt_4()
					.children(self.waiting.iter().cloned()),
			)
	}
}

fn button(id: &'static str, label: impl IntoElement) -> Stateful<Div> {
	div().id(id).p_4().bg(rgb(0x58_65f2)).child(label)
}

/// Opens the app's window, with nobody waiting.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Queue>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Queue {
			waiting: Vec::new(),
			joined: 0,
		})
	})
}
