//! Exercises Android ripple feedback on rounded and single-corner boxes, combined with `:active`
//! styling, inside a scroll container, an `:active`-only box without ripple, `group_ripple`
//! triggered from an enclosing clickable item, and an unbounded ripple that replaces a bounded one.

use gpui::android::{RippleElement, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Result, Window, WindowHandle, WindowOptions, div, px, rgb, rgba, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const BLUE: u32 = 0x3b_6ea5;
const GREEN: u32 = 0x30_a050;
const GRAY: u32 = 0xdd_dddd;
const SHADE: u32 = 0x0000_0080;

/// The app's one screen.
#[derive(Debug)]
pub struct Boxes {
	item_clicks: usize,
}

impl Render for Boxes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(pressable("Round").rounded(px(40.)))
			.child(pressable("Corner").rounded_tl(px(40.)))
			.child(
				pressable("Active")
					.id("active")
					.rounded(px(40.))
					.active(|style| style.bg(rgb(GREEN))),
			)
			.child(
				div()
					.id("scroll")
					.overflow_y_scroll()
					.w(px(200.))
					.h(px(100.))
					.bg(rgb(GRAY))
					.child(pressable("Scrolled").rounded(px(40.)))
					.child(div().h(px(100.))),
			)
			.child(
				div()
					.id("pressed")
					.flex()
					.items_center()
					.justify_center()
					.size(px(80.))
					.active(|style| style.bg(rgb(GREEN)))
					.child("Pressed"),
			)
			.child(
				div()
					.id("item")
					.group("item")
					.flex()
					.flex_col()
					.items_center()
					.gap_y(px(4.))
					.w(px(160.))
					.py(px(8.))
					.bg(rgb(GRAY))
					.on_click(cx.listener(|boxes, _, _, cx| {
						boxes.item_clicks += 1;
						cx.notify();
					}))
					.child(
						div()
							.flex()
							.items_center()
							.justify_center()
							.w(px(56.))
							.h(px(32.))
							.rounded(px(16.))
							.bg(rgb(BLUE))
							.group_ripple("item", rgba(SHADE))
							.child("Pill"),
					)
					.child(format!("Clicked {}", self.item_clicks)),
			)
			.child(pressable("Unbounded").ripple_unbounded(rgba(SHADE)))
	}
}

fn pressable(label: &'static str) -> Div {
	div()
		.flex()
		.items_center()
		.justify_center()
		.w(px(160.))
		.h(px(80.))
		.bg(rgb(BLUE))
		.ripple(rgba(SHADE))
		.child(label)
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Boxes>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Boxes { item_clicks: 0 })
	})
}
