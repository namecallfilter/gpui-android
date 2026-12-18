//! A canvas bound to a driven value reaches the host as a binding of its drawing: each end of each
//! interval between the stops that it builds from its size, drawn by its closures at that size. One
//! bound to two values sends each corner of each cell between the stops of the two.

mod batches;

use batches::batches;
use gpui::android::{
	Animated, CubicBezier, DrawingStops, DrivenValue, NodeId, TestApp, Timing, TransitionElement,
	driven_canvas, driven_canvas2,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Canvas, Entity, Path, PathBuilder, Pixels, Size, Window, WindowOptions, div,
	point, px, rgb,
};
use gpui_android_wire::{
	DisplayListBuf, DrawingGridBuf, DrawingsBuf, Easing, FillRule, GridStopsBuf, Interval, Paint,
	Rgba, Segment, ValueId,
};

/// Shows what `build` makes of a free value at 0.
struct Screen {
	value: Entity<DrivenValue>,
	build: fn(&Entity<DrivenValue>) -> AnyElement,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(&self.value)
	}
}

fn open(app: &mut TestApp, build: fn(&Entity<DrivenValue>) -> AnyElement) -> Entity<DrivenValue> {
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let screen = cx.new(|_| Screen {
			value: value.clone(),
			build,
		});
		cx.open_window(WindowOptions::default(), |_, _| screen)
			.expect("the app has no window yet");
		value
	})
}

/// A canvas whose value moves it through red bars, as wide as the stops that `stops` builds from
/// the canvas's size. Each end of an interval is drawn as tall as its neighbor is wide.
fn bars(
	value: &Entity<DrivenValue>, stops: impl 'static + FnOnce(Size<Pixels>) -> DrawingStops<f32>,
) -> Canvas<Path> {
	driven_canvas(
		value,
		stops,
		|_, end, _, _| {
			let (width, height) = (px(*end.stop), px(*end.neighbor));
			let mut builder = PathBuilder::fill();
			let corners = [
				point(px(0.), px(0.)),
				point(width, px(0.)),
				point(width, height),
				point(px(0.), height),
			];
			builder.add_polygon(&corners, true);
			builder.build().expect("a bar's corners are finite")
		},
		|_, bar, window, _| window.paint_path(bar, rgb(0xff_0000)),
	)
}

/// Bars at the numbers -1, 1 and 3, 10, 20 and 30 wide, whatever the canvas's size.
fn three_bars(value: &Entity<DrivenValue>) -> Canvas<Path> {
	bars(value, |_| {
		DrawingStops::new((-1., 10.), (1., 20.), CubicBezier::EASE)
			.then((3., 30.), CubicBezier::LINEAR)
	})
}

/// Two bars, 10 and 20 wide, at 0 and at a fortieth of the canvas's width, which the host reports
/// before the canvas builds them.
fn bars_to_a_fortieth(value: &Entity<DrivenValue>) -> Canvas<Path> {
	bars(value, |size| {
		assert!(
			size.width > px(0.),
			"the canvas builds its stops once the host reports its size"
		);
		let fortieth = f32::from(size.width) / 40.;
		DrawingStops::new((0., 10.), (fortieth, 20.), CubicBezier::LINEAR)
	})
}

const EASE: Easing = Easing {
	x1: 0.25,
	y1: 0.1,
	x2: 0.25,
	y2: 1.,
};

const LINEAR: Easing = Easing {
	x1: 0.,
	y1: 0.,
	x2: 1.,
	y2: 1.,
};

/// The binding to the value 0 of what [`bars`] sends for a canvas `width` by 30 whose first stop
/// is at `first`: each of `intervals` is its easing, the widths of the bars at its ends, and the
/// number at its end.
fn sent(width: f32, first: f32, intervals: &[(Easing, [f32; 2], f32)]) -> String {
	let bar = |wide: f32, tall: f32| {
		let mut list = DisplayListBuf::new(width, 30.);
		list.fill(FillRule::EvenOdd, Paint::Solid(Rgba(0xff00_00ff)), &[
			Segment::MoveTo { x: 0., y: 0. },
			Segment::LineTo { x: wide, y: 0. },
			Segment::LineTo { x: wide, y: tall },
			Segment::LineTo { x: 0., y: tall },
			Segment::Close,
		]);
		list
	};
	let mut drawings: Option<DrawingsBuf> = None;
	for &(easing, [from, to], end) in intervals {
		let (first_end, second_end) = (bar(from, to), bar(to, from));
		let interval = Interval {
			easing,
			from: first_end.as_list(),
			to: second_end.as_list(),
			end,
		};
		match &mut drawings {
			Some(drawings) => drawings.push(interval),
			None => drawings = Some(DrawingsBuf::new(first, interval)),
		}
	}
	bound(&drawings.expect("a canvas has at least one interval"))
}

/// What [`three_bars`] sends for a canvas 40 by 30.
fn three_bars_sent() -> String {
	sent(40., -1., &[
		(EASE, [10., 20.], 1.),
		(LINEAR, [20., 30.], 3.),
	])
}

/// The binding of a canvas's drawing to the value 0 as `drawings`.
fn bound(drawings: &DrawingsBuf) -> String {
	format!("Bind(Binding {{ value: ValueId(0), mapping: Drawings({drawings:?}) }})")
}

#[test]
fn a_canvas_bound_to_a_value_binds_each_end_of_each_interval_drawn_beside_its_neighbor() {
	let mut app = TestApp::new();
	open(&mut app, |value| {
		three_bars(value).w(px(40.)).h(px(30.)).into_any_element()
	});
	assert_eq!(batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }",
		"Create { node: NodeId(0), kind: Canvas }",
		&format!(
			"SetProps {{ node: NodeId(0), props: [Set(Width(Dp(40.0))), Set(Height(Dp(30.0))), {}] }}",
			three_bars_sent()
		),
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_canvas_bound_to_a_value_and_sized_by_layout_follows_it_blank_until_the_host_reports_its_size()
{
	let mut app = TestApp::new();
	open(&mut app, |value| {
		let bars = three_bars(value).size_full();
		div().w(px(40.)).h(px(30.)).child(bars).into_any_element()
	});
	let blank = DisplayListBuf::default();
	let blank = DrawingsBuf::new(0., Interval {
		easing: LINEAR,
		from: blank.as_list(),
		to: blank.as_list(),
		end: 1.,
	});
	let created = batches(&mut app).concat();
	for op in [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(1), props: [Set(Width(Fraction(1.0))), Set(Height(Fraction(1.0))), {}] }}",
			bound(&blank)
		),
	] {
		assert!(created.contains(&op), "{op} is not in {created:?}");
	}
	app.update(App::refresh_windows);
	let rendered = batches(&mut app).concat();
	assert!(rendered.is_empty(), "{rendered:?}");

	app.canvas_size(NodeId(1), 40., 30.);
	assert_eq!(batches(&mut app).concat(), [format!(
		"SetProps {{ node: NodeId(1), props: [{}] }}",
		three_bars_sent()
	)]);
}

#[test]
fn a_canvas_builds_its_stops_once_the_host_reports_its_size_and_again_at_a_new_one() {
	let mut app = TestApp::new();
	let value = open(&mut app, |value| {
		let bars = bars_to_a_fortieth(value).size_full();
		div().w(px(40.)).h(px(30.)).child(bars).into_any_element()
	});
	batches(&mut app);
	app.canvas_size(NodeId(1), 40., 30.);
	let at = |width: f32, fortieth: f32| {
		let drawings = sent(width, 0., &[(LINEAR, [10., 20.], fortieth)]);
		format!("SetProps {{ node: NodeId(1), props: [{drawings}] }}")
	};
	assert_eq!(batches(&mut app).concat(), [at(40., 1.)]);

	app.update(|cx| {
		value.update(cx, |value, cx| {
			value.animate_to(1., Timing::spring(16., 1.), cx).detach();
		});
	});
	let moving = batches(&mut app).concat();
	assert!(
		matches!(&moving[..], [op] if op.starts_with("AnimateValue { value: ValueId(0)")),
		"the value moves: {moving:?}"
	);
	app.canvas_size(NodeId(1), 80., 30.);
	assert_eq!(
		batches(&mut app).concat(),
		[at(80., 2.)],
		"the new drawings are all that is sent, so the value goes on with its move"
	);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Drawing is bound to a value, so no transition moves it"]
fn a_debug_build_panics_on_a_canvas_bound_to_a_value_with_a_transition_of_its_drawing() {
	let mut app = TestApp::new();
	open(&mut app, |value| {
		three_bars(value)
			.w(px(40.))
			.h(px(30.))
			.transition(Animated::Drawing, Timing::spring(16., 0.4))
			.into_any_element()
	});
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn drawing_stops_out_of_order_are_refused_where_they_are_built() {
	let _ = DrawingStops::new((1., ()), (0., ()), CubicBezier::LINEAR);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn drawing_stops_at_one_number_are_refused_where_they_are_built() {
	let _ = DrawingStops::new((0., ()), (0., ()), CubicBezier::LINEAR);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn drawing_stops_that_are_not_finite_are_refused_where_they_are_built() {
	let _ = DrawingStops::new((0., ()), (f32::INFINITY, ()), CubicBezier::LINEAR);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn stops_out_of_order_that_a_canvas_builds_from_its_size_are_refused_where_they_are_built() {
	let mut app = TestApp::new();
	open(&mut app, |value| {
		let stops = |size: Size<Pixels>| {
			DrawingStops::new((f32::from(size.width), 10.), (0., 20.), CubicBezier::LINEAR)
		};
		bars(value, stops).w(px(40.)).h(px(30.)).into_any_element()
	});
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn stops_at_one_number_that_a_canvas_builds_from_its_size_are_refused_where_they_are_built() {
	let mut app = TestApp::new();
	open(&mut app, |value| {
		let stops = |size: Size<Pixels>| {
			let width = f32::from(size.width);
			DrawingStops::new((width, 10.), (width, 20.), CubicBezier::LINEAR)
		};
		bars(value, stops).w(px(40.)).h(px(30.)).into_any_element()
	});
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn stops_not_finite_that_a_canvas_builds_from_its_size_are_refused_where_they_are_built() {
	let mut app = TestApp::new();
	open(&mut app, |value| {
		let stops = |size: Size<Pixels>| {
			let past = f32::from(size.width) * f32::INFINITY;
			DrawingStops::new((0., 10.), (past, 20.), CubicBezier::LINEAR)
		};
		bars(value, stops).w(px(40.)).h(px(30.)).into_any_element()
	});
}

/// Shows what `build` makes of two free values at 0.
struct TwoValues {
	along: Entity<DrivenValue>,
	across: Entity<DrivenValue>,
	build: fn(&Entity<DrivenValue>, &Entity<DrivenValue>) -> AnyElement,
}

impl Render for TwoValues {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(&self.along, &self.across)
	}
}

fn open_two(
	app: &mut TestApp, build: fn(&Entity<DrivenValue>, &Entity<DrivenValue>) -> AnyElement,
) {
	app.update(|cx| {
		let along = cx.new(|cx| DrivenValue::free(0., cx));
		let across = cx.new(|cx| DrivenValue::free(0., cx));
		let screen = cx.new(|_| TwoValues {
			along,
			across,
			build,
		});
		cx.open_window(WindowOptions::default(), |_, _| screen)
			.expect("the app has no window yet");
	});
}

/// A canvas that two values move through red shapes, with stops along at -1, 1 and 3 and across
/// at 0 and 2. Each corner of a cell is drawn with the stop and the neighbor of each of its ends
/// as corners of its shape.
fn quads(along: &Entity<DrivenValue>, across: &Entity<DrivenValue>) -> Canvas<Path> {
	driven_canvas2(
		along,
		across,
		|_| {
			let along = DrawingStops::new((-1., 10.), (1., 20.), CubicBezier::EASE)
				.then((3., 30.), CubicBezier::LINEAR);
			let across = DrawingStops::new((0., 5.), (2., 15.), CubicBezier::LINEAR);
			(along, across)
		},
		|_, along, across, _, _| {
			let mut builder = PathBuilder::fill();
			let corners = [
				point(px(0.), px(0.)),
				point(px(*along.stop), px(0.)),
				point(px(*along.neighbor), px(*across.stop)),
				point(px(0.), px(*across.neighbor)),
			];
			builder.add_polygon(&corners, true);
			builder.build().expect("a shape's corners are finite")
		},
		|_, quad, window, _| window.paint_path(quad, rgb(0xff_0000)),
	)
}

/// What [`quads`] sends for a canvas 40 by 30, bound to the values 0 and 1.
fn quads_sent() -> String {
	let quad = |[along, along_neighbor]: [f32; 2], [across, across_neighbor]: [f32; 2]| {
		let mut list = DisplayListBuf::new(40., 30.);
		list.fill(FillRule::EvenOdd, Paint::Solid(Rgba(0xff00_00ff)), &[
			Segment::MoveTo { x: 0., y: 0. },
			Segment::LineTo { x: along, y: 0. },
			Segment::LineTo {
				x: along_neighbor,
				y: across,
			},
			Segment::LineTo {
				x: 0.,
				y: across_neighbor,
			},
			Segment::Close,
		]);
		list
	};
	let cell = |[along_start, along_end]: [[f32; 2]; 2]| {
		let [across_start, across_end] = [[5., 15.], [15., 5.]];
		[
			quad(along_start, across_start),
			quad(along_end, across_start),
			quad(along_start, across_end),
			quad(along_end, across_end),
		]
	};
	let mut along = GridStopsBuf::new(-1.);
	along.push(EASE, 1.);
	along.push(LINEAR, 3.);
	let mut across = GridStopsBuf::new(0.);
	across.push(LINEAR, 2.);
	let cells = [
		cell([[10., 20.], [20., 10.]]),
		cell([[20., 30.], [30., 20.]]),
	];
	bound_to_two(&DrawingGridBuf::new(ValueId(1), &along, &across, cells))
}

/// The binding of a canvas's drawing to the value 0 and another as `grid`.
fn bound_to_two(grid: &DrawingGridBuf) -> String {
	format!("Bind(Binding {{ value: ValueId(0), mapping: DrawingGrid({grid:?}) }})")
}

#[test]
fn a_canvas_bound_to_two_values_binds_each_corner_of_each_cell_drawn_beside_its_neighbors() {
	let mut app = TestApp::new();
	open_two(&mut app, |along, across| {
		quads(along, across)
			.w(px(40.))
			.h(px(30.))
			.into_any_element()
	});
	assert_eq!(batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }",
		"CreateValue { value: ValueId(1), number: 0.0, source: Free }",
		"Create { node: NodeId(0), kind: Canvas }",
		&format!(
			"SetProps {{ node: NodeId(0), props: [Set(Width(Dp(40.0))), Set(Height(Dp(30.0))), {}] }}",
			quads_sent()
		),
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_canvas_bound_to_two_values_and_sized_by_layout_follows_them_blank_until_the_host_reports_its_size()
 {
	let mut app = TestApp::new();
	open_two(&mut app, |along, across| {
		let quads = quads(along, across).size_full();
		div().w(px(40.)).h(px(30.)).child(quads).into_any_element()
	});
	let mut blank = GridStopsBuf::new(0.);
	blank.push(LINEAR, 1.);
	let corners: [DisplayListBuf; 4] = Default::default();
	let blank = DrawingGridBuf::new(ValueId(1), &blank, &blank, [corners]);
	let created = batches(&mut app).concat();
	for op in [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }".to_owned(),
		"CreateValue { value: ValueId(1), number: 0.0, source: Free }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(1), props: [Set(Width(Fraction(1.0))), Set(Height(Fraction(1.0))), {}] }}",
			bound_to_two(&blank)
		),
	] {
		assert!(created.contains(&op), "{op} is not in {created:?}");
	}

	app.canvas_size(NodeId(1), 40., 30.);
	assert_eq!(batches(&mut app).concat(), [format!(
		"SetProps {{ node: NodeId(1), props: [{}] }}",
		quads_sent()
	)]);
}
