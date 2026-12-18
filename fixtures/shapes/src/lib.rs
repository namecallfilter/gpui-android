//! Exercises host-driven `Animated::Drawing` transitions on canvases: path/color/stroke-trim
//! morphing, mismatched shape replacement, toggling transitions, resize replacement,
//! clip/transform/gradient/dash/quad interpolation, underdamped spring overshoot clamped at zero,
//! and adding empty nodes without interrupting active transitions.

use std::ops::Range;
use std::thread;
use std::time::Duration;

use gpui::android::{
	Animated, CubicBezier, StrokeTrim, Timing, Transform, TransformedDrawing, TransitionElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, BorderStyle, Bounds, ClickEvent, ContentMask, Corners, Div, Edges,
	PathBuilder, Pixels, Point, Result, Size, Stateful, Window, WindowHandle, WindowOptions,
	canvas, div, linear_color_stop, linear_gradient, outline, point, px, rgb, size, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const RED: u32 = 0xff_0000;
const BLUE: u32 = 0x00_00ff;
const GOLD: u32 = 0xff_cc00;
const GREEN: u32 = 0x00_aa00;
const BLACK: u32 = 0x00_0000;

const SIDE: f32 = 100.;
const FILLED: f32 = 40.;
const TILE: f32 = 40.;
const SPRUNG: f32 = 75.;
const MOVE: Duration = Duration::from_secs(2);
const BLOCKED: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
	Lying,
	Standing,
	Star,
}

impl Shape {
	fn turned(self) -> Self {
		if self == Self::Lying {
			Self::Standing
		} else {
			Self::Lying
		}
	}

	fn paint(self, bounds: Bounds<Pixels>, window: &mut Window) {
		let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
		match self {
			Self::Lying => bar(at(0., 50.), at(100., 50.), 0.0..0.6, RED, window),
			Self::Standing => bar(at(50., 0.), at(50., 100.), 0.1..1.0, BLUE, window),
			Self::Star => {
				let corners: Vec<_> = (0_u8..10)
					.map(|corner| {
						let radius = if corner % 2 == 0 { 50. } else { 20. };
						let (sin, cos) = (f32::from(corner) * 36. - 90.).to_radians().sin_cos();
						at(50. + radius * cos, 50. + radius * sin)
					})
					.collect();
				fill(&corners, GOLD, window);
			}
		}
	}
}

/// The app's one screen.
#[derive(Debug)]
pub struct Shapes {
	shape: Shape,
	snaps: bool,
	doubled: Size<bool>,
	shifted: bool,
	shrunk: bool,
	spaces: usize,
	woken: u32,
}

impl Render for Shapes {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let shape = self.shape;
		let moved = Timing::tween(MOVE, CubicBezier::LINEAR);
		let turn = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.shape = shapes.shape.turned();
			cx.notify();
		});
		let snap = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.snaps = !shapes.snaps;
			shapes.shape = shapes.shape.turned();
			cx.notify();
		});
		let star = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.shape = if shapes.shape == Shape::Star {
				Shape::Lying
			} else {
				Shape::Star
			};
			cx.notify();
		});
		let stretch = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.doubled.width = !shapes.doubled.width;
			cx.notify();
		});
		let grow = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.doubled.height = !shapes.doubled.height;
			cx.notify();
		});
		let shifted = self.shifted;
		let shift = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.shifted = !shapes.shifted;
			cx.notify();
		});
		let spring = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.shrunk = !shapes.shrunk;
			cx.notify();
		});
		let space = cx.listener(|shapes: &mut Self, _, _, cx| {
			shapes.spaces += 1;
			cx.notify();
		});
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
					.child(
						canvas(
							|_, _, _| (),
							move |bounds, (), window, _| shape.paint(bounds, window),
						)
						.size(px(SIDE))
						.when(!self.snaps, |canvas| {
							canvas.transition(Animated::Drawing, moved)
						}),
					)
					.child(spring_canvas(self.shrunk)),
			)
			.child(
				div()
					.w(px(SIDE * if self.doubled.width { 2. } else { 1. }))
					.h(px(FILLED * if self.doubled.height { 2. } else { 1. }))
					.child(
						canvas(|_, _, _| (), half)
							.size_full()
							.transition(Animated::Drawing, moved),
					),
			)
			.child(
				canvas(
					|_, _, _| (),
					move |bounds, (), window, _| tile(shifted, bounds, window),
				)
				.w(px(SIDE))
				.h(px(TILE))
				.transition(Animated::Drawing, moved),
			)
			.child(format!("Woken: {}", self.woken))
			.child(button("turn", "Turn").on_click(turn))
			.child(button("block", "Block").on_click(cx.listener(block)))
			.child(button("star", "Star").on_click(star))
			.child(button("stretch", "Stretch").on_click(stretch))
			.child(button("grow", "Grow").on_click(grow))
			.child(button("shift", "Shift").on_click(shift))
			.child(button("snap", if self.snaps { "Glide" } else { "Snap" }).on_click(snap))
			.child(button("shrink", if self.shrunk { "Swell" } else { "Shrink" }).on_click(spring))
			.child(button("space", "Space").on_click(space))
			.children((0..self.spaces).map(|_| div()))
	}
}

fn half(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let half = Bounds::new(bounds.origin, size(bounds.size.width / 2., px(FILLED)));
	let corners = [
		half.origin,
		half.top_right(),
		half.bottom_right(),
		half.bottom_left(),
	];
	fill(&corners, GREEN, window);
}

fn tile(shifted: bool, bounds: Bounds<Pixels>, window: &mut Window) {
	let shift = |from: f32, to: f32| if shifted { to } else { from };
	let color = rgb(if shifted { BLUE } else { RED });
	let at = |x: f32, y: f32| point(px(x), px(y));
	let clip = Bounds::new(bounds.origin, size(px(shift(80., 100.)), px(TILE)));
	window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
		let moved = Transform {
			translation: bounds.origin + at(shift(5., 15.), 0.),
			..Transform::default()
		};
		window.with_transform(moved, |window| {
			let mut stripe = PathBuilder::fill();
			stripe.add_polygon(&[at(0., 0.), at(40., 0.), at(40., 10.), at(0., 10.)], true);
			let stripe = stripe.build().expect("the stripe has finite corners");
			let gradient = linear_gradient(
				shift(90., 180.),
				linear_color_stop(color, 0.),
				linear_color_stop(rgb(GOLD), 1.),
			);
			window.paint_path(stripe, gradient);

			let mut line =
				PathBuilder::stroke(px(2.)).dash_array(&[px(shift(6., 3.)), px(shift(4., 2.))]);
			line.move_to(at(0., 35.));
			line.line_to(at(80., 35.));
			let line = line.build().expect("the line has finite ends");
			window.paint_path(line, rgb(GREEN));

			let quad = Bounds::new(at(50., 5.), size(px(shift(30., 35.)), px(25.)));
			let quad = gpui::fill(quad, color)
				.corner_radii(Corners::all(px(shift(2., 6.))))
				.border_widths(Edges::all(px(2.)))
				.border_color(rgb(GOLD));
			window.paint_quad(quad);
		});
	});
}

fn block(_: &mut Shapes, _: &ClickEvent, _: &mut Window, cx: &mut Context<Shapes>) {
	let timers = cx.background_executor().clone();
	cx.spawn(async move |shapes, cx| {
		// Let a render requested by a preceding click reach the host first.
		timers.timer(Duration::from_millis(50)).await;
		thread::sleep(BLOCKED);
		shapes
			.update(cx, |shapes, cx| {
				shapes.woken += 1;
				cx.notify();
			})
			.ok();
	})
	.detach();
}

fn spring_canvas(shrunk: bool) -> impl IntoElement {
	canvas(
		|_, _, _| (),
		move |bounds, (), window, _| springs(shrunk, bounds, window),
	)
	.w(px(SIDE))
	.h(px(SPRUNG))
	.transition(Animated::Drawing, Timing::spring(200., 0.2))
}

fn springs(shrunk: bool, bounds: Bounds<Pixels>, window: &mut Window) {
	let unless_shrunk = |from: f32| px(if shrunk { 0. } else { from });
	let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
	let line = |width: Pixels, dashes: &[Pixels], y: f32, color: u32, window: &mut Window| {
		let mut line = PathBuilder::stroke(width).dash_array(dashes);
		line.move_to(at(10., y));
		line.line_to(at(90., y));
		let line = line.build().expect("the lines have finite ends");
		window.paint_path(line, rgb(color));
	};
	line(px(if shrunk { 1. } else { 10. }), &[], 5.5, BLUE, window);
	line(px(4.), &[unless_shrunk(40.), px(100.)], 17.5, RED, window);
	let apart = px(if shrunk { 1. } else { 100. });
	line(px(4.), &[unless_shrunk(1.), apart], 27.5, RED, window);

	let quad = Bounds::new(at(25., 43.), size(unless_shrunk(40.), unless_shrunk(15.)));
	window.paint_quad(gpui::fill(quad, rgb(GREEN)).corner_radii(Corners::all(unless_shrunk(7.))));

	let boxed = Bounds::new(at(75., 40.), size(px(20.), px(20.)));
	let boxed = outline(boxed, rgb(BLACK), BorderStyle::default());
	window.paint_quad(boxed.border_widths(Edges::all(unless_shrunk(10.))));

	let clip = Bounds::new(at(50., 62.), size(unless_shrunk(40.), px(10.)));
	window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
		let strip = Bounds::new(at(10., 62.), size(px(80.), px(10.)));
		window.paint_quad(gpui::fill(strip, rgb(GOLD)));
	});
}

fn bar(from: Point<Pixels>, to: Point<Pixels>, trim: Range<f32>, color: u32, window: &mut Window) {
	let mut builder = PathBuilder::stroke(px(10.)).trim(trim.start, trim.end);
	builder.move_to(from);
	builder.line_to(to);
	let path = builder.build().expect("the app's bars have finite ends");
	window.paint_path(path, rgb(color));
}

fn fill(corners: &[Point<Pixels>], color: u32, window: &mut Window) {
	let mut builder = PathBuilder::fill();
	builder.add_polygon(corners, true);
	let path = builder
		.build()
		.expect("the app's shapes have finite corners");
	window.paint_path(path, rgb(color));
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
}

/// Opens the app's window, with the bar lying in the shape's canvas, the box narrow and short,
/// and the tile not shifted.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Shapes>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Shapes {
			shape: Shape::Lying,
			snaps: false,
			doubled: size(false, false),
			shifted: false,
			shrunk: false,
			spaces: 0,
			woken: 0,
		})
	})
}
