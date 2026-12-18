//! The system's tonal palettes: a row for each, of a swatch 16 dp square in the color of each of
//! its shades from 0 to 1000, followed by its name, or a line that says the system has none.

use gpui::android::{SafeAreaElement, TonalPalette, WindowExt};
use gpui::prelude::*;
use gpui::{App, Application, Div, Result, Window, WindowHandle, WindowOptions, div, px, white};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Palettes;

impl Render for Palettes {
	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let screen = div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_xs();
		let Some(palette) = window.system_palette() else {
			return screen.child("No system palette");
		};
		screen
			.child(row("accent1", &palette.accent1))
			.child(row("accent2", &palette.accent2))
			.child(row("accent3", &palette.accent3))
			.child(row("neutral1", &palette.neutral1))
			.child(row("neutral2", &palette.neutral2))
			.when_some(palette.error, |screen, error| {
				screen.child(row("error", &error))
			})
	}
}

fn row(name: &'static str, palette: &TonalPalette) -> Div {
	div()
		.flex()
		.items_center()
		.gap_x(px(8.))
		.child(
			div()
				.flex()
				.children(palette.shades.map(|color| div().size(px(16.)).bg(color))),
		)
		.child(name)
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Palettes>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Palettes))
}
