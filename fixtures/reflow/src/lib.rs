//! Exercises host-driven layout transitions (width/height, margin, padding including `:active`
//! pressed padding, and flex gap) across rows, `uniform_list` items, collapsible auto-height
//! containers, overlays, and bulk reflow with 300 elements.

use std::ops::Range;
use std::time::Duration;

use gpui::android::{
	Animated, CubicBezier, MeasuredElement, SafeAreaElement, Timing, TransitionElement, overlay,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, Div, Pixels, Result, Window, WindowHandle, WindowOptions, div, px,
	relative, rgb, transparent_black, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;
const GREEN: u32 = 0x30_a050;
const ORANGE: u32 = 0xe0_8020;
const PURPLE: u32 = 0x80_40c0;

const SIZE: f32 = 40.;
const GROWN: f32 = 200.;
const MARGIN: f32 = 40.;
const PADDING: f32 = 0.1;
const PRESSED_PADDING: f32 = 0.05;
const PRESSED_TOP: f32 = 12.;
const TWEEN: Duration = Duration::from_secs(3);
const MANY: usize = 300;
const FOLDED_ROWS: usize = 3;

#[derive(Debug, Default, Clone, Copy)]
enum Width {
	#[default]
	Narrow,
	Wide,
	Half,
	Auto,
}

/// The app's one screen.
#[derive(Debug, Default)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is what one button toggles, apart from the others"
)]
pub struct Reflow {
	width: Width,
	shifted: bool,
	padded: bool,
	grown: bool,
	folded: bool,
	more: bool,
	many: bool,
	laid_out: f32,
}

impl Reflow {
	fn render_rows(&self, rows: Range<usize>) -> Vec<Div> {
		let height = if self.grown { GROWN } else { SIZE };
		rows.map(|_| {
			labelled("Row box", ORANGE)
				.w(px(SIZE))
				.h(px(height))
				.transition(Animated::Size, tween())
		})
		.collect()
	}
}

impl Render for Reflow {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let measured = cx.listener(|reflow: &mut Self, frame: &Bounds<Pixels>, _, cx| {
			reflow.laid_out = f32::from(frame.size.width);
			cx.notify();
		});
		let width = self.width;
		let widened = labelled("Widened", RED)
			.id("widened")
			.h(px(SIZE))
			.map(|widened| match width {
				Width::Narrow => widened.w(px(SIZE)),
				Width::Wide => widened.w(px(GROWN)),
				Width::Half => widened.w(relative(0.5)),
				Width::Auto => widened,
			})
			.transition(Animated::Size, tween())
			.on_layout(measured);
		let shifted = px(if self.shifted { 0. } else { MARGIN });
		let after = labelled("After", BLUE)
			.size(px(SIZE))
			.ml(shifted)
			.transition(Animated::Margin, spring());
		let padded = labelled("Padded", GREEN)
			.id("padded")
			.map(|padded| {
				if self.padded {
					padded.pl(relative(PADDING))
				} else {
					padded.active(|style| style.pl(relative(PRESSED_PADDING)).pt(px(PRESSED_TOP)))
				}
			})
			.transition(Animated::Padding, tween());
		let gap_end = labelled("Gap end", ORANGE).size(px(SIZE));
		let grown = if self.grown { GROWN } else { SIZE };
		let rows = cx.processor(|reflow: &mut Self, rows, _, _| reflow.render_rows(rows));
		let folded = div()
			.flex()
			.flex_col()
			.flex_none()
			.w(px(GROWN))
			.overflow_hidden()
			.bg(rgb(GRAY))
			.when(self.folded, |folded| folded.h(px(0.)))
			.children((0..FOLDED_ROWS + usize::from(self.more)).map(|_| {
				labelled("Fold row", PURPLE)
					.flex_none()
					.w_full()
					.h(px(SIZE))
			}))
			.transition(Animated::Size, tween());
		div()
			.flex()
			.flex_col()
			.gap(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_xs()
			.child(stage().child(widened).child(after))
			.child(
				stage()
					.gap_x(shifted)
					.transition(Animated::Gap, spring())
					.child(padded)
					.child(gap_end),
			)
			.child(uniform_list("rows", 1, rows).h(px(GROWN)))
			.child(folded)
			.child(format!("Width: {:.1}", self.laid_out))
			.child(button("Narrow", cx, |reflow| reflow.width = Width::Narrow))
			.child(button("Wide", cx, |reflow| reflow.width = Width::Wide))
			.child(button("Half", cx, |reflow| reflow.width = Width::Half))
			.child(button("Auto", cx, |reflow| reflow.width = Width::Auto))
			.child(button("Shift", cx, |reflow| {
				reflow.shifted = !reflow.shifted;
			}))
			.child(button("Pad", cx, |reflow| reflow.padded = !reflow.padded))
			.child(button("Grow", cx, |reflow| reflow.grown = !reflow.grown))
			.child(button("Fold", cx, |reflow| reflow.folded = !reflow.folded))
			.child(button("More", cx, |reflow| reflow.more = !reflow.more))
			.child(button("Many", cx, |reflow| reflow.many = !reflow.many))
			.when(self.many, |root| {
				root.child(
					div()
						.flex()
						.flex_wrap()
						.children((0..MANY).map(|_| div().size(px(4.)).m(px(1.)).bg(rgb(GRAY)))),
				)
			})
			.child(
				overlay().flex().justify_end().items_end().p(px(16.)).child(
					labelled("Overlay box", PURPLE)
						.w(px(grown))
						.h(px(SIZE))
						.transition(Animated::Size, tween()),
				),
			)
	}
}

fn tween() -> Timing {
	Timing::tween(TWEEN, CubicBezier::LINEAR)
}

fn spring() -> Timing {
	Timing::spring(16., 0.4)
}

fn stage() -> Div {
	div().flex().w(px(300.)).bg(rgb(GRAY))
}

fn labelled(label: &'static str, color: u32) -> Div {
	div()
		.bg(rgb(color))
		.text_color(transparent_black())
		.child(label)
}

fn button(
	label: &'static str, cx: &mut Context<Reflow>, change: fn(&mut Reflow),
) -> impl IntoElement {
	div()
		.id(label)
		.child(label)
		.on_click(cx.listener(move |reflow: &mut Reflow, _, _, cx| {
			change(reflow);
			cx.notify();
		}))
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Reflow>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Reflow::default())
	})
}
