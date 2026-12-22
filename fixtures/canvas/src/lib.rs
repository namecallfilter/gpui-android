//! Exercises `canvas` painting: fixed and resizable path canvases, gradients, content masks,
//! transforms, dashed and trimmed strokes, even-odd and non-zero fill rules, quads with per-corner
//! radii and per-edge borders, images (`ObjectFit`, grayscale, rounded clip), aligned text, clip
//! paths, layers with a color filter, gradients of three stops out of order, a transform about an
//! origin, dashes that start part of the way into their lengths, paths filled with an image tiled
//! each way and with a gradient that spans a box of its own, sweeps and a gradient between two
//! points, blend modes, and quads filled with a gradient and with a pattern, with a dashed border, and
//! with shadows under and in them.

use std::sync::Arc;

use gpui::android::{
	BlendMode, BlendedDrawing, Brush, BrushDrawing, ClippedDrawing, ColorFilter, DashPhase,
	ImageDrawing, Layer, LayeredDrawing, SafeAreaElement, StrokeTrim, TextDrawing, TileMode,
	Transform, TransformedDrawing,
};
use gpui::prelude::*;
use gpui::{
	App, Application, BorderStyle, Bounds, BoxShadow, ContentMask, Corners, Div, Edges,
	FillOptions, FillRule, FontWeight, LineCap, ObjectFit, PaintQuad, Path, PathBuilder, PathStyle,
	Pixels, RenderImage, Result, Stateful, StrokeOptions, TextAlign, TextStyle, Window,
	WindowHandle, WindowOptions, black, canvas, checkerboard, div, fill, linear_color_stop,
	linear_gradient, pattern_slash, point, px, quad, rgb, size, white,
};
use image::{Frame, RgbaImage};

const SQUARE: f32 = 20.;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Drawing {
	wide: bool,
	swatch: Arc<RenderImage>,
}

impl Render for Drawing {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let width = if self.wide { 200. } else { 100. };
		let swatch = Arc::clone(&self.swatch);
		let tiled = Arc::clone(&self.swatch);
		let added = Arc::clone(&self.swatch);
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(8.))
			.bg(white())
			.child(canvas(|_, _, _| (), halves).w(px(120.)).h(px(80.)))
			.child(
				div()
					.w(px(width))
					.h(px(60.))
					.child(canvas(|_, _, _| (), corner).size_full()),
			)
			.child(button("narrow", "Narrow").on_click(cx.listener(
				|drawing: &mut Self, _, _, cx| {
					drawing.wide = false;
					cx.notify();
				},
			)))
			.child(
				button("wide", "Wide").on_click(cx.listener(|drawing: &mut Self, _, _, cx| {
					drawing.wide = true;
					cx.notify();
				})),
			)
			.child(canvas(|_, _, _| (), showcase).w(px(160.)).h(px(100.)))
			.child(
				canvas(|_, _, _| (), panel)
					.w(px(if self.wide { 160. } else { 140. }))
					.max_w(px(120.))
					.h(px(60.)),
			)
			.child(
				canvas(
					|_, _, _| (),
					move |bounds, (), window, _| {
						labelled(bounds, &swatch, window);
					},
				)
				.w(px(160.))
				.h(px(60.)),
			)
			.child(canvas(|_, _, _| (), effects).w(px(200.)).h(px(60.)))
			.child(
				canvas(
					|_, _, _| (),
					move |_, (), window, _| brushed(&tiled, window),
				)
				.w(px(200.))
				.h(px(80.)),
			)
			.child(canvas(|_, _, _| (), kinds).w(px(200.)).h(px(60.)))
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(
						canvas(
							|_, _, _| (),
							move |_, (), window, _| {
								window
									.with_layer(Layer::default(), |window| blends(&added, window));
							},
						)
						.w(px(160.))
						.h(px(40.)),
					)
					.child(canvas(|_, _, _| (), quads).w(px(220.)).h(px(40.))),
			)
	}
}

fn halves(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let half = size(bounds.size.width / 2., bounds.size.height);
	window.paint_path(rectangle(Bounds::new(bounds.origin, half)), rgb(0xff_0000));
	let right = point(bounds.origin.x + half.width, bounds.origin.y);
	window.paint_path(rectangle(Bounds::new(right, half)), rgb(0x00_00ff));
}

fn corner(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	window.paint_path(rectangle(bounds), rgb(0xdd_dddd));
	let square = Bounds::new(
		point(bounds.right() - px(SQUARE), bounds.top()),
		size(px(SQUARE), px(SQUARE)),
	);
	window.paint_path(rectangle(square), rgb(0xff_0000));
}

fn showcase(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let center = bounds.center();
	let band = Bounds::new(
		point(bounds.left(), center.y - px(30.)),
		size(bounds.size.width, px(60.)),
	);
	window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
		let mut disc = PathBuilder::fill();
		for radius in [px(40.), px(12.)] {
			let radii = point(radius, radius);
			disc.move_to(point(center.x - radius, center.y));
			disc.arc_to(
				radii,
				px(0.),
				false,
				true,
				point(center.x + radius, center.y),
			);
			disc.arc_to(
				radii,
				px(0.),
				false,
				true,
				point(center.x - radius, center.y),
			);
			disc.close();
		}
		let gradient = linear_gradient(
			90.,
			linear_color_stop(rgb(0xff_8800), 0.),
			linear_color_stop(rgb(0x88_00ff), 1.),
		);
		window.paint_path(built(disc), gradient);
	});

	let turned = Transform {
		translation: center,
		rotation: 30.,
		scale: size(1.25, 1.25),
		..Transform::default()
	};
	window.with_transform(turned, |window| {
		let mut square = PathBuilder::stroke(px(2.)).dash_array(&[px(6.), px(4.)]);
		let corners = [(-20., -20.), (20., -20.), (20., 20.), (-20., 20.)];
		square.add_polygon(&corners.map(|(x, y)| point(px(x), px(y))), true);
		window.paint_path(built(square), rgb(0x22_2222));
	});

	let options = StrokeOptions {
		line_width: 4.,
		line_cap: LineCap::Round,
		..StrokeOptions::default()
	};
	let mut ring = PathBuilder::fill()
		.with_style(PathStyle::Stroke(options))
		.trim(0., 0.75);
	let radius = point(px(12.), px(12.));
	let right = point(bounds.right() - px(8.), bounds.top() + px(20.));
	let left = point(right.x - px(24.), right.y);
	ring.move_to(right);
	ring.arc_to(radius, px(0.), false, true, left);
	ring.move_to(left);
	ring.arc_to(radius, px(0.), false, true, right);
	window.paint_path(built(ring), rgb(0x00_8800));

	// Step by 144° so the star self-intersects and exercises the non-zero fill rule.
	let star_center = point(bounds.right() - px(20.), bounds.bottom() - px(25.));
	let tips = [0_f32, 144., 288., 72., 216.].map(|turn| {
		let (sin, cos) = (turn - 90.).to_radians().sin_cos();
		point(star_center.x + px(18. * cos), star_center.y + px(18. * sin))
	});
	let mut star = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
		fill_rule: FillRule::NonZero,
	}));
	star.add_polygon(&tips, true);
	window.paint_path(built(star), rgb(0xff_cc00));
	let mut outline = PathBuilder::stroke(px(3.));
	outline.add_polygon(&tips, true);
	window.paint_path(built(outline), rgb(0x22_2222));
}

fn panel(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let corners = Corners {
		top_left: px(12.),
		..Corners::default()
	};
	let border = Edges {
		left: px(8.),
		..Edges::all(px(2.))
	};
	let quad = fill(bounds.inset(px(10.)), rgb(0x00_aa00))
		.corner_radii(corners)
		.border_widths(border)
		.border_color(black());
	window.paint_quad(quad);
}

fn labelled(bounds: Bounds<Pixels>, swatch: &Arc<RenderImage>, window: &mut Window) {
	let square = |left: f32| Bounds::new(point(px(left), px(0.)), size(px(40.), px(40.)));
	let round = Corners {
		top_left: px(12.),
		..Corners::default()
	};
	let image = |fit, grayscale, left, corners, window: &mut Window| {
		window.paint_image_source(square(left), corners, Arc::clone(swatch), fit, grayscale);
	};
	image(ObjectFit::Fill, false, 0., round, window);
	image(ObjectFit::Fill, true, 44., Corners::default(), window);
	image(ObjectFit::Contain, false, 88., Corners::default(), window);
	let line = Bounds::new(point(px(0.), px(40.)), size(bounds.size.width, px(20.)));
	let label = |align| TextStyle {
		color: black(),
		font_size: px(14.).into(),
		font_weight: FontWeight::BOLD,
		text_align: align,
		..TextStyle::default()
	};
	window.paint_text(line, "Label", &label(TextAlign::Center));
	window.paint_text(line, "End", &label(TextAlign::Right));
}

fn effects(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let mut disc = PathBuilder::fill();
	let radii = point(px(30.), px(30.));
	disc.move_to(point(px(0.), px(30.)));
	disc.arc_to(radii, px(0.), false, true, point(px(60.), px(30.)));
	disc.arc_to(radii, px(0.), false, true, point(px(0.), px(30.)));
	disc.close();
	window.with_clip_path(&built(disc), |window| {
		let stops = [
			linear_color_stop(rgb(0xff_0000), 0.),
			linear_color_stop(rgb(0x00_ff00), 0.6),
			linear_color_stop(rgb(0x00_00ff), 0.25),
		];
		let left = Bounds::new(bounds.origin, size(px(60.), px(60.)));
		window.paint_path_brush(rectangle(left), &Brush::linear_gradient(90., stops));
	});

	let layer = Layer {
		opacity: 0.5,
		color_filter: Some(ColorFilter::tint(rgb(0x00_00ff))),
	};
	window.with_layer(layer, |window| {
		let middle = Bounds::new(point(px(70.), px(0.)), size(px(60.), px(60.)));
		window.paint_path(rectangle(middle), rgb(0xff_0000));
	});

	let turned = Transform {
		rotation: 45.,
		origin: point(px(160.), px(30.)),
		..Transform::default()
	};
	window.with_transform(turned, |window| {
		let square = Bounds::new(point(px(150.), px(20.)), size(px(20.), px(20.)));
		window.paint_path(rectangle(square), black());
	});

	let mut dashes = PathBuilder::stroke(px(4.))
		.dash_array(&[px(10.)])
		.dash_phase(px(10.));
	dashes.move_to(point(px(140.), px(55.)));
	dashes.line_to(point(px(200.), px(55.)));
	window.paint_path(built(dashes), black());
}

/// Four strips, 60 by 20 px, of the swatch stretched over 20 px squares: repeated, mirrored, only
/// in the middle one at half opacity, and clamped from a square left of the canvas. Right of them, a strip 30 px wide of the swatch at its
/// own size, 2 by 1 px, repeated from the canvas's top left. Right of that, two bars apart with a
/// gradient from red to blue across the 50 px left of the gap between them, mirrored past it.
fn brushed(swatch: &Arc<RenderImage>, window: &mut Window) {
	let strip = |top: f32| Bounds::new(point(px(0.), px(top)), size(px(60.), px(20.)));
	let tiles = |left: f32, top: f32, mode| {
		let square = Bounds::new(point(px(left), px(top)), size(px(20.), px(20.)));
		Brush::image(Arc::clone(swatch))
			.fit(ObjectFit::Fill)
			.tile(mode)
			.relative_to(square)
	};
	window.paint_path_brush(rectangle(strip(0.)), &tiles(0., 0., TileMode::Repeat));
	window.paint_path_brush(rectangle(strip(20.)), &tiles(0., 20., TileMode::Mirror));
	let middle = tiles(20., 40., TileMode::Decal).opacity(0.5);
	window.paint_path_brush(rectangle(strip(40.)), &middle);
	let past = tiles(-20., 60., TileMode::Clamp);
	window.paint_path_brush(rectangle(strip(60.)), &past);
	let natural = Brush::image(Arc::clone(swatch))
		.fit(ObjectFit::None)
		.repeating()
		.in_pixels();
	let column = Bounds::new(point(px(64.), px(0.)), size(px(30.), px(60.)));
	window.paint_path_brush(rectangle(column), &natural);

	let stops = [
		linear_color_stop(rgb(0xff_0000), 0.),
		linear_color_stop(rgb(0x00_00ff), 1.),
	];
	let across = Bounds::new(point(px(100.), px(0.)), size(px(50.), px(60.)));
	let heat = Brush::linear_gradient(90., stops)
		.tile(TileMode::Mirror)
		.relative_to(across);
	for left in [100., 160.] {
		let bar = Bounds::new(point(px(left), px(0.)), size(px(40.), px(60.)));
		window.paint_path_brush(rectangle(bar), &heat);
	}
}

/// Two 60 px squares and a 60 px bar. The left square has a sweep from 3 o'clock, red round its
/// first half turn and blue round the other. The middle one has a sweep from 12 o'clock, red and
/// blue by turns every eighth of a turn. The bar has a gradient from red 10 px into it to blue
/// 10 px from its end.
fn kinds(_: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let halves = |turn: f32| {
		[
			linear_color_stop(rgb(0xff_0000), 0.),
			linear_color_stop(rgb(0xff_0000), turn / 2.),
			linear_color_stop(rgb(0x00_00ff), turn / 2.),
			linear_color_stop(rgb(0x00_00ff), turn),
		]
	};
	let square = |left: f32| Bounds::new(point(px(left), px(0.)), size(px(60.), px(60.)));
	let middle = point(0.5, 0.5);
	let from_right = Brush::sweep_gradient(middle, 90., halves(1.));
	window.paint_path_brush(rectangle(square(0.)), &from_right);
	let eighths = Brush::sweep_gradient(middle, 0., halves(0.25)).repeating();
	window.paint_path_brush(rectangle(square(70.)), &eighths);

	let stops = [
		linear_color_stop(rgb(0xff_0000), 0.),
		linear_color_stop(rgb(0x00_00ff), 1.),
	];
	let across =
		Brush::linear_gradient_between(point(150., 0.), point(190., 0.), stops).in_pixels();
	let bar = Bounds::new(point(px(140.), px(0.)), size(px(60.), px(60.)));
	window.paint_path_brush(rectangle(bar), &across);
}

/// Four squares, 40 px wide, each with something combined with it: a hole 20 px wide cut in blue, a
/// cyan quad multiplied with yellow, the swatch added to green, and red kept only where a layer
/// draws, which is the left half.
fn blends(swatch: &Arc<RenderImage>, window: &mut Window) {
	let square = |left: f32| Bounds::new(point(px(left), px(0.)), size(px(40.), px(40.)));
	for (left, color) in [
		(0., 0x00_00ff),
		(40., 0xff_ff00),
		(80., 0x00_ff00),
		(120., 0xff_0000),
	] {
		window.paint_path(rectangle(square(left)), rgb(color));
	}
	window.with_blend_mode(BlendMode::DestinationOut, |window| {
		window.paint_path(rectangle(square(0.).inset(px(10.))), black());
	});
	window.with_blend_mode(BlendMode::Multiply, |window| {
		window.paint_quad(fill(square(40.), rgb(0x00_ffff)));
	});
	window.with_blend_mode(BlendMode::Plus, |window| {
		let corners = Corners::default();
		window.paint_image_source(
			square(80.),
			corners,
			Arc::clone(swatch),
			ObjectFit::Fill,
			false,
		);
	});
	let kept = square(120.);
	window.with_content_mask(Some(ContentMask { bounds: kept }), |window| {
		window.with_blend_mode(BlendMode::DestinationIn, |window| {
			window.with_layer(Layer::default(), |window| {
				let half = Bounds::new(kept.origin, size(px(20.), px(40.)));
				window.paint_path(rectangle(half), black());
			});
		});
	});
}

/// Four quads, 40 px wide: one round and bordered with a gradient from red to blue, one of red
/// squares over a green shadow 20 px wide, one of blue stripes, and one with a dashed border around a
/// red shadow 6 px wide. The fifth has such a border too, and is narrower than it. The last has
/// only a shadow inside its top edge, and ends half way down a pixel.
fn quads(_: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let square = |left: f32| Bounds::new(point(px(left), px(0.)), size(px(40.), px(40.)));
	let across = linear_gradient(
		90.,
		linear_color_stop(rgb(0xff_0000), 0.),
		linear_color_stop(rgb(0x00_00ff), 1.),
	);
	let gradient: PaintQuad = fill(square(0.), across)
		.corner_radii(px(12.))
		.border_widths(px(4.))
		.border_color(black());
	window.paint_quad(gradient);
	let corners = Corners::default();
	let under = BoxShadow::new(px(0.), px(0.), rgb(0x00_aa00).into()).spread_radius(px(-10.));
	window.paint_drop_shadows(square(50.), corners, &[under]);
	window.paint_quad(fill(square(50.), checkerboard(rgb(0xff_0000), 10.)));
	window.paint_quad(fill(square(100.), pattern_slash(rgb(0x00_00ff), 8., 8.)));
	let narrow = Bounds::new(point(px(195.), px(0.)), size(px(2.), px(40.)));
	for bounds in [square(150.), narrow] {
		let widths = Edges::all(px(4.));
		window.paint_quad(quad(
			bounds,
			corners,
			white(),
			widths,
			black(),
			BorderStyle::Dashed,
		));
	}
	let within = BoxShadow::new(px(0.), px(0.), rgb(0xff_0000).into()).spread_radius(px(6.));
	window.paint_inset_shadows(square(150.).inset(px(4.)), corners, &[within.inset()]);
	let halfway = Bounds::new(point(px(205.), px(0.)), size(px(10.), px(20.5)));
	let from_top = BoxShadow::new(px(0.), px(4.), black()).inset();
	window.paint_inset_shadows(halfway, corners, &[from_top]);
}

fn swatch() -> RenderImage {
	// The pixels are blue, green, red and alpha, whatever their type calls them.
	let pixels = [[0, 0, 0xff, 0xff], [0xff, 0, 0, 0xff]].concat();
	let image = RgbaImage::from_raw(2, 1, pixels).expect("two pixels are eight bytes");
	RenderImage::new(vec![Frame::new(image)])
}

fn rectangle(bounds: Bounds<Pixels>) -> Path {
	let mut builder = PathBuilder::fill();
	let corners = [
		bounds.origin,
		bounds.top_right(),
		bounds.bottom_right(),
		bounds.bottom_left(),
	];
	builder.add_polygon(&corners, true);
	built(builder)
}

fn built(builder: PathBuilder) -> Path {
	builder
		.build()
		.expect("the app's paths are of finite numbers")
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
}

/// Opens the app's window, with the narrow box.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Drawing>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Drawing {
			wide: false,
			swatch: Arc::new(swatch()),
		})
	})
}
