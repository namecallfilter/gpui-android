//! Canvases whose drawing follows a driven value, which GPUI has no need of on a desktop, where
//! the app thread draws every frame.

use std::{array, iter};

use gpui_android_wire::{
	DisplayListBuf, DrawingGridBuf, DrawingsBuf, GridStopsBuf, Interval, MappingBuf,
};

use super::{CubicBezier, DrivenValue, ElementBinding};
use crate::element::PaintCanvas;
use crate::{App, Bounds, Canvas, Entity, Pixels, Size, Window};

/// The stops of a [`driven_canvas`], or of one value of a [`driven_canvas2`]: numbers of the
/// value, each with what the canvas draws there, and the easing of each interval between
/// neighboring stops.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawingStops<S> {
	stops: Vec<(f32, S)>,
	/// The easing of each interval, from the first.
	easings: Vec<CubicBezier>,
}

impl<S> DrawingStops<S> {
	/// Two stops, `from` and `to`, each a number of the value and what the canvas draws there, and
	/// the easing of the interval between them.
	///
	/// # Panics
	///
	/// Panics if a number is not finite, or if `to`'s is not above `from`'s.
	#[must_use]
	pub fn new(from: (f32, S), to: (f32, S), easing: CubicBezier) -> Self {
		let mut stops = Self {
			stops: Vec::new(),
			easings: vec![easing],
		};
		stops.push(from);
		stops.push(to);
		stops
	}

	/// These stops and then `to`, with `easing` for the interval between the last of these and
	/// `to`.
	///
	/// # Panics
	///
	/// Panics if `to`'s number is not a finite number above the last stop's.
	#[must_use]
	pub fn then(mut self, to: (f32, S), easing: CubicBezier) -> Self {
		self.push(to);
		self.easings.push(easing);
		self
	}

	/// The drawings of these stops, with each end of each interval drawn by `draw`.
	fn drawings(&self, mut draw: impl FnMut(IntervalEnd<'_, S>) -> DisplayListBuf) -> DrawingsBuf {
		let Self { stops, easings } = self;
		let mut drawings: Option<DrawingsBuf> = None;
		for (([from, to], easing), (end, _)) in
			iter::zip(iter::zip(self.ends(), easings), &stops[1..])
		{
			let first = draw(from);
			let second = draw(to);
			let interval = Interval {
				easing: easing.to_easing(),
				from: first.as_list(),
				to: second.as_list(),
				end: *end,
			};
			match &mut drawings {
				Some(drawings) => drawings.push(interval),
				None => drawings = Some(DrawingsBuf::new(stops[0].0, interval)),
			}
		}
		drawings.expect("drawing stops have at least two stops")
	}

	/// The two ends of each interval, from the first.
	fn ends(&self) -> impl Iterator<Item = [IntervalEnd<'_, S>; 2]> {
		iter::zip(&self.stops, &self.stops[1..]).map(|((_, from), (_, to))| {
			[
				IntervalEnd {
					stop: from,
					neighbor: to,
				},
				IntervalEnd {
					stop: to,
					neighbor: from,
				},
			]
		})
	}

	/// The numbers of these stops and the easings between them, as a grid sends them.
	fn grid_stops(&self) -> GridStopsBuf {
		let mut grid_stops = GridStopsBuf::new(self.stops[0].0);
		for ((number, _), easing) in iter::zip(&self.stops[1..], &self.easings) {
			grid_stops.push(easing.to_easing(), *number);
		}
		grid_stops
	}

	fn push(&mut self, stop: (f32, S)) {
		let above = self.stops.last().is_none_or(|&(last, _)| stop.0 > last);
		assert!(
			stop.0.is_finite() && above,
			"each stop's number is finite and above the one before"
		);
		self.stops.push(stop);
	}
}

/// One end of an interval between two neighboring stops of a [`driven_canvas`] or a
/// [`driven_canvas2`], which its closures draw.
#[derive(Debug)]
pub struct IntervalEnd<'a, S> {
	/// What the canvas draws at this end.
	pub stop: &'a S,
	/// What it draws at the interval's other end. The canvas moves between the two ends only when
	/// their drawings match, so a stop between two intervals can be drawn to match each neighbor.
	pub neighbor: &'a S,
}

impl<S> Clone for IntervalEnd<'_, S> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<S> Copy for IntervalEnd<'_, S> {}

/// A canvas whose drawing follows `value` on the frame the value changes, whether or not the app
/// thread is free, as a prop bound to it does.
///
/// `stops` builds, from the canvas's size, numbers of the value, each with what the canvas draws
/// there, so that a stop can be where a shape that is a length from an edge comes or goes. The size
/// can be zero along either axis, as for a canvas whose style or parent gives it no width. Between
/// two neighboring stops the host moves the canvas from the drawing at one to the drawing at the
/// other along the interval's easing, number by number and color by color, when the two match
/// as [`Animated::Drawing`](super::Animated::Drawing) says. When they do not, it shows the first
/// for the first half of the eased interval and the second for the rest. Before the first stop
/// it shows the drawing at the first stop, and after the last stop the drawing at the last.
///
/// The other closures draw each end of each interval, as [`canvas`](crate::canvas)'s draw the
/// canvas: `prepaint` is given the end, and `paint` what `prepaint` returned. Each end is drawn for
/// its interval, so neighboring intervals need not match each other: a stop between two intervals
/// is drawn once beside each neighbor, and a shape can morph from A into B and then from B into C.
/// The closures run in each render of the canvas once its size is known: `stops` once, and the
/// others twice for each interval. A render at a new size builds the stops again and sends their
/// drawings, and a value in the middle of a move goes on moving. Until the size is known the
/// canvas builds no stops and draws nothing, but follows `value` all the same, so a looping value
/// runs from the first frame that shows the canvas.
///
/// The canvas's drawing has no transition.
///
/// # Panics
///
/// The render that builds the stops panics where [`DrawingStops`] does, on a number that is not
/// finite or not above the one before. A debug build panics when it renders a canvas bound to a
/// value that has a transition of its drawing.
pub fn driven_canvas<S: 'static, T>(
	value: &Entity<DrivenValue>, stops: impl 'static + FnOnce(Size<Pixels>) -> DrawingStops<S>,
	prepaint: impl 'static + Fn(Bounds<Pixels>, IntervalEnd<'_, S>, &mut Window, &mut App) -> T,
	paint: impl 'static + Fn(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T> {
	let record = move |size: Option<Size<Pixels>>, window: &mut Window, cx: &mut App| {
		let Some(size) = size else {
			let blank = DisplayListBuf::default();
			return MappingBuf::Drawings(DrawingsBuf::new(0., Interval {
				easing: CubicBezier::LINEAR.to_easing(),
				from: blank.as_list(),
				to: blank.as_list(),
				end: 1.,
			}));
		};
		MappingBuf::Drawings(stops(size).drawings(|end| {
			let paint_end = |bounds, window: &mut Window, cx: &mut App| {
				let prepainted = prepaint(bounds, end, window, cx);
				paint(bounds, prepainted, window, cx);
			};
			window.record(size, paint_end, cx)
		}))
	};
	Canvas::new(PaintCanvas::Driven(DrivenPaint {
		value: value.clone(),
		across: None,
		record: Box::new(record),
	}))
}

/// A canvas whose drawing follows two values, `along` and `across`, on the frame either changes,
/// whether or not the app thread is free, as a [`driven_canvas`]'s follows one.
///
/// `stops` builds, from the canvas's size, the stops of each value, as a [`driven_canvas`]'s does
/// for its one. Their intervals make a grid, with a cell for each interval along and each across,
/// and the other closures draw each corner of each cell, as a [`driven_canvas`]'s draw each end of
/// an interval, given the end of the interval along and the end of the interval across that the
/// corner is at. Within a cell the host moves the canvas between the drawings at its four corners
/// along the easing of each interval, number by number and color by color, when the four match as
/// [`Animated::Drawing`](super::Animated::Drawing) says. When they do not, it shows the corner that
/// each eased interval is nearer. Before a value's first stop the canvas is drawn as at that stop,
/// and after its last as at the last.
///
/// The closures run as a [`driven_canvas`]'s do, but `prepaint` and `paint` four times for each
/// cell. Until the size is known the canvas draws nothing, but follows both values all the same.
///
/// The canvas's drawing has no transition.
///
/// # Panics
///
/// The render that builds the stops panics where [`DrawingStops`] does, on a number that is not
/// finite or not above the one before. A debug build panics when it renders a canvas bound to a
/// value that has a transition of its drawing.
pub fn driven_canvas2<A: 'static, B: 'static, T>(
	along: &Entity<DrivenValue>, across: &Entity<DrivenValue>,
	stops: impl 'static + FnOnce(Size<Pixels>) -> (DrawingStops<A>, DrawingStops<B>),
	prepaint: impl 'static
	+ Fn(
		Bounds<Pixels>,
		IntervalEnd<'_, A>,
		IntervalEnd<'_, B>,
		&mut Window,
		&mut App,
	) -> T,
	paint: impl 'static + Fn(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T> {
	let second = across.clone();
	let record = move |size: Option<Size<Pixels>>, window: &mut Window, cx: &mut App| {
		let across = cx.read_untracked(&second).id();
		let Some(size) = size else {
			let mut blank = GridStopsBuf::new(0.);
			blank.push(CubicBezier::LINEAR.to_easing(), 1.);
			let cell: [DisplayListBuf; 4] = array::from_fn(|_| DisplayListBuf::default());
			return MappingBuf::DrawingGrid(DrawingGridBuf::new(across, &blank, &blank, [cell]));
		};
		let (along_stops, across_stops) = stops(size);
		let mut draw = |along: IntervalEnd<'_, A>, across: IntervalEnd<'_, B>| {
			let paint_corner = |bounds, window: &mut Window, cx: &mut App| {
				let prepainted = prepaint(bounds, along, across, window, cx);
				paint(bounds, prepainted, window, cx);
			};
			window.record(size, paint_corner, cx)
		};
		let mut cells = Vec::new();
		for [along_start, along_end] in along_stops.ends() {
			for [across_start, across_end] in across_stops.ends() {
				let corners = [
					(along_start, across_start),
					(along_end, across_start),
					(along_start, across_end),
					(along_end, across_end),
				];
				cells.push(corners.map(|(along, across)| draw(along, across)));
			}
		}
		MappingBuf::DrawingGrid(DrawingGridBuf::new(
			across,
			&along_stops.grid_stops(),
			&across_stops.grid_stops(),
			cells,
		))
	};
	Canvas::new(PaintCanvas::Driven(DrivenPaint {
		value: along.clone(),
		across: Some(across.clone()),
		record: Box::new(record),
	}))
}

/// What a canvas bound to a value, and to a second one `across` if it has one, draws with.
pub(crate) struct DrivenPaint {
	value: Entity<DrivenValue>,
	across: Option<Entity<DrivenValue>>,
	record: Box<RecordDrawings>,
}

/// Records the drawings of a canvas at its size, or drawings of nothing while its size is not
/// known.
type RecordDrawings = dyn FnOnce(Option<Size<Pixels>>, &mut Window, &mut App) -> MappingBuf;

impl DrivenPaint {
	/// The binding of the canvas's drawing to its values, drawn at `size`, or drawing nothing while
	/// its size is not known. Binding the canvas before it is drawn has the host run a looping
	/// value from the first frame that shows the canvas, as it does for any other node bound to it.
	pub(crate) fn bind(
		self, size: Option<Size<Pixels>>, window: &mut Window, cx: &mut App,
	) -> ElementBinding {
		let drawings = (self.record)(size, window, cx);
		ElementBinding::drawings(self.value, self.across, drawings)
	}
}
