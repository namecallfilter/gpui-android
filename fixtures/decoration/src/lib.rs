//! Exercises borders (rounded, gapped, dashed, overlapping children), corner clipping, box shadows
//! (offset, spread, blur, overflow, opacity, dynamic toggle, inside scroll containers and
//! `uniform_list`), patterns, and `group_focus` styling.

use std::ops::Range;

use gpui::android::{Edge, GroupFocusElement, SafeAreaElement, StyledExt};
use gpui::prelude::*;
use gpui::{
	App, Application, BoxShadow, ClickEvent, Div, Result, Window, WindowHandle, WindowOptions,
	black, checkerboard, div, pattern_slash, px, rgb, transparent_black, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const BLUE: u32 = 0x3b_6ea5;
const RED: u32 = 0xc0_3030;
const GREEN: u32 = 0x30_a050;
const ROWS: [&str; 2] = ["Top row", "Next row"];

/// The app's one screen.
#[derive(Debug)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is what one box toggles, apart from the others"
)]
pub struct Boxes {
	faded: bool,
	outlined: bool,
	raised: bool,
	slid: bool,
}

impl Render for Boxes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let raise = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.raised = !boxes.raised;
			cx.notify();
		});
		let slide = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.slid = !boxes.slid;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.m(px(12.))
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.shadow(vec![BoxShadow {
				color: rgb(BLUE).into(),
				..shadow(0., 0., 0., 6.)
			}])
			.text_xs()
			.child(
				labelled("Border")
					.w(px(100.))
					.h(px(60.))
					.border(px(8.))
					.border_color(rgb(BLUE))
					.rounded(px(16.))
					.bg(rgb(GRAY)),
			)
			.child(over_and_gapped(self.slid, slide).child(self.outline(cx)))
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.child(filled("Round").rounded_full())
					.child(filled("Corner").w(px(120.)).rounded_tl(px(60.)))
					.child(
						labelled(if self.raised { "Lower" } else { "Raise" })
							.id("raise")
							.size(px(80.))
							.bg(rgb(GRAY))
							.on_click(raise),
					),
			)
			.child(self.shadows(cx))
			.child(
				div()
					.id("scroll")
					.overflow_y_scroll()
					.w(px(300.))
					.h(px(60.))
					.bg(rgb(GRAY))
					.child(
						labelled("Scrolled")
							.size(px(40.))
							.bg(white())
							.shadow(vec![shadow(0., 8., 0., 0.)]),
					),
			)
			.child(
				div()
					.id("bordered")
					.overflow_y_scroll()
					.w(px(300.))
					.h(px(60.))
					.border(px(4.))
					.border_color(rgb(BLUE))
					.bg(rgb(GRAY))
					.child(div().h(px(20.)).bg(rgb(GREEN)))
					.child(labelled("Bordered").h(px(100.))),
			)
			.child(
				uniform_list("rows", ROWS.len(), |rows: Range<usize>, _, _| {
					rows.map(|row| {
						labelled(ROWS[row])
							.h(px(40.))
							.mb(px(12.))
							.bg(white())
							.shadow(vec![shadow(0., 8., 0., 0.)])
							.group_focus("rows", |style| style.bg(rgb(BLUE)))
					})
					.collect::<Vec<_>>()
				})
				.group("rows")
				.w(px(300.))
				.h(px(104.))
				.bg(rgb(GRAY)),
			)
			.child(patterned())
	}
}

impl Boxes {
	// A border around an element that Android has a view for. No label changes with it, as that would lay the box out.
	fn outline(&self, cx: &mut Context<Self>) -> Div {
		let outline = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.outlined = !boxes.outlined;
			cx.notify();
		});
		div()
			.border(px(4.))
			.when(self.outlined, |outlined| outlined.border_color(rgb(BLUE)))
			.child(
				labelled("Outline")
					.id("outline")
					.size(px(32.))
					.text_color(transparent_black())
					.on_click(outline),
			)
	}

	fn shadows(&self, cx: &mut Context<Self>) -> Div {
		let fade = cx.listener(|boxes: &mut Self, _: &ClickEvent, _, cx| {
			boxes.faded = !boxes.faded;
			cx.notify();
		});
		let (label, opacity) = if self.faded {
			("Faded", 0.5)
		} else {
			("Solid", 1.)
		};
		div()
			.relative()
			.w(px(350.))
			.h(px(100.))
			.bg(rgb(GRAY))
			.child(shadowed("Sharp", 10., 10., shadow(0., 8., 0., 0.)))
			.child(shadowed("Spread", 70., 10., shadow(0., 0., 0., 4.)))
			.child(shadowed("Blurred", 130., 10., shadow(0., 0., 4., 0.)))
			.child(shadowed("Past", 190., 60., shadow(0., 20., 0., 0.)).h(px(30.)))
			.child(
				labelled("Bare")
					.absolute()
					.left(px(190.))
					.top(px(10.))
					.size(px(40.))
					.shadow(vec![shadow(0., 8., 0., 0.)]),
			)
			.child(
				shadowed(label, 240., 10., shadow(0., 44., 0., 0.))
					.id("fade")
					.bg(black())
					.opacity(opacity)
					.on_click(fade),
			)
			.child(
				labelled("Raised")
					.absolute()
					.left(px(300.))
					.top(px(10.))
					.size(px(40.))
					.bg(white())
					.when(self.raised, |raised| {
						raised.shadow(vec![shadow(0., 8., 0., 0.)])
					}),
			)
	}
}

fn labelled(label: &'static str) -> Div {
	div().child(label)
}

fn over_and_gapped(
	slid: bool, slide: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
	div()
		.flex()
		.gap_x(px(16.))
		.child(
			labelled("Over")
				.w(px(100.))
				.h(px(40.))
				.border(px(6.))
				.border_color(rgb(RED))
				.child(
					div()
						.absolute()
						.top(px(-10.))
						.right(px(-10.))
						.bottom(px(-10.))
						.left(px(-10.))
						.bg(rgb(GREEN)),
				),
		)
		.child(
			gapped("Right gap", Edge::Right, if slid { 16. } else { 8. }, 16.)
				.id("right gap")
				.on_click(slide),
		)
		.child(gapped("Bottom gap", Edge::Bottom, 24., 40.).h(px(48.)))
		.child(gapped("Left gap", Edge::Left, 0., 20.))
}

#[expect(deprecated, reason = "a gap is drawn until it is removed")]
fn gapped(label: &'static str, edge: Edge, start: f32, length: f32) -> Div {
	labelled(label)
		.size(px(40.))
		.border(px(4.))
		.border_color(rgb(BLUE))
		.rounded(px(8.))
		.border_gap(edge, px(start), px(length))
		// Transparent label lets UI tests locate the box without overlapping its border.
		.text_color(transparent_black())
}

/// Boxes 40 px wide: of blue stripes, of red squares, and with dashed borders around square corners
/// and around a circle. The last three have shadows inside them: from the top, around round corners,
/// and blurred.
fn patterned() -> Div {
	let slash = labelled("Slash").bg(pattern_slash(rgb(BLUE), 8., 8.));
	let checker = labelled("Checker")
		.rounded(px(8.))
		.bg(checkerboard(rgb(RED), 10.));
	let dashed = |label| {
		labelled(label)
			.border_4()
			.border_color(rgb(BLUE))
			.border_dashed()
	};
	let inset = |label, shadow: BoxShadow| labelled(label).bg(white()).shadow(vec![shadow.inset()]);
	let boxes = [
		slash,
		checker,
		dashed("Dashed"),
		dashed("Dashed round").rounded_full(),
		inset("Inset", shadow(0., 8., 0., 0.)),
		inset("Inset round", shadow(0., 0., 0., 4.)).rounded(px(12.)),
		inset("Inset blurred", shadow(0., 0., 4., 0.)),
	];
	div()
		.flex()
		.gap_x(px(16.))
		.children(boxes.map(|patterned| patterned.size(px(40.)).text_color(transparent_black())))
}

fn filled(label: &'static str) -> Div {
	labelled(label)
		.relative()
		.size(px(80.))
		.child(div().absolute().inset_0().bg(rgb(GREEN)))
}

fn shadowed(label: &'static str, left: f32, top: f32, shadow: BoxShadow) -> Div {
	labelled(label)
		.absolute()
		.left(px(left))
		.top(px(top))
		.size(px(40.))
		.bg(white())
		.shadow(vec![shadow])
}

fn shadow(x: f32, y: f32, blur: f32, spread: f32) -> BoxShadow {
	BoxShadow::new(px(x), px(y), black())
		.blur_radius(px(blur))
		.spread_radius(px(spread))
}

/// Opens the app's window, with the box that a click fades faded and the one that the button raises
/// raised.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Boxes>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Boxes {
			faded: true,
			outlined: false,
			raised: true,
			slid: false,
		})
	})
}
