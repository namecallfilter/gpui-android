//! Exercises `Styled::invisible` visibility toggling while preserving layout space, blocking
//! pointer/click/focus interaction when hidden, retaining visibility across display-mode changes,
//! and combining `hidden()` (`display: none`) with `invisible()`.

use gpui::android::SafeAreaElement;
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, FocusHandle, MouseButton, Result, Stateful, Window,
	WindowHandle, WindowOptions, black, div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const BLUE: u32 = 0x3b_6ea5;
const RED: u32 = 0xc0_3030;
const GREEN: u32 = 0x30_a050;

/// The app's one screen.
#[derive(Debug)]
pub struct Boxes {
	hidden: bool,
	middle: FocusHandle,
	first_clicks: u32,
	middle_clicks: u32,
	middle_downs: u32,
	focusings: u32,
}

impl Render for Boxes {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let click_first = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.first_clicks += 1;
			cx.notify();
		});
		let click_middle = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.middle_clicks += 1;
			cx.notify();
		});
		let down_middle = cx.listener(|boxes: &mut Self, _, _, cx| {
			boxes.middle_downs += 1;
			cx.notify();
		});
		let toggle = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.hidden = !boxes.hidden;
			cx.notify();
		});
		let focus = cx.listener(|boxes: &mut Self, _: &ClickEvent, window, cx| {
			boxes.focusings += 1;
			boxes.middle.focus(window, cx);
			cx.notify();
		});
		let shown = if self.hidden { "hidden" } else { "shown" };
		let focused = if self.middle.is_focused(window) {
			"yes"
		} else {
			"no"
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.child(button("first", "First", GREEN).on_click(click_first))
					.child(
						div()
							.size(px(80.))
							.bg(rgb(RED))
							.when(self.first_clicks % 2 == 1, Styled::flex)
							.when(self.hidden, Styled::invisible)
							.child(
								div()
									.id("middle")
									.size_full()
									.track_focus(&self.middle)
									.on_click(click_middle)
									.on_mouse_down(MouseButton::Left, down_middle)
									.child("Middle"),
							),
					)
					.child(button("last", "Last", BLUE)),
			)
			.child(button("toggle", "Toggle", GREEN).on_click(toggle))
			.child(button("focus", "Focus middle", GREEN).on_click(focus))
			.child(format!(
				"Middle {shown}, clicked {} times, down on {} times, First clicked {} times",
				self.middle_clicks, self.middle_downs, self.first_clicks
			))
			.child(format!(
				"Middle focused: {focused}, focused {} times",
				self.focusings
			))
			.child(
				div()
					.hidden()
					.when(self.hidden, Styled::invisible)
					.child("Gone"),
			)
	}
}

fn button(id: &'static str, label: &'static str, color: u32) -> Stateful<Div> {
	div().id(id).size(px(80.)).bg(rgb(color)).child(label)
}

/// Opens the app's window, with the box that hides shown.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Boxes>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Boxes {
			hidden: false,
			middle: cx.focus_handle(),
			first_clicks: 0,
			middle_clicks: 0,
			middle_downs: 0,
			focusings: 0,
		})
	})
}
