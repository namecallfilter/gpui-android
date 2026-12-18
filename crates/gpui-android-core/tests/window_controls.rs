//! The app asks the host to keep the screen on, to lock its orientation and to hide the system bars.
//! The host registers the methods by these names and with these arguments.

use gpui::android::{AppExt, HostRequest, NodeId, RequestId, ScreenOrientation, TestApp};
use gpui::prelude::*;
use gpui::{Window, WindowOptions, div};

/// Toggles fullscreen when it is clicked.
struct Screen;

impl Render for Screen {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div().id("screen").on_click(|_, window, _| {
			let before = window.is_fullscreen();
			window.toggle_fullscreen();
			assert_ne!(window.is_fullscreen(), before);
		})
	}
}

fn call(request: u64, name: &'static str, arguments: &str) -> HostRequest {
	HostRequest::Call {
		request: RequestId(request),
		name,
		arguments: arguments.to_owned(),
	}
}

#[test]
fn the_host_is_asked_for_each_control_in_order() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.set_keep_screen_on(true);
		cx.set_keep_screen_on(false);
		cx.set_screen_orientation(Some(ScreenOrientation::Portrait));
		cx.set_screen_orientation(Some(ScreenOrientation::Landscape));
		cx.set_screen_orientation(None);
		cx.open_window(WindowOptions::default(), |window, cx| {
			assert!(!window.is_fullscreen(), "a window opens with its bars");
			cx.new(|_| Screen)
		})
		.expect("the app has no window yet");
	});
	assert_eq!(app.take_host_requests(), [
		call(1, "gpui.set_keep_screen_on", r#"{"keep_on":true}"#),
		call(2, "gpui.set_keep_screen_on", r#"{"keep_on":false}"#),
		call(
			3,
			"gpui.set_screen_orientation",
			r#"{"orientation":"portrait"}"#
		),
		call(
			4,
			"gpui.set_screen_orientation",
			r#"{"orientation":"landscape"}"#
		),
		call(5, "gpui.set_screen_orientation", r#"{"orientation":null}"#),
	]);

	app.click(NodeId(0));
	app.click(NodeId(0));
	assert_eq!(app.take_host_requests(), [
		call(6, "gpui.set_fullscreen", r#"{"fullscreen":true}"#),
		call(7, "gpui.set_fullscreen", r#"{"fullscreen":false}"#),
	]);
}
