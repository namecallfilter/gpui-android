//! A gpui-android app with state: a count, the buttons that change it, and what made the last
//! click on one. The count and the buttons have test tags, which its tests find them by.

use gpui::android::{AccessibleElement, ClickSource, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Result, Stateful, Window, WindowHandle, WindowOptions, div,
	rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Counter {
	count: u32,
	last_click: Option<ClickSource>,
}

impl Render for Counter {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let add_one = cx.listener(|counter: &mut Self, event: &ClickEvent, _, cx| {
			counter.count += 1;
			counter.last_click = Some(event.source());
			cx.notify();
		});
		let reset = cx.listener(|counter: &mut Self, event: &ClickEvent, _, cx| {
			counter.count = 0;
			counter.last_click = Some(event.source());
			cx.notify();
		});
		let last_click = match self.last_click {
			None => "none",
			Some(ClickSource::Touch) => "touch",
			Some(ClickSource::Keyboard) => "keyboard",
			Some(ClickSource::Accessibility) => "accessibility",
			Some(ClickSource::Mouse) => "mouse",
		};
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
			.child(button("add-one", "Add one").on_click(add_one))
			.child(div().pt_2().child(button("reset", "Reset").on_click(reset)))
			.child(div().pt_4().child(format!("Last click: {last_click}")))
	}
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.test_tag(id)
		.p_4()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.child(label)
}

/// Opens the app's window, with the count at zero and no click made.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Counter>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Counter {
			count: 0,
			last_click: None,
		})
	})
}
