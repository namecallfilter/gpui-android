//! Exercises `with_animation` via a repeating spinner, a click-triggered fade box, a
//! thread-blocking button, and render-count and animator-duration-scale readouts.

use std::thread;
use std::time::Duration;

use gpui::android::{StyledExt, WindowExt};
use gpui::prelude::*;
use gpui::{
	Animation, AnimationExt, App, Application, Result, Window, WindowHandle, WindowOptions, div,
	px, rgb, transparent_black, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;
const SIZE: f32 = 40.;
const TURN: Duration = Duration::from_secs(2);
const FADE: Duration = Duration::from_secs(1);
const BLOCKED: Duration = Duration::from_secs(1);

/// The app's one screen.
#[derive(Debug)]
pub struct Animations {
	renders: u32,
	fades: u32,
	spinning: bool,
}

impl Render for Animations {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		// Transparent labels let UI tests locate the animated boxes.
		let spinner = div()
			.size(px(SIZE))
			.bg(rgb(BLUE))
			.text_color(transparent_black())
			.child("Spinner")
			.with_animation("spin", Animation::new(TURN).repeat(), |spinner, delta| {
				spinner.rotate(delta * 360.)
			});
		let faded = div()
			.size(px(SIZE))
			.bg(rgb(RED))
			.text_color(transparent_black())
			.child("Fade box")
			.with_animation(("fade", self.fades), Animation::new(FADE), Styled::opacity);
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.h(px(SIZE))
					.children(self.spinning.then_some(spinner))
					.children((self.fades > 0).then_some(faded)),
			)
			.child(format!("Renders: {}", self.renders))
			.child(div().id("fade").child("Fade").on_click(cx.listener(
				|this: &mut Self, _, _, cx| {
					this.fades += 1;
					cx.notify();
				},
			)))
			.child(
				div()
					.id("block")
					.child("Block")
					.on_click(|_, _, _| thread::sleep(BLOCKED)),
			)
			.child(div().id("stop").child("Stop").on_click(cx.listener(
				|this: &mut Self, _, _, cx| {
					this.spinning = false;
					cx.notify();
				},
			)))
			.child(div().id("spin").child("Spin").on_click(cx.listener(
				|this: &mut Self, _, _, cx| {
					this.spinning = true;
					cx.notify();
				},
			)))
			.child(format!(
				"Duration scale: {}",
				window.animator_duration_scale()
			))
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Animations>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Animations {
			renders: 0,
			fades: 0,
			spinning: true,
		})
	})
}
