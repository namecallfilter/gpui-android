//! Exercises `touch_target` hit-area expansion on 24 dp boxes to 48 dp targets: centered with an
//! inner `stop_propagation` child, overlapping adjacent targets, non-occluding and occluding
//! sibling overlays, bounds cut by a parent that clips, targets reaching past a tight header row,
//! dynamically enabling `touch_target`, and a `hit_slop` that reaches past one side alone.

use gpui::android::{AccessibleElement, RippleElement, TouchTargetElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Edges, MouseButton, Result, SharedString, Stateful, Window,
	WindowHandle, WindowOptions, div, px, rgb, rgba, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const SIDE: f32 = 24.;
const TARGET: f32 = 48.;
const SLOP: f32 = 32.;
const BOXES: [&str; 10] = [
	"Small", "Left", "Right", "Covered", "Under", "Cut", "Late", "Back", "Menu", "Slop",
];

/// The app's one screen.
#[derive(Debug, Default)]
pub struct Targets {
	clicks: [u32; 10],
	pressed: Option<&'static str>,
	downs_around: u32,
	late_box: bool,
}

impl Targets {
	fn target(index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
		Self::plain(index, cx).touch_target(px(TARGET))
	}

	fn late(&self, cx: &mut Context<Self>) -> Div {
		div()
			.flex()
			.items_center()
			.gap_x(px(48.))
			.h(px(TARGET))
			.child(Self::plain(6, cx).when(self.late_box, |late| late.touch_target(px(TARGET))))
			.child(
				div()
					.id("give")
					.child(if self.late_box {
						"Late has a box"
					} else {
						"Give Late a box"
					})
					.on_click(cx.listener(|targets: &mut Self, _, _, cx| {
						targets.late_box = true;
						cx.notify();
					})),
			)
	}

	fn plain(index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
		let label = BOXES[index];
		div()
			.id(label)
			.flex_none()
			.size(px(SIDE))
			.bg(rgb(0xff_0000))
			.ripple(rgba(0x0000_0080))
			.accessibility(|a| a.label(label))
			.on_mouse_down(
				MouseButton::Left,
				cx.listener(move |targets: &mut Self, _, _, cx| {
					targets.pressed = Some(label);
					cx.notify();
				}),
			)
			.on_click(cx.listener(move |targets: &mut Self, _, _, cx| {
				targets.clicks[index] += 1;
				cx.notify();
			}))
	}
}

impl Render for Targets {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let counts = BOXES
			.iter()
			.zip(self.clicks)
			.map(|(label, clicks)| SharedString::from(format!("{label}: {clicks}")));
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(div().flex().flex_wrap().gap_x(px(16.)).children(counts))
			.child(format!("Pressed: {}", self.pressed.unwrap_or("none")))
			.child(format!("Around: {}", self.downs_around))
			.child(
				div()
					.flex()
					.items_center()
					.justify_center()
					.size(px(TARGET))
					.occlude()
					.child(Self::target(0, cx).child(div().size_full().on_mouse_down(
						MouseButton::Left,
						cx.listener(|targets: &mut Self, _, _, cx| {
							targets.pressed = Some("Inside");
							cx.stop_propagation();
							cx.notify();
						}),
					))),
			)
			.child(
				div()
					.flex()
					.items_center()
					.gap_x(px(8.))
					.h(px(TARGET))
					.child(Self::target(1, cx))
					.child(Self::target(2, cx)),
			)
			.child(
				div()
					.relative()
					.size(px(TARGET))
					.child(Self::target(3, cx).absolute().top(px(12.)).left(px(12.)))
					.child(
						div()
							.absolute()
							.top_0()
							.left_0()
							.w(px(TARGET))
							.h(px(8.))
							.child(div().size(px(8.)).bg(rgb(0x80_8080))),
					),
			)
			.child(
				div()
					.relative()
					.size(px(TARGET))
					.on_mouse_down(
						MouseButton::Left,
						cx.listener(|targets: &mut Self, _, _, cx| {
							targets.downs_around += 1;
							cx.notify();
						}),
					)
					.child(Self::target(4, cx).absolute().top(px(12.)).left(px(12.)))
					.child(
						div()
							.absolute()
							.top_0()
							.left_0()
							.w(px(TARGET))
							.h(px(TARGET / 2.))
							.bg(rgb(0x40_4040))
							.occlude(),
					),
			)
			.child(
				div()
					.flex_none()
					.size(px(SIDE))
					.overflow_hidden()
					.child(Self::target(5, cx)),
			)
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.h(px(SIDE))
					.bg(rgb(0xee_eeee))
					.child(div().child(Self::target(7, cx)))
					.child(div().child(Self::target(8, cx))),
			)
			.child(self.late(cx))
			.child(Self::plain(9, cx).hit_slop(Edges {
				right: px(SLOP),
				..Edges::default()
			}))
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Targets>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Targets::default())
	})
}
