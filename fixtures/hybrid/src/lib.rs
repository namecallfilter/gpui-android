//! Hybrid layout fixture embedding a Jetpack Compose view (registered on Android under `"compose"`)
//! between two native text views, with two more windows for host views of their own.
//!
//! Verifies that the Compose view takes the padded width and shifts trailing content as its
//! measured height changes, that it keeps its view as a button moves it into a box under the texts
//! and back, and that the host shows each window in its own view.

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
/// The label of the button that moves the Compose view into a box under the texts, or back.
pub const MOVE: &str = "Move the Compose view";

/// The names of the windows that show a [`Pane`].
pub const PANES: [&str; 2] = ["left", "right"];

/// The screen of the window that has no name.
#[derive(Debug)]
pub struct Hybrid {
	/// Whether the Compose view is in the box under the texts, rather than between them.
	moved: bool,
}

impl Render for Hybrid {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let compose = || native_view("compose").key("compose").w_full();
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
			.when(!self.moved, |screen| screen.child(compose()))
			.child(BELOW)
			.child(
				div()
					.id("move")
					.p(px(12.))
					.bg(rgb(0x58_65f2))
					.text_color(white())
					.on_click(cx.listener(|hybrid: &mut Self, _, _, cx| {
						hybrid.moved = !hybrid.moved;
						cx.notify();
					}))
					.child(MOVE),
			)
			.when(self.moved, |screen| {
				screen.child(div().p(px(GAP)).bg(rgb(0xe8_def8)).child(compose()))
			})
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
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Hybrid { moved: false })
	})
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
