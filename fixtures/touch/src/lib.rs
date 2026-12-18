//! A gpui-android app with mouse listeners: a pad at the bottom of the screen, and what the finger
//! did last on it.

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	App, Application, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
	Result, SharedString, Window, WindowHandle, WindowOptions, div, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Touch {
	last: SharedString,
}

impl Touch {
	fn show(&mut self, what: &str, position: Point<Pixels>, cx: &mut Context<Self>) {
		let x = f32::from(position.x);
		let y = f32::from(position.y);
		self.last = format!("{what} {x:.0}, {y:.0}").into();
		cx.notify();
	}
}

impl Render for Touch {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let down = cx.listener(|touch: &mut Self, event: &MouseDownEvent, _, cx| {
			touch.show("Down at", event.position, cx);
		});
		let moved = cx.listener(|touch: &mut Self, event: &MouseMoveEvent, _, cx| {
			touch.show("Move to", event.position, cx);
		});
		let up = cx.listener(|touch: &mut Self, event: &MouseUpEvent, _, cx| {
			touch.show("Up at", event.position, cx);
		});
		let up_out = cx.listener(|touch: &mut Self, event: &MouseUpEvent, _, cx| {
			touch.show("Up outside at", event.position, cx);
		});
		let pad = div()
			.p_4()
			.bg(rgb(0x58_65f2))
			.on_mouse_down(MouseButton::Left, down)
			.on_mouse_move(moved)
			.on_mouse_up(MouseButton::Left, up)
			.on_mouse_up_out(MouseButton::Left, up_out)
			.child("Pad")
			.child(div().pt_4().child("Still the pad"));
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(self.last.clone())
			.child(div().pt_4().child("Outside the pad"))
			.child(div().flex_grow_1())
			.child(div().pt_4().child(pad))
	}
}

/// Opens the app's window, with no touch made.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Touch>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Touch {
			last: "No touch yet".into(),
		})
	})
}
