//! A web view is a native view of the plugin's name, whose arguments are its URL.

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{Window, WindowOptions};
use gpui_android_webview::{NATIVE_VIEW, web_view};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

struct Page;

impl Render for Page {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		web_view("https://example.com")
	}
}

#[test]
fn a_web_view_is_sent_the_plugins_name_and_its_url() {
	let mut app = TestApp::new();
	app.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Page)))
		.expect("the app has no window yet");
	let mut sent = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				sent.extend(props.filter_map(|change| match change {
					PropChange::Set(Prop::NativeViewName(name)) => Some(format!("name {name}")),
					PropChange::Set(Prop::NativeViewArguments(arguments)) => {
						Some(format!("arguments {arguments}"))
					}
					_ => None,
				}));
			}
		}
	}
	assert_eq!(sent, [
		format!("name {NATIVE_VIEW}"),
		r#"arguments {"url":"https://example.com"}"#.to_owned(),
	]);
}
