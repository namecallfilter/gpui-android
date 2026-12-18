//! Exercises host-driven canvases backed by `DrivenValue`: a stroke-trimmed ring with an embedded
//! image, shape morphing across matched and mismatched paths (circle, square, triangle, star), a
//! two-axis `driven_canvas2`, and blocking the app thread while host animations keep running.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gpui::android::{
	CubicBezier, DrawingStops, DrivenValue, ImageDrawing, Repeat, StrokeTrim, Timing,
	driven_canvas, driven_canvas2,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, Corners, Div, Entity, ObjectFit, PathBuilder, Pixels, Point,
	RenderImage, Result, Stateful, Window, WindowHandle, WindowOptions, div, point, px, rgb, size,
	white,
};
use image::{Frame, RgbaImage};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const RED: u32 = 0xff_0000;
const GREEN: u32 = 0x00_aa00;
const BLUE: u32 = 0x00_00ff;
const GOLD: u32 = 0xff_cc00;

const SIDE: f32 = 100.;
const SHADING: Duration = Duration::from_millis(1500);
const BLOCKED: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
	Circle,
	Square,
	Triangle,
	Star,
}

impl Shape {
	fn paint(self, neighbor: Self, bounds: Bounds<Pixels>, window: &mut Window) {
		let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
		let mut builder = PathBuilder::fill();
		let color = match (self, neighbor) {
			(Self::Circle, _) => {
				// A quarter of a circle is close to a cubic curve whose control points are this
				// far along its tangents, as fractions of its radius.
				let reach = 4. / 3. * (PI / 8.).tan();
				let around = |quarter: f32| {
					let (sin, cos) = (quarter * FRAC_PI_2 - 3. * PI / 4.).sin_cos();
					(cos, sin)
				};
				curves(&mut builder, |quarter| {
					let (cos, sin) = around(f32::from(quarter));
					let (to_cos, to_sin) = around(f32::from(quarter) + 1.);
					[
						at(
							50. + 45. * (cos - reach * sin),
							50. + 45. * (sin + reach * cos),
						),
						at(
							50. + 45. * (to_cos + reach * to_sin),
							50. + 45. * (to_sin - reach * to_cos),
						),
						at(50. + 45. * to_cos, 50. + 45. * to_sin),
					]
				});
				RED
			}
			(Self::Square, Self::Circle) => {
				// Four cubic segments match the circle's path verbs so the host morphs smoothly.
				let corners = [(5., 5.), (95., 5.), (95., 95.), (5., 95.)];
				curves(&mut builder, |side| {
					let (x, y) = corners[usize::from(side)];
					let (to_x, to_y) = corners[usize::from((side + 1) % 4)];
					let along = |part: f32| at(x + (to_x - x) * part, y + (to_y - y) * part);
					[along(1. / 3.), along(2. / 3.), along(1.)]
				});
				GREEN
			}
			(Self::Square, _) => {
				builder.add_polygon(&[at(5., 5.), at(95., 5.), at(95., 95.), at(5., 95.)], true);
				GREEN
			}
			(Self::Triangle, _) => {
				builder.add_polygon(&[at(50., 5.), at(50., 5.), at(95., 95.), at(5., 95.)], true);
				BLUE
			}
			(Self::Star, _) => {
				let corners: Vec<_> = (0_u8..10)
					.map(|corner| {
						let radius = if corner % 2 == 0 { 45. } else { 20. };
						let (sin, cos) = (f32::from(corner) * 36. - 90.).to_radians().sin_cos();
						at(50. + radius * cos, 50. + radius * sin)
					})
					.collect();
				builder.add_polygon(&corners, true);
				GOLD
			}
		};
		let path = builder
			.build()
			.expect("the app's shapes have finite points");
		window.paint_path(path, rgb(color));
	}
}

fn curves(builder: &mut PathBuilder, curve: impl Fn(u8) -> [Point<Pixels>; 3]) {
	let [.., start] = curve(3);
	builder.move_to(start);
	for index in 0..4 {
		let [control_a, control_b, to] = curve(index);
		builder.cubic_bezier_to(to, control_a, control_b);
	}
	builder.close();
}

fn ring(bounds: Bounds<Pixels>, swept: f32, dot: &Arc<RenderImage>, window: &mut Window) {
	let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
	let mut builder = PathBuilder::stroke(px(10.)).trim(0., swept);
	builder.move_to(at(50., 10.));
	for to in [at(90., 50.), at(50., 90.), at(10., 50.), at(50., 10.)] {
		builder.arc_to(point(px(40.), px(40.)), px(0.), false, true, to);
	}
	let path = builder.build().expect("the ring has finite points");
	window.paint_path(path, rgb(RED));
	let middle = Bounds::new(at(40., 40.), size(px(20.), px(20.)));
	let (corners, fit, grayscale) = (Corners::default(), ObjectFit::Fill, false);
	window.paint_image_source(middle, corners, Arc::clone(dot), fit, grayscale);
}

fn mix(bounds: Bounds<Pixels>, red: u8, blue: u8, window: &mut Window) {
	let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
	let mut square = PathBuilder::fill();
	square.add_polygon(
		&[at(0., 0.), at(SIDE, 0.), at(SIDE, SIDE), at(0., SIDE)],
		true,
	);
	let square = square.build().expect("the square has finite points");
	window.paint_path(square, rgb(u32::from_be_bytes([0, red, 0, blue])));
	let (x, y) = (
		5. + 80. * f32::from(red) / 255.,
		5. + 80. * f32::from(blue) / 255.,
	);
	let mut dot = PathBuilder::fill();
	dot.add_polygon(
		&[
			at(x, y),
			at(x + 10., y),
			at(x + 10., y + 10.),
			at(x, y + 10.),
		],
		true,
	);
	let dot = dot.build().expect("the dot has finite points");
	window.paint_path(dot, white());
}

/// The app's one screen.
#[derive(Debug)]
pub struct Morph {
	ring: Entity<DrivenValue>,
	morphed: Entity<DrivenValue>,
	shade: Entity<DrivenValue>,
	shaded: bool,
	starred: bool,
	woken: u32,
	dot: Arc<RenderImage>,
}

impl Render for Morph {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let last = if self.starred {
			Shape::Star
		} else {
			Shape::Triangle
		};
		let shapes = DrawingStops::new(
			(0., Shape::Circle),
			(0.5, Shape::Square),
			CubicBezier::LINEAR,
		)
		.then((1., last), CubicBezier::EASE_IN);
		let sweeps = DrawingStops::new((0.25, 0.), (0.5, 0.5), CubicBezier::LINEAR)
			.then((0.75, 1.), CubicBezier::LINEAR);
		let dot = Arc::clone(&self.dot);
		let star = cx.listener(|morph: &mut Self, _, _, cx| {
			morph.starred = !morph.starred;
			cx.notify();
		});
		let shade = cx.listener(|morph: &mut Self, _, _, cx| {
			morph.shaded = !morph.shaded;
			let target = if morph.shaded { 1. } else { 0. };
			let timing = Timing::tween(SHADING, CubicBezier::LINEAR);
			morph.shade.update(cx, |shade, cx| {
				shade.animate_to(target, timing, cx).detach();
			});
		});
		let block = cx.listener(|_: &mut Self, _, _, cx| {
			let timers = cx.background_executor().clone();
			cx.spawn(async move |morph, cx| {
				// Let a render requested by a preceding click reach the host first.
				timers.timer(Duration::from_millis(50)).await;
				thread::sleep(BLOCKED);
				morph
					.update(cx, |morph, cx| {
						morph.woken += 1;
						cx.notify();
					})
					.ok();
			})
			.detach();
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
				driven_canvas(
					&self.ring,
					|_| sweeps,
					|_, end, _, _| *end.stop,
					move |bounds, swept, window, _| ring(bounds, swept, &dot, window),
				)
				.size(px(SIDE)),
			)
			.child(
				driven_canvas(
					&self.morphed,
					|_| shapes,
					|_, end, _, _| (*end.stop, *end.neighbor),
					|bounds, (shape, neighbor), window, _| shape.paint(neighbor, bounds, window),
				)
				.size(px(SIDE)),
			)
			.child(
				driven_canvas2(
					&self.shade,
					&self.morphed,
					|_| {
						let part =
							|| DrawingStops::new((0., 0), (1., u8::MAX), CubicBezier::LINEAR);
						(part(), part())
					},
					|_, red, blue, _, _| (*red.stop, *blue.stop),
					|bounds, (red, blue), window, _| mix(bounds, red, blue, window),
				)
				.size(px(SIDE)),
			)
			.child(format!("Woken: {}", self.woken))
			.child(button("star", if self.starred { "Triangle" } else { "Star" }).on_click(star))
			.child(button("shade", "Shade").on_click(shade))
			.child(button("block", "Block").on_click(block))
	}
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
}

fn dot() -> RenderImage {
	// The bytes are blue, green, red and alpha, whatever their type calls them.
	let [blue, green, red, _] = GOLD.to_le_bytes();
	let pixel =
		RgbaImage::from_raw(1, 1, vec![blue, green, red, 0xff]).expect("a pixel is 4 bytes");
	RenderImage::new(vec![Frame::new(pixel)])
}

/// Opens the app's window, with the triangle last of the shapes.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Morph>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Morph {
			ring: cx
				.new(|cx| DrivenValue::looping(Duration::from_millis(1500), Repeat::Restart, cx)),
			morphed: cx.new(|cx| DrivenValue::looping(Duration::from_secs(1), Repeat::Reverse, cx)),
			shade: cx.new(|cx| DrivenValue::free(0., cx)),
			shaded: false,
			starred: false,
			woken: 0,
			dot: Arc::new(dot()),
		})
	})
}
