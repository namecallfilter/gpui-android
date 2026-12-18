//! Material 3 podcast and video player with Discover, Library, and Queue screens, a draggable
//! mini-player and now-playing sheet, full-screen video, picture-in-picture, and Android media
//! session controls.

pub mod catalog;
mod discover;
mod episode_row;
mod icons;
mod library;
mod now_playing;
mod queue;
mod root;
pub mod session;

use gpui::components::Theme;
use gpui::prelude::*;
use gpui::{App, Application, Result, WindowHandle, WindowOptions};

pub use crate::icons::Assets;
pub use crate::root::Root;

#[gpui::android::main]
fn main() {
	Application::new().with_assets(Assets).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// Gives the app Material's expressive theme in the system's colors, and opens its window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Root>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx| Root::new(window, cx))
	})
}
