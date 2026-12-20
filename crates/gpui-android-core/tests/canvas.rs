//! A canvas reaches the host as the display list its closures draw, at the size its style gives it
//! or, failing that, the size the host lays it out at.

mod batches;
mod support;

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, ClippedDrawing, ColorFilter, DashPhase, Gradient,
	GradientDrawing, Host, HostCommandDrawing, HostEvent, ImageDrawing, Layer, LayeredDrawing,
	NodeId, PointerPhase, StrokeTrim, TestApp, TextDrawing, Transform, TransformedDrawing,
	radial_gradient,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Application, BorderStyle, Bounds, ContentMask, Corners, Edges, FontStyle,
	FontWeight, ImageSource, LineCap, LineJoin, MouseButton, ObjectFit, Path, PathBuilder,
	PathStyle, Pixels, RenderImage, SharedUri, StrikethroughStyle, StrokeOptions, TextAlign,
	TextStyle, UnderlineStyle, Window, WindowOptions, bounds, canvas, div, fill, linear_color_stop,
	linear_gradient, outline, pattern_slash, point, px, quad, rems, rgb, size, uniform_list,
};
use gpui_android_wire::{
	self as wire, Batch, ClipRect, ColorStop, ColorStopsBuf, CommandRect, DisplayListBuf, FillRule,
	ImageRect, LinearGradient, Op, Paint, Prop, PropChange, Quad, RadialGradient, Rgba, Segment,
	Stroke, TextLine,
};
use image::{Frame, RgbaImage};
use serde_json::json;

const RED: Paint = Paint::Solid(Rgba(0xff00_00ff));

/// A canvas that fills its bounds red, sized by `size`.
fn red(size: fn(gpui::Canvas<()>) -> gpui::Canvas<()>) -> AnyElement {
	let painted = canvas(
		|_, _, _| (),
		|bounds, (), window, _| window.paint_path(rectangle(bounds), rgb(0xff_0000)),
	);
	size(painted).into_any_element()
}

/// A path that fills `bounds`.
fn rectangle(bounds: Bounds<Pixels>) -> Path {
	let mut builder = PathBuilder::fill();
	builder.add_polygon(
		&[
			bounds.origin,
			bounds.top_right(),
			bounds.bottom_right(),
			bounds.bottom_left(),
		],
		true,
	);
	builder.build().expect("a rectangle's corners are finite")
}

/// The list of a canvas `width` by `height` that [`red`] fills.
fn filled(width: f32, height: f32) -> String {
	let mut list = DisplayListBuf::new(width, height);
	list.fill(FillRule::EvenOdd, RED, &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: width, y: 0. },
		Segment::LineTo {
			x: width,
			y: height,
		},
		Segment::LineTo { x: 0., y: height },
		Segment::Close,
	]);
	format!("{list:?}")
}

/// The display lists that the batches submitted since the last call set, with their nodes.
fn drawn(app: &mut TestApp) -> Vec<(NodeId, String)> {
	let mut drawn = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::DisplayList(list)) = change {
					drawn.push((node, format!("{list:?}")));
				}
			}
		}
	}
	drawn
}

/// Opens a window that shows `build`'s tree, and returns the display lists that the batch that
/// creates it sets.
fn opened(app: &mut TestApp, build: fn() -> AnyElement) -> Vec<(NodeId, String)> {
	support::open(app, build);
	drawn(app)
}

#[test]
fn a_canvas_with_an_absolute_size_is_drawn_in_the_render_that_adds_it() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || red(|canvas| canvas.w(px(40.)).h(px(30.))));
	assert_eq!(lists, [(NodeId(0), filled(40., 30.))]);
}

#[test]
fn a_canvas_sized_by_layout_is_blank_until_the_host_reports_its_size() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		div()
			.w(px(100.))
			.h(px(50.))
			.child(red(Styled::size_full))
			.into_any_element()
	});
	assert_eq!(lists, []);

	let canvas = NodeId(1);
	app.canvas_size(canvas, 100., 50.);
	assert_eq!(drawn(&mut app), [(canvas, filled(100., 50.))]);

	app.canvas_size(canvas, 100., 50.);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn a_canvas_laid_out_at_another_size_is_drawn_at_it_until_its_style_changes_size() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || red(|canvas| canvas.w(px(40.)).h(px(30.))));
	app.take_batches();
	let canvas = NodeId(0);

	app.canvas_size(canvas, 40., 30.);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());

	app.canvas_size(canvas, 20., 30.);
	assert_eq!(drawn(&mut app), [(canvas, filled(20., 30.))]);

	// A render for another reason keeps the size the host laid the canvas out at.
	support::show(&mut app, &screen, || {
		red(|canvas| canvas.w(px(40.)).h(px(30.)).opacity(0.5))
	});
	assert_eq!(drawn(&mut app), []);

	support::show(&mut app, &screen, || {
		red(|canvas| canvas.w(px(60.)).h(px(30.)).opacity(0.5))
	});
	assert_eq!(drawn(&mut app), [(canvas, filled(60., 30.))]);

	// The size the host laid the canvas out at before its style changed is forgotten.
	support::show(&mut app, &screen, || {
		red(|canvas| canvas.w(px(60.)).h(px(30.)).opacity(0.25))
	});
	assert_eq!(drawn(&mut app), []);
}

/// A canvas 40 by 30 that sends a message each time it is drawn.
struct Counted(Sender<()>);

impl Render for Counted {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let draws = self.0.clone();
		let painted = canvas(
			|_, _, _| (),
			move |_, (), _, _| draws.send(()).expect("the test outlives the app"),
		);
		painted.w(px(40.)).h(px(30.))
	}
}

#[test]
fn a_report_of_the_size_a_canvas_was_drawn_at_does_not_draw_it_again() {
	let mut app = TestApp::new();
	let (sender, draws) = mpsc::channel();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Counted(sender))
		})
		.expect("the app has no window yet");
	});
	app.take_batches();
	assert_eq!(draws.try_iter().count(), 1);

	app.canvas_size(NodeId(0), 40., 30.);
	assert_eq!(draws.try_iter().count(), 0);
}

#[test]
fn a_report_on_a_canvas_that_is_gone_is_dropped() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div().child(red(Styled::size_full)).into_any_element()
	});
	app.take_batches();
	support::show(&mut app, &screen, || div().into_any_element());
	app.take_batches();

	app.canvas_size(NodeId(1), 10., 10.);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn a_canvas_in_a_row_is_drawn_once_the_host_reports_its_size() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		let rows = |rows: Range<usize>, _: &mut Window, _: &mut gpui::App| {
			let row = |_| red(Styled::size_full);
			rows.map(row).collect::<Vec<_>>()
		};
		uniform_list("rows", 1, rows).into_any_element()
	});
	app.take_batches();
	app.list_range(NodeId(0), 1, 0..1);
	app.take_batches();

	app.canvas_size(NodeId(1), 300., 40.);
	assert_eq!(drawn(&mut app), [(NodeId(1), filled(300., 40.))]);
}

#[test]
fn clips_transforms_and_the_strokes_in_them_are_drawn_in_order() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let mask = ContentMask {
					bounds: bounds(point(px(1.), px(2.)), size(px(3.), px(4.))),
				};
				window.with_content_mask(Some(mask), |window| {
					let transform = Transform {
						translation: point(px(5.), px(6.)),
						rotation: 90.,
						scale: size(2., 3.),
						origin: point(px(7.), px(8.)),
					};
					window.with_transform(transform, |window| {
						let options = StrokeOptions {
							line_width: 2.,
							line_cap: LineCap::Round,
							line_join: LineJoin::Bevel,
							..StrokeOptions::default()
						};
						let mut builder = PathBuilder::stroke(px(2.))
							.with_style(PathStyle::Stroke(options))
							.dash_array(&[px(4.)])
							.dash_phase(px(1.5))
							.trim(0.25, 1.5);
						builder.move_to(point(px(0.), px(0.)));
						builder.line_to(point(px(10.), px(0.)));
						window.paint_path(builder.build().unwrap(), rgb(0xff_0000));
					});
				});
			},
		);
		painted.w(px(10.)).h(px(10.)).into_any_element()
	});

	let mut list = DisplayListBuf::new(10., 10.);
	list.clip(&ClipRect {
		x: 1.,
		y: 2.,
		width: 3.,
		height: 4.,
	});
	list.transform(&gpui_android_wire::Transform {
		translate_x: 5.,
		translate_y: 6.,
		rotation: 90.,
		scale_x: 2.,
		scale_y: 3.,
		origin_x: 7.,
		origin_y: 8.,
	});
	let stroke = Stroke {
		width: 2.,
		cap: LineCap::Round,
		join: LineJoin::Bevel,
		miter_limit: 4.,
		trim_start: 0.25,
		trim_end: 1.,
		dash_phase: 1.5,
	};
	list.stroke(&stroke, &[4., 4.], RED, &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 10., y: 0. },
	]);
	list.end();
	list.end();
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_gradient_spans_the_bounds_of_the_path_it_paints_between_its_stops() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let path = rectangle(bounds(point(px(10.), px(0.)), size(px(40.), px(20.))));
				let gradient = linear_gradient(
					90.,
					linear_color_stop(rgb(0xff_0000), 0.25),
					linear_color_stop(rgb(0x00_00ff), 0.75),
				);
				window.paint_path(path.clone(), gradient);
				let radial = radial_gradient(
					point(0.25, 0.5),
					0.75,
					linear_color_stop(rgb(0xff_0000), 0.25),
					linear_color_stop(rgb(0x00_00ff), 1.),
				);
				window.paint_path(path, radial);
			},
		);
		painted.w(px(60.)).h(px(20.)).into_any_element()
	});

	let linear_stops = stops(&[(0.25, 0xff00_00ff), (0.75, 0x0000_ffff)]);
	let gradient = Paint::LinearGradient {
		line: LinearGradient {
			start_x: 10.,
			start_y: 10.,
			end_x: 50.,
			end_y: 10.,
		},
		stops: linear_stops.as_records(),
	};
	let radial_stops = stops(&[(0.25, 0xff00_00ff), (1., 0x0000_ffff)]);
	let radial = Paint::RadialGradient {
		circle: RadialGradient {
			center_x: 20.,
			center_y: 10.,
			radius: 15.,
		},
		stops: radial_stops.as_records(),
	};
	let path = [
		Segment::MoveTo { x: 10., y: 0. },
		Segment::LineTo { x: 50., y: 0. },
		Segment::LineTo { x: 50., y: 20. },
		Segment::LineTo { x: 10., y: 20. },
		Segment::Close,
	];
	let mut list = DisplayListBuf::new(60., 20.);
	list.fill(FillRule::EvenOdd, gradient, &path);
	list.fill(FillRule::EvenOdd, radial, &path);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

/// The stops of a gradient, each a fraction along it and a color.
fn stops(stops: &[(f32, u32)]) -> ColorStopsBuf {
	let mut sent = ColorStopsBuf::default();
	for &(at, color) in stops {
		sent.push(&ColorStop {
			at,
			color: Rgba(color),
		});
	}
	sent
}

#[test]
fn a_gradient_of_any_number_of_stops_spans_the_path_it_paints_unless_a_number_is_not_finite() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|bounds, (), window, _| {
				let stops = [
					linear_color_stop(rgb(0xff_0000), 0.),
					linear_color_stop(rgb(0x00_ff00), 0.5),
					linear_color_stop(rgb(0x00_00ff), 1.),
				];
				let path = rectangle(bounds);
				window.paint_path_gradient(path.clone(), &Gradient::linear(90., stops));
				window.paint_path_gradient(
					path.clone(),
					&Gradient::radial(point(0.5, 0.5), 0.5, stops),
				);
				window.paint_path_gradient(path, &Gradient::linear(f32::NAN, stops));
			},
		);
		painted.w(px(40.)).h(px(20.)).into_any_element()
	});

	let three = stops(&[(0., 0xff00_00ff), (0.5, 0x00ff_00ff), (1., 0x0000_ffff)]);
	let path = [
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 40., y: 0. },
		Segment::LineTo { x: 40., y: 20. },
		Segment::LineTo { x: 0., y: 20. },
		Segment::Close,
	];
	let mut list = DisplayListBuf::new(40., 20.);
	let line = LinearGradient {
		start_x: 0.,
		start_y: 10.,
		end_x: 40.,
		end_y: 10.,
	};
	list.fill(
		FillRule::EvenOdd,
		Paint::LinearGradient {
			line,
			stops: three.as_records(),
		},
		&path,
	);
	let circle = RadialGradient {
		center_x: 20.,
		center_y: 10.,
		radius: 10.,
	};
	list.fill(
		FillRule::EvenOdd,
		Paint::RadialGradient {
			circle,
			stops: three.as_records(),
		},
		&path,
	);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_linear_gradient_whose_stops_are_off_its_span_is_stretched_to_them() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|bounds, (), window, _| {
				let stops = [
					linear_color_stop(rgb(0xff_0000), -0.5),
					linear_color_stop(rgb(0x00_00ff), 1.5),
				];
				window.paint_path_gradient(rectangle(bounds), &Gradient::linear(90., stops));
			},
		);
		painted.w(px(40.)).h(px(20.)).into_any_element()
	});

	let two = stops(&[(0., 0xff00_00ff), (1., 0x0000_ffff)]);
	let path = [
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 40., y: 0. },
		Segment::LineTo { x: 40., y: 20. },
		Segment::LineTo { x: 0., y: 20. },
		Segment::Close,
	];
	let mut list = DisplayListBuf::new(40., 20.);
	let line = LinearGradient {
		start_x: -20.,
		start_y: 10.,
		end_x: 60.,
		end_y: 10.,
	};
	list.fill(
		FillRule::EvenOdd,
		Paint::LinearGradient {
			line,
			stops: two.as_records(),
		},
		&path,
	);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_canvas_hears_the_clicks_on_it_as_an_interactive_element_does() {
	static CLICKS: AtomicUsize = AtomicUsize::new(0);
	let mut app = TestApp::new();
	support::open(&mut app, || {
		canvas(|_, _, _| (), |_, (), _, _| ())
			.id("pad")
			.on_click(|_, _, _| {
				CLICKS.fetch_add(1, Ordering::Relaxed);
			})
			.w(px(10.))
			.h(px(10.))
			.into_any_element()
	});
	app.click(NodeId(0));
	assert_eq!(CLICKS.load(Ordering::Relaxed), 1);
}

#[test]
#[should_panic(expected = "a gradient has at least two stops, not 1")]
fn a_gradient_of_one_stop_panics() {
	let _ = Gradient::linear(0., [linear_color_stop(rgb(0xff_0000), 0.)]);
}

#[test]
fn what_is_drawn_in_a_clip_path_and_a_layer_is_held_in_them_until_they_end() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|bounds, (), window, _| {
				let layer = Layer {
					opacity: 0.5,
					color_filter: Some(ColorFilter::tint(rgb(0xff_0000))),
				};
				window.with_layer(layer, |window| {
					let mut corner = PathBuilder::stroke(px(4.));
					corner.move_to(point(px(0.), px(0.)));
					corner.line_to(point(px(10.), px(0.)));
					corner.line_to(point(px(10.), px(10.)));
					let corner = corner.build().unwrap();
					window.with_clip_path(&corner, |window| {
						window.paint_path(rectangle(bounds), rgb(0xff_0000));
					});
				});
			},
		);
		painted.w(px(10.)).h(px(10.)).into_any_element()
	});

	#[rustfmt::skip]
	let tint = [
		0., 0., 0., 0., 255.,
		0., 0., 0., 0., 0.,
		0., 0., 0., 0., 0.,
		0., 0., 0., 1., 0.,
	];
	let mut list = DisplayListBuf::new(10., 10.);
	list.layer(0.5, Some(&tint));
	list.clip_path(FillRule::EvenOdd, &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 10., y: 0. },
		Segment::LineTo { x: 10., y: 10. },
	]);
	list.fill(FillRule::EvenOdd, RED, &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 10., y: 0. },
		Segment::LineTo { x: 10., y: 10. },
		Segment::LineTo { x: 0., y: 10. },
		Segment::Close,
	]);
	list.end();
	list.end();
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_quad_is_drawn_with_its_bounds_corners_background_and_border() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let area = bounds(point(px(1.), px(2.)), size(px(30.), px(20.)));
				let rounded = fill(area, rgb(0xff_0000))
					.corner_radii(px(4.))
					.border_widths(px(2.))
					.border_color(rgb(0x00_00ff));
				window.paint_quad(rounded);
				window.paint_quad(outline(area, rgb(0x00_ff00), BorderStyle::Dashed));
				let gradient = linear_gradient(
					90.,
					linear_color_stop(rgb(0xff_0000), 0.),
					linear_color_stop(rgb(0x00_00ff), 1.),
				);
				let radii = Corners {
					top_left: px(1.),
					top_right: px(2.),
					bottom_right: px(3.),
					bottom_left: px(4.),
				};
				let widths = Edges {
					top: px(5.),
					right: px(6.),
					bottom: px(7.),
					left: px(8.),
				};
				window.paint_quad(quad(
					area,
					radii,
					rgb(0xff_ff00),
					widths,
					rgb(0x00_00ff),
					BorderStyle::Solid,
				));
				window.paint_quad(fill(area, rgb(0x00_ff00)).background(gradient));
				window.paint_quad(fill(area, pattern_slash(rgb(0xff_0000), 1., 2.)));
			},
		);
		painted.w(px(40.)).h(px(30.)).into_any_element()
	});

	let area = Quad {
		x: 1.,
		y: 2.,
		width: 30.,
		height: 20.,
		top_left_radius: 0.,
		top_right_radius: 0.,
		bottom_right_radius: 0.,
		bottom_left_radius: 0.,
		background: Rgba(0),
		border_top_width: 0.,
		border_right_width: 0.,
		border_bottom_width: 0.,
		border_left_width: 0.,
		border_color: Rgba(0),
	};
	let mut list = DisplayListBuf::new(40., 30.);
	list.quad(&Quad {
		top_left_radius: 4.,
		top_right_radius: 4.,
		bottom_right_radius: 4.,
		bottom_left_radius: 4.,
		background: Rgba(0xff00_00ff),
		border_top_width: 2.,
		border_right_width: 2.,
		border_bottom_width: 2.,
		border_left_width: 2.,
		border_color: Rgba(0x0000_ffff),
		..area
	});
	// A dashed border is drawn solid, as a div's is.
	list.quad(&Quad {
		border_top_width: 1.,
		border_right_width: 1.,
		border_bottom_width: 1.,
		border_left_width: 1.,
		border_color: Rgba(0x00ff_00ff),
		..area
	});
	list.quad(&Quad {
		top_left_radius: 1.,
		top_right_radius: 2.,
		bottom_right_radius: 3.,
		bottom_left_radius: 4.,
		background: Rgba(0xffff_00ff),
		border_top_width: 5.,
		border_right_width: 6.,
		border_bottom_width: 7.,
		border_left_width: 8.,
		border_color: Rgba(0x0000_ffff),
		..area
	});
	// A gradient or a pattern fills nothing.
	list.quad(&area);
	list.quad(&area);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_line_of_text_is_drawn_in_the_middle_of_its_bounds_against_the_side_its_style_aligns_it_to() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let area = bounds(point(px(10.), px(20.)), size(px(60.), px(10.)));
				let style = TextStyle {
					color: rgb(0x00_00ff).into(),
					font_family: "serif".into(),
					font_size: rems(0.75).into(),
					font_weight: FontWeight::BOLD,
					font_style: FontStyle::Italic,
					letter_spacing: px(1.5).into(),
					underline: Some(UnderlineStyle::default()),
					..TextStyle::default()
				};
				window.paint_text(area, "Start", &style);
				let centered = TextStyle {
					text_align: TextAlign::Center,
					strikethrough: Some(StrikethroughStyle::default()),
					..TextStyle::default()
				};
				window.paint_text(area, "Middle", &centered);
				let ended = TextStyle {
					text_align: TextAlign::Right,
					..TextStyle::default()
				};
				window.paint_text(area, "End", &ended);
			},
		);
		painted.w(px(80.)).h(px(40.)).into_any_element()
	});

	let plain = TextLine {
		x: 10.,
		y: 25.,
		anchor: 0.,
		size: 16.,
		weight: 400.,
		letter_spacing: 0.,
		color: Rgba(0x0000_00ff),
		italic: false,
		underline: false,
		strikethrough: false,
	};
	let mut list = DisplayListBuf::new(80., 40.);
	// A rem is 16 px, and a length of letter spacing is in ems of the font's size.
	list.text(
		&TextLine {
			size: 12.,
			weight: 700.,
			letter_spacing: 0.125,
			color: Rgba(0x0000_ffff),
			italic: true,
			underline: true,
			..plain
		},
		"serif",
		"Start",
	);
	list.text(
		&TextLine {
			x: 40.,
			anchor: 0.5,
			strikethrough: true,
			..plain
		},
		"sans-serif",
		"Middle",
	);
	list.text(
		&TextLine {
			x: 70.,
			anchor: 1.,
			..plain
		},
		"sans-serif",
		"End",
	);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

/// A canvas that draws `image` stretched over its top left 20 by 10 px with rounded corners, and
/// in grayscale fitted inside the rest of it.
fn imaged(image: ImageSource) -> AnyElement {
	let painted = canvas(
		|_, _, _| (),
		move |_, (), window, _| {
			let area = bounds(point(px(0.), px(0.)), size(px(20.), px(10.)));
			window.paint_image_source(area, px(3.).into(), image.clone(), ObjectFit::Fill, false);
			let rest = bounds(point(px(20.), px(0.)), size(px(20.), px(30.)));
			window.paint_image_source(rest, Corners::default(), image, ObjectFit::Contain, true);
		},
	);
	painted.w(px(40.)).h(px(30.)).into_any_element()
}

#[test]
fn an_image_is_drawn_in_its_bounds_with_its_corners_fit_and_grayscale() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		imaged(SharedUri::from("file:///android_asset/cat.png").into())
	});

	let rect = ImageRect {
		x: 0.,
		y: 0.,
		width: 20.,
		height: 10.,
		top_left_radius: 3.,
		top_right_radius: 3.,
		bottom_right_radius: 3.,
		bottom_left_radius: 3.,
		fit: wire::ObjectFit::Fill,
		grayscale: false,
	};
	let mut list = DisplayListBuf::new(40., 30.);
	list.image(&rect, "file:///android_asset/cat.png");
	list.image(
		&ImageRect {
			x: 20.,
			height: 30.,
			top_left_radius: 0.,
			top_right_radius: 0.,
			bottom_right_radius: 0.,
			bottom_left_radius: 0.,
			fit: wire::ObjectFit::Contain,
			grayscale: true,
			..rect
		},
		"file:///android_asset/cat.png",
	);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
fn a_command_the_host_registered_is_drawn_in_its_bounds_with_its_numbers_and_its_arguments() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let area = bounds(point(px(5.), px(2.)), size(px(30.), px(20.)));
				let arguments = json!({ "crests": 3 });
				window.paint_host_command("app.wave", area, &[0.25, 4.], &arguments);
			},
		);
		painted.w(px(40.)).h(px(30.)).into_any_element()
	});

	let rect = CommandRect {
		x: 5.,
		y: 2.,
		width: 30.,
		height: 20.,
	};
	let mut list = DisplayListBuf::new(40., 30.);
	list.custom(&rect, &[0.25, 4.], "app.wave", r#"{"crests":3}"#);
	assert_eq!(lists, [(NodeId(0), format!("{list:?}"))]);
}

#[test]
#[should_panic(expected = "the arguments of a canvas command are a JSON object")]
fn a_command_whose_arguments_are_not_an_object_panics() {
	let mut app = TestApp::new();
	opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|bounds, (), window, _| window.paint_host_command("app.wave", bounds, &[], &3),
		);
		painted.w(px(40.)).h(px(30.)).into_any_element()
	});
}

/// A view that shows a canvas that draws its image until it is rendered again.
struct DrawnOnce(Option<ImageSource>);

impl Render for DrawnOnce {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		match self.0.take() {
			Some(image) => imaged(image),
			None => red(|canvas| canvas.w(px(40.)).h(px(30.))),
		}
	}
}

#[test]
fn an_image_in_memory_is_held_for_the_host_for_as_long_as_a_canvas_draws_it() {
	let image = Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::new(1, 1))]));
	let held = Arc::downgrade(&image);
	let mut app = TestApp::new();
	let view = app.update(|cx| {
		let view = cx.new(|_| DrawnOnce(Some(image.into())));
		let root = view.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		view
	});
	let lists = drawn(&mut app);
	assert!(
		lists
			.iter()
			.any(|(_, list)| list.contains("gpui-image:frames/")),
		"{lists:?}"
	);
	assert!(held.strong_count() > 0);

	app.update(|cx| view.update(cx, |_, cx| cx.notify()));
	assert_eq!(held.strong_count(), 0);
}

#[test]
fn a_path_that_covers_nothing_paints_nothing() {
	let mut app = TestApp::new();
	let lists = opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|_, (), window, _| {
				let line = rectangle(bounds(point(px(10.), px(0.)), size(px(0.), px(20.))));
				let across = linear_gradient(
					90.,
					linear_color_stop(rgb(0xff_0000), 0.),
					linear_color_stop(rgb(0x00_00ff), 1.),
				);
				window.paint_path(line, across);

				let mut hairline = PathBuilder::stroke(px(0.));
				hairline.move_to(point(px(0.), px(0.)));
				hairline.line_to(point(px(20.), px(20.)));
				let hairline = hairline.build().expect("a line's ends are finite");
				window.paint_path(hairline, rgb(0xff_0000));
			},
		);
		painted.w(px(20.)).h(px(20.)).into_any_element()
	});
	let blank = DisplayListBuf::new(20., 20.);
	assert_eq!(lists, [(NodeId(0), format!("{blank:?}"))]);
}

#[test]
fn a_window_is_debug_printed_inside_a_clip() {
	let mut app = TestApp::new();
	opened(&mut app, || {
		let painted = canvas(
			|_, _, _| (),
			|bounds, (), window, _| {
				window.with_content_mask(Some(ContentMask { bounds }), |window| {
					assert!(format!("{window:?}").contains("Clip"));
				});
			},
		);
		painted.w(px(20.)).h(px(20.)).into_any_element()
	});
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad that is node 1, and a canvas sized by layout that is node 2, which logs the width it is
/// drawn at. A mouse down on the pad waits at the gate, so the test decides what is on the app's
/// queue when the app comes back to it.
struct Gated {
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for Gated {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let pad = div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|gated, _, _, _| {
				gated
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				gated.gate.recv().expect("the test opens the gate");
			}),
		);
		let log = self.log.clone();
		let painted = canvas(
			|_, _, _| (),
			move |bounds, (), _, _| {
				let width = f32::from(bounds.size.width);
				log.send(format!("drawn {width}"))
					.expect("the test outlives the app");
			},
		);
		div().child(pad).child(painted.size_full())
	}
}

#[test]
fn an_app_that_is_behind_draws_a_canvas_only_at_the_last_of_the_sizes_it_missed() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			cx.open_window(WindowOptions::default(), |_, cx| {
				cx.new(|_| Gated {
					log: log_sender,
					gate,
				})
			})
			.expect("the app has no window yet");
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});
	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(1)),
		phase: PointerPhase::Down,
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	for width in [30., 60.] {
		send(HostEvent::CanvasSize {
			attachment: ATTACHMENT,
			node: NodeId(2),
			width,
			height: 10.,
		});
	}
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "drawn 60");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
}

#[test]
#[should_panic(expected = "a window draws only in a canvas's closures")]
fn painting_outside_of_a_canvas_panics() {
	struct Painter;

	impl Render for Painter {
		fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
			let path = rectangle(bounds(point(px(0.), px(0.)), size(px(1.), px(1.))));
			window.paint_path(path, rgb(0xff_0000));
			div()
		}
	}

	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(gpui::WindowOptions::default(), |_, cx| cx.new(|_| Painter))
			.unwrap();
	});
}
