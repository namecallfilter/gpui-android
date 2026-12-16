//! Exercises visual transforms—relative and pixel translation, rotation, scale, and translated
//! box shadows—along with hit testing on a translated box and dynamic width/offset changes.

use gpui::native::{SafeAreaElement, StyledExt};
use gpui::prelude::*;
use gpui::{
	App, Application, BoxShadow, Div, MouseButton, Result, Window, WindowHandle, WindowOptions,
	black, div, point, px, relative, rgb, transparent_black, white,
};

#[gpui::native::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const BLUE: u32 = 0x3b_6ea5;
const RED: u32 = 0xc0_3030;
const GREEN: u32 = 0x30_a050;

/// The app's one screen.
#[derive(Debug, Default)]
pub struct Transforms {
	wide: bool,
	lowered: bool,
	box_presses: u32,
	stage_presses: u32,
	clicks: u32,
}

impl Render for Transforms {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let moved = labelled("Moved", BLUE)
			.id("moved")
			.w(px(if self.wide { 60. } else { 40. }))
			.h(px(40.))
			.translate_x(relative(1.))
			.on_mouse_down(
				MouseButton::Left,
				cx.listener(|transforms: &mut Self, _, _, cx| {
					transforms.box_presses += 1;
					cx.notify();
				}),
			)
			.on_click(cx.listener(|transforms: &mut Self, _, _, cx| {
				transforms.clicks += 1;
				cx.notify();
			}));
		let widen = cx.listener(|transforms: &mut Self, _, _, cx| {
			transforms.wide = !transforms.wide;
			cx.notify();
		});
		let lower = cx.listener(|transforms: &mut Self, _, _, cx| {
			transforms.lowered = !transforms.lowered;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(
				stage()
					.h(px(40.))
					.on_mouse_down(
						MouseButton::Left,
						cx.listener(|transforms: &mut Self, _, _, cx| {
							transforms.stage_presses += 1;
							cx.notify();
						}),
					)
					.child(moved),
			)
			.child(format!(
				"Pressed: box {}, stage {}",
				self.box_presses, self.stage_presses
			))
			.child(format!("Clicked: {}", self.clicks))
			.child(
				div()
					.id("widen")
					.child(if self.wide { "Narrow" } else { "Widen" })
					.on_click(widen),
			)
			.child(
				stage()
					.p(px(20.))
					.child(labelled("Turned", RED).size(px(40.)).rotate(45.)),
			)
			.child(
				stage()
					.p(px(20.))
					.child(labelled("Grown", GREEN).size(px(40.)).scale(1.5)),
			)
			.child(
				stage().h(px(100.)).child(
					labelled("Shadowed", BLUE)
						.size(px(40.))
						.translate_y(px(if self.lowered { 30. } else { 20. }))
						.shadow(vec![BoxShadow {
							color: black(),
							offset: point(px(0.), px(10.)),
							blur_radius: px(0.),
							spread_radius: px(0.),
						}]),
				),
			)
			.child(
				div()
					.id("lower")
					.child(if self.lowered { "Raise" } else { "Lower" })
					.on_click(lower),
			)
	}
}

fn stage() -> Div {
	div().flex().w(px(200.)).bg(rgb(GRAY))
}

fn labelled(label: &'static str, color: u32) -> Div {
	div()
		.bg(rgb(color))
		.text_color(transparent_black())
		.child(label)
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Transforms>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Transforms::default())
	})
}
