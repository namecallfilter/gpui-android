//! Hybrid layout fixture embedding a Jetpack Compose view (registered on Android under `"compose"`)
//! between two native text views, with two more windows for host views of their own.
//!
//! Verifies that the Compose view takes the padded width and shifts trailing content as its
//! measured height changes, and that the host shows each window in its own view.

use gpui::android::{SafeAreaElement, native_view};
use gpui::prelude::*;
use gpui::{App, Application, Result, Window, WindowHandle, WindowOptions, div, px, rgb, white};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
		open_panes(cx).expect("the app has no window of a pane's name yet");
	});
}

/// The text above the Compose view.
pub const ABOVE: &str = "Above the Compose view";
/// The text under the Compose view.
pub const BELOW: &str = "Below the Compose view";
/// The room between the Compose view and each text, in dp.
pub const GAP: f32 = 16.;

/// The names of the windows that show a [`Pane`].
pub const PANES: [&str; 2] = ["left", "right"];

/// The screen of the window that has no name.
#[derive(Debug)]
pub struct Hybrid;

impl Render for Hybrid {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.gap_y(px(GAP))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(rgb(0x1e_1f22))
			.child(ABOVE)
			.child(native_view("compose").w_full())
			.child(BELOW)
	}
}

/// What a window with a name shows: that name, and how many taps the window has taken.
#[derive(Debug)]
pub struct Pane {
	name: &'static str,
	taps: u32,
}

impl Render for Pane {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id(self.name)
			.flex()
			.items_center()
			.justify_center()
			.size_full()
			.bg(rgb(0xe8_def8))
			.text_color(rgb(0x1e_1f22))
			.on_click(cx.listener(|pane, _, _, cx| {
				pane.taps += 1;
				cx.notify();
			}))
			.child(format!("{}: {} taps", self.name, self.taps))
	}
}

/// Opens the window that has no name.
///
/// # Errors
///
/// Returns an error if that window is already open.
pub fn open(cx: &mut App) -> Result<WindowHandle<Hybrid>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hybrid))
}

/// Opens a window for each of [`PANES`].
///
/// # Errors
///
/// Returns an error if one of those windows is already open.
pub fn open_panes(cx: &mut App) -> Result<()> {
	for name in PANES {
		let options = WindowOptions {
			name: Some(name.into()),
		};
		cx.open_window(options, |_, cx| cx.new(|_| Pane { name, taps: 0 }))?;
	}
	Ok(())
}
