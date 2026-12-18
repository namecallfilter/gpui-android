//! A view whose tree a test can swap, shared by the tests that read batches.

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{AnyElement, Entity, Window, WindowOptions};

/// Renders whatever `build` returns.
pub struct Screen {
	pub build: fn() -> AnyElement,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)()
	}
}

/// Opens a window that shows `build`'s tree.
pub fn open(app: &mut TestApp, build: fn() -> AnyElement) -> Entity<Screen> {
	app.update(|cx| {
		let screen = cx.new(|_| Screen { build });
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	})
}

/// Makes `screen` show `build`'s tree from the next render on.
pub fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn() -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
}
