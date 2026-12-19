//! A gpui-android app: a count and a button that adds one to it. Both have test tags, which tests
//! find them by.

use gpui::android::SystemBarIcons;
use gpui::android::prelude::*;
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Result, Window, WindowHandle, WindowOptions, div, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug, Default)]
pub struct Counter {
	count: u32,
}

impl Render for Counter {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let add_one = cx.listener(|counter: &mut Self, _: &ClickEvent, _, cx| {
			counter.count += 1;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.test_tag("count")
					.pb_4()
					.text_xl()
					.child(format!("Count: {}", self.count)),
			)
			.child(
				div()
					.id("add-one")
					.test_tag("add-one")
					.p_4()
					.bg(rgb(0x58_65f2))
					.active(|style| style.bg(rgb(0x47_52c4)))
					.child("Add one")
					.on_click(add_one),
			)
	}
}

/// Opens the app's window, with the count at zero.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Counter>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		// The screen is dark in the system's light mode too.
		window.set_status_bar_icons(SystemBarIcons::Light);
		window.set_navigation_bar_icons(SystemBarIcons::Light);
		cx.new(|_| Counter::default())
	})
}

#[cfg(test)]
mod tests {
	use gpui::android::TestApp;
	use gpui::android::wire::{Batch, Op, Prop, PropChange};

	fn texts(app: &mut TestApp) -> Vec<String> {
		let mut texts = Vec::new();
		for bytes in app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				let Op::SetProps { props, .. } = op else {
					continue;
				};
				for change in props {
					if let PropChange::Set(Prop::Text(text)) = change {
						texts.push(text.to_owned());
					}
				}
			}
		}
		texts
	}

	#[test]
	fn add_one_adds_one_to_the_count() {
		let mut app = TestApp::new();
		app.update(super::open).expect("the app has no window yet");
		let add_one = app.find_tag("add-one").expect("a node is tagged add-one");
		assert_eq!(texts(&mut app), ["Count: 0", "Add one"]);

		app.click(add_one);
		assert_eq!(texts(&mut app), ["Count: 1"]);
	}
}
