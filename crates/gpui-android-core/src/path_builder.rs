// Adapted from gpui 0.3.0, `src/path_builder.rs`.

mod affine;
mod arc;
mod bounds;

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use gpui_android_wire::{self as wire, DisplayListBuf, Segment};
pub use gpui_android_wire::{FillRule, LineCap, LineJoin};

use self::affine::Affine;
use self::arc::ArcFlags;
use crate::android::{Brush, DashPhase, StrokeTrim};
use crate::{Bounds, Corners, Pixels, Point, Size, point, px};

/// Style of the [`PathBuilder`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathStyle {
	/// Stroke style.
	Stroke(StrokeOptions),
	/// Fill style.
	Fill(FillOptions),
}

/// How a path is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillOptions {
	/// Which points are inside the path.
	pub fill_rule: FillRule,
}

impl Default for FillOptions {
	fn default() -> Self {
		Self {
			fill_rule: FillRule::EvenOdd,
		}
	}
}

/// How a path is stroked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeOptions {
	/// What the stroke ends in, at the ends of a subpath that is not closed and of each dash.
	pub line_cap: LineCap,
	/// What the stroke draws on the outside of a corner.
	pub line_join: LineJoin,
	/// The width of the stroke, in pixels.
	pub line_width: f32,
	/// How far a miter can reach from its corner, in halves of the width, before the corner is
	/// beveled instead.
	pub miter_limit: f32,
}

impl Default for StrokeOptions {
	fn default() -> Self {
		Self {
			line_cap: LineCap::Butt,
			line_join: LineJoin::Miter,
			line_width: 1.,
			miter_limit: 4.,
		}
	}
}

/// Why a [`PathBuilder`] could not build its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
	/// A point, length or factor of the path is infinite or not a number.
	NotFinite,
	/// The stroke is narrower than nothing, or its miter limit is less than 1.
	OutOfRange,
}

impl Display for PathError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::NotFinite => write!(f, "a number of the path is infinite or not a number"),
			Self::OutOfRange => write!(
				f,
				"the stroke is narrower than nothing or its miter limit is less than 1"
			),
		}
	}
}

impl Error for PathError {}

/// A [`Path`] builder.
///
/// The path is in the pixels of the canvas it is painted in, from its top left corner. Its
/// segments are kept as they are given: the host draws a curve or an arc as smoothly as the
/// screen needs, so there is no tolerance.
#[derive(Debug, Clone)]
pub struct PathBuilder {
	/// In the coordinates the transform is applied to.
	segments: Vec<Segment>,
	/// Where the next segment starts.
	current: Point<Pixels>,
	/// Where the open subpath started, which closing it goes back to.
	start: Point<Pixels>,
	/// Whether a subpath is open: a segment that is not a move adds to it, and one that comes
	/// when none is open starts one at the current point.
	open: bool,
	transform: Affine,
	/// [`PathStyle`] of the [`PathBuilder`].
	pub style: PathStyle,
	dash_array: Option<Vec<Pixels>>,
	dash_phase: Pixels,
	/// The fractions of the path's length that a stroke starts and ends at.
	trim: (f32, f32),
}

impl Default for PathBuilder {
	fn default() -> Self {
		Self {
			segments: Vec::new(),
			current: Point::default(),
			start: Point::default(),
			open: false,
			transform: Affine::IDENTITY,
			style: PathStyle::Fill(FillOptions::default()),
			dash_array: None,
			dash_phase: px(0.),
			trim: (0., 1.),
		}
	}
}

impl PathBuilder {
	/// Creates a new [`PathBuilder`] to build a Stroke path.
	#[must_use]
	pub fn stroke(width: Pixels) -> Self {
		Self {
			style: PathStyle::Stroke(StrokeOptions {
				line_width: width.into(),
				..StrokeOptions::default()
			}),
			..Self::default()
		}
	}

	/// Creates a new [`PathBuilder`] to build a Fill path, with the even-odd rule.
	#[must_use]
	pub fn fill() -> Self {
		Self::default()
	}

	/// Sets the style of the [`PathBuilder`].
	#[must_use]
	pub fn with_style(self, style: PathStyle) -> Self {
		Self { style, ..self }
	}

	/// Sets the dash array of the [`PathBuilder`]: lengths that are drawn and left out in turn,
	/// starting with one that is drawn. An odd number of them is repeated: 5, 3, 2 is 5, 3, 2, 5,
	/// 3, 2. A stroke with no lengths, a negative one or ones that add up to nothing is solid. Fills
	/// ignore it.
	///
	/// See [MDN](https://developer.mozilla.org/en-US/docs/Web/SVG/Reference/Attribute/stroke-dasharray).
	#[must_use]
	pub fn dash_array(mut self, dash_array: &[Pixels]) -> Self {
		let mut array = dash_array.to_vec();
		if dash_array.len() % 2 == 1 {
			array.extend_from_slice(dash_array);
		}
		self.dash_array = Some(array);
		self
	}

	/// Move the current point to the given point.
	pub fn move_to(&mut self, to: Point<Pixels>) {
		self.segments.push(Segment::MoveTo {
			x: to.x.into(),
			y: to.y.into(),
		});
		self.current = to;
		self.start = to;
		self.open = true;
	}

	/// Draw a straight line from the current point to the given point.
	pub fn line_to(&mut self, to: Point<Pixels>) {
		self.add(
			Segment::LineTo {
				x: to.x.into(),
				y: to.y.into(),
			},
			to,
		);
	}

	/// Draw a curve from the current point to the given point, using the given control point.
	pub fn curve_to(&mut self, to: Point<Pixels>, ctrl: Point<Pixels>) {
		self.add(
			Segment::QuadTo {
				control_x: ctrl.x.into(),
				control_y: ctrl.y.into(),
				x: to.x.into(),
				y: to.y.into(),
			},
			to,
		);
	}

	/// Adds a cubic Bézier to the [`Path`] given its two control points
	/// and its end point.
	pub fn cubic_bezier_to(
		&mut self, to: Point<Pixels>, control_a: Point<Pixels>, control_b: Point<Pixels>,
	) {
		self.add(
			Segment::CubicTo {
				control_a_x: control_a.x.into(),
				control_a_y: control_a.y.into(),
				control_b_x: control_b.x.into(),
				control_b_y: control_b.y.into(),
				x: to.x.into(),
				y: to.y.into(),
			},
			to,
		);
	}

	/// Adds an elliptical arc, as an SVG path's `A` command does: from the current point to
	/// `to`, along an ellipse with the radii `radii` that is turned `x_rotation` degrees
	/// clockwise, the larger of the two arcs that fit if `large_arc`, going clockwise if
	/// `sweep`.
	///
	/// The arc is four cubic Béziers, whatever its numbers, so that two paths built from the
	/// same calls have the same segments. Radii too small to reach `to` are scaled up until
	/// they do, and an arc with a radius of zero, or that ends where it starts, is a straight
	/// line.
	#[expect(
		clippy::fn_params_excessive_bools,
		reason = "GPUI's signature, whose flags are those of an SVG arc"
	)]
	pub fn arc_to(
		&mut self, radii: Point<Pixels>, x_rotation: Pixels, large_arc: bool, sweep: bool,
		to: Point<Pixels>,
	) {
		let flags = ArcFlags { large_arc, sweep };
		let quarters = arc::quarters(self.current, radii, x_rotation.into(), flags, to);
		for (index, [control_a, control_b, end]) in quarters.into_iter().enumerate() {
			let end = if index == 3 { to } else { end };
			self.cubic_bezier_to(end, control_a, control_b);
		}
	}

	/// Adds a polygon.
	pub fn add_polygon(&mut self, points: &[Point<Pixels>], closed: bool) {
		let Some((&first, rest)) = points.split_first() else {
			return;
		};
		self.move_to(first);
		for &point in rest {
			self.line_to(point);
		}
		if closed {
			self.close();
		}
	}

	/// Adds `bounds` with its corners rounded by `radii`, no rounder than half its shorter side.
	pub(crate) fn add_rounded_rect(&mut self, bounds: Bounds<Pixels>, radii: Corners<Pixels>) {
		/// How far along a quarter of a circle's tangents its controls are, in radiuses.
		const HANDLE: f32 = 0.552_284_8;
		let radii = radii.clamp_radii_for_quad_size(bounds.size);
		let (up, right, down, left) =
			(point(0., -1.), point(1., 0.), point(0., 1.), point(-1., 0.));
		let corners = [
			(bounds.origin, radii.top_left, down, right),
			(bounds.top_right(), radii.top_right, left, down),
			(bounds.bottom_right(), radii.bottom_right, up, left),
			(bounds.bottom_left(), radii.bottom_left, right, up),
		];
		for (index, (corner, radius, back, on)) in corners.into_iter().enumerate() {
			let radius = radius.max(px(0.));
			let past = |way: Point<f32>, length: Pixels| corner + way.map(|step| length * step);
			let start = past(back, radius);
			if index == 0 {
				self.move_to(start);
			} else {
				self.line_to(start);
			}
			let control = radius * (1. - HANDLE);
			self.cubic_bezier_to(past(on, radius), past(back, control), past(on, control));
		}
		self.close();
	}

	/// Close the current sub-path.
	pub fn close(&mut self) {
		if self.open {
			self.segments.push(Segment::Close);
			self.current = self.start;
			self.open = false;
		}
	}

	/// Applies a translation to the path, after the transforms given before it.
	pub fn translate(&mut self, to: Point<Pixels>) {
		self.transform = self.transform.then(Affine::translation(to));
	}

	/// Applies a scale to the path, after the transforms given before it.
	pub fn scale(&mut self, scale: f32) {
		self.transform = self.transform.then(Affine::scale(scale));
	}

	/// Applies a rotation to the path, after the transforms given before it.
	///
	/// The `angle` is in degrees, clockwise.
	pub fn rotate(&mut self, angle: f32) {
		self.transform = self.transform.then(Affine::rotation(angle));
	}

	/// Builds into a [`Path`].
	///
	/// # Errors
	///
	/// Fails if a point, length or factor of the path is infinite or not a number, or if a stroke
	/// is narrower than nothing or has a miter limit of less than 1.
	pub fn build(self) -> Result<Path, PathError> {
		let Self {
			mut segments,
			transform,
			style,
			dash_array,
			dash_phase,
			trim,
			..
		} = self;
		for segment in &mut segments {
			*segment = transform.segment(*segment);
		}
		if !segments.iter().all(is_finite) {
			return Err(PathError::NotFinite);
		}
		let bounds = bounds::covered(&segments);
		let (outline, bounds) = match style {
			PathStyle::Fill(options) => (Outline::Fill(options.fill_rule), bounds),
			PathStyle::Stroke(options) => {
				let (trim_start, trim_end) = trim;
				let numbers = [
					options.line_width,
					options.miter_limit,
					trim_start,
					trim_end,
					dash_phase.into(),
				];
				let dash_array = dash_array.unwrap_or_default();
				let dashes = dash_array.iter().map(|&dash| f32::from(dash));
				if !numbers
					.into_iter()
					.chain(dashes.clone())
					.all(f32::is_finite)
				{
					return Err(PathError::NotFinite);
				}
				if options.line_width < 0. || options.miter_limit < 1. {
					return Err(PathError::OutOfRange);
				}
				let mut dashes: Vec<f32> = dashes.collect();
				if dashes.iter().any(|&dash| dash < 0.) || dashes.iter().sum::<f32>() <= 0. {
					dashes.clear();
				}
				let stroke = wire::Stroke {
					width: options.line_width,
					cap: options.line_cap,
					join: options.line_join,
					miter_limit: options.miter_limit,
					trim_start: trim_start.clamp(0., 1.),
					trim_end: trim_end.clamp(0., 1.),
					dash_phase: dash_phase.into(),
				};
				let half_width = px(options.line_width / 2.);
				let bounds = bounds.dilate(half_width);
				(Outline::Stroke { stroke, dashes }, bounds)
			}
		};
		Ok(Path {
			segments,
			outline,
			bounds,
		})
	}

	/// Adds `segment`, which ends at `to`, to the open subpath, or to one it starts at the
	/// current point.
	fn add(&mut self, segment: Segment, to: Point<Pixels>) {
		if !self.open {
			self.move_to(self.current);
		}
		self.segments.push(segment);
		self.current = to;
	}
}

impl StrokeTrim for PathBuilder {
	fn trim(mut self, start: f32, end: f32) -> Self {
		self.trim = (start, end);
		self
	}
}

impl DashPhase for PathBuilder {
	fn dash_phase(mut self, phase: Pixels) -> Self {
		self.dash_phase = phase;
		self
	}
}

/// A path of lines and curves, filled or stroked, that [`Window::paint_path`](crate::Window)
/// paints. A [`PathBuilder`] builds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
	segments: Vec<Segment>,
	outline: Outline,
	/// What the path covers, which a brush that paints it spans.
	bounds: Bounds<Pixels>,
}

/// How a path's segments are drawn.
#[derive(Debug, Clone, PartialEq)]
enum Outline {
	Fill(FillRule),
	Stroke {
		stroke: wire::Stroke,
		dashes: Vec<f32>,
	},
}

impl Path {
	/// The inside of the path, by its fill rule, in a box `view_box` big, as an element is cut to
	/// it: nothing if that has no area.
	pub(crate) fn clip_shape(&self, view_box: Size<Pixels>) -> wire::OutlineBuf {
		let (width, height) = (f32::from(view_box.width), f32::from(view_box.height));
		if width > 0. && height > 0. {
			wire::OutlineBuf::new(width, height, self.clip_rule(), &self.segments)
		} else {
			wire::OutlineBuf::new(1., 1., self.clip_rule(), &[])
		}
	}

	/// Adds the command that clips what is drawn to the inside of the path, as
	/// [`clip_shape`](Self::clip_shape) has it, until the command that ends it.
	pub(crate) fn clip(&self, list: &mut DisplayListBuf) {
		list.clip_path(self.clip_rule(), &self.segments);
	}

	fn clip_rule(&self) -> FillRule {
		match self.outline {
			Outline::Fill(rule) => rule,
			Outline::Stroke { .. } => FillOptions::default().fill_rule,
		}
	}

	/// Adds the command that paints the path with `brush`, which spans its bounds unless it has a
	/// box of its own, and whose image is loaded from `source`, to `list`, unless a number of the
	/// brush is not finite or the path covers nothing: its bounds have no area, or it is a stroke
	/// with no width, which Android would draw a pixel wide.
	pub(crate) fn paint(self, brush: &Brush, source: &str, list: &mut DisplayListBuf) {
		let Size { width, height } = self.bounds.size;
		let no_width =
			matches!(&self.outline, Outline::Stroke { stroke, .. } if stroke.width <= 0.);
		if width <= px(0.) || height <= px(0.) || no_width {
			return;
		}
		let Some(brush) = brush.to_wire(source, Some(&self.bounds)) else {
			return;
		};
		match self.outline {
			Outline::Fill(rule) => list.fill(rule, brush, &self.segments),
			Outline::Stroke { stroke, dashes } => {
				list.stroke(&stroke, &dashes, brush, &self.segments);
			}
		}
	}
}

fn is_finite(segment: &Segment) -> bool {
	points(*segment)
		.iter()
		.flatten()
		.all(|(x, y)| x.is_finite() && y.is_finite())
}

fn points(segment: Segment) -> [Option<(f32, f32)>; 3] {
	match segment {
		Segment::MoveTo { x, y } | Segment::LineTo { x, y } => [None, None, Some((x, y))],
		Segment::QuadTo {
			control_x,
			control_y,
			x,
			y,
		} => [None, Some((control_x, control_y)), Some((x, y))],
		Segment::CubicTo {
			control_a_x,
			control_a_y,
			control_b_x,
			control_b_y,
			x,
			y,
		} => [
			Some((control_a_x, control_a_y)),
			Some((control_b_x, control_b_y)),
			Some((x, y)),
		],
		Segment::Close => [None; 3],
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{point, size};

	fn ends(builder: PathBuilder) -> Vec<(f32, f32)> {
		let path = builder.build().unwrap();
		let ends = path
			.segments
			.iter()
			.filter_map(|&segment| points(segment)[2]);
		ends.map(|(x, y)| ((x * 1000.).round() / 1000., (y * 1000.).round() / 1000.))
			.collect()
	}

	#[test]
	fn a_transform_given_later_applies_after_those_given_before() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(1.), px(0.)));
		builder.translate(point(px(10.), px(0.)));
		builder.rotate(90.);
		builder.scale(2.);
		// (1, 0) moves to (11, 0), turns clockwise to (0, 11) and doubles to (0, 22).
		assert_eq!(ends(builder), [(0., 22.)]);
	}

	#[test]
	fn a_half_circle_arc_ends_where_it_is_asked_to_through_the_far_side() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(0.), px(0.)));
		builder.arc_to(
			point(px(10.), px(10.)),
			px(0.),
			false,
			true,
			point(px(20.), px(0.)),
		);
		// Clockwise from the left of the circle around (10, 0) is up through its top.
		assert_eq!(ends(builder), [
			(0., 0.),
			(2.929, -7.071),
			(10., -10.),
			(17.071, -7.071),
			(20., 0.)
		]);
	}

	#[test]
	fn a_curve_covers_where_it_bulges_past_its_ends() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(0.), px(0.)));
		builder.curve_to(point(px(20.), px(0.)), point(px(10.), px(20.)));
		let path = builder.build().unwrap();
		assert_eq!(
			path.bounds,
			Bounds::new(point(px(0.), px(0.)), size(px(20.), px(10.)))
		);
	}

	#[test]
	fn a_stroke_covers_half_its_width_past_its_line() {
		let mut builder = PathBuilder::stroke(px(4.));
		builder.move_to(point(px(0.), px(0.)));
		builder.line_to(point(px(10.), px(0.)));
		let path = builder.build().unwrap();
		assert_eq!(
			path.bounds,
			Bounds::new(point(px(-2.), px(-2.)), size(px(14.), px(4.)))
		);
	}

	#[test]
	fn a_number_that_is_not_finite_fails_the_build() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(f32::NAN), px(0.)));
		assert_eq!(builder.build(), Err(PathError::NotFinite));
	}

	fn round(number: f32) -> f32 {
		(number * 1000.).round() / 1000.
	}

	fn stroke(builder: PathBuilder) -> (wire::Stroke, Vec<f32>) {
		match builder.build().unwrap().outline {
			Outline::Stroke { stroke, dashes } => (stroke, dashes),
			Outline::Fill(_) => panic!("the builder strokes"),
		}
	}

	#[test]
	fn a_stroke_narrower_than_nothing_or_with_a_miter_limit_under_1_fails_the_build() {
		let built = |options: StrokeOptions| {
			let mut builder = PathBuilder::fill().with_style(PathStyle::Stroke(options));
			builder.line_to(point(px(1.), px(0.)));
			builder.build().map(|_| ())
		};
		let narrow = StrokeOptions {
			line_width: -1.,
			..StrokeOptions::default()
		};
		assert_eq!(built(narrow), Err(PathError::OutOfRange));
		let limited = |miter_limit| StrokeOptions {
			miter_limit,
			..StrokeOptions::default()
		};
		assert_eq!(built(limited(0.5)), Err(PathError::OutOfRange));
		assert_eq!(built(limited(1.)), Ok(()));
	}

	#[test]
	fn a_dash_array_with_a_negative_length_or_no_length_is_solid() {
		let dashes = |lengths: &[f32]| {
			let lengths: Vec<Pixels> = lengths.iter().map(|&length| px(length)).collect();
			let mut builder = PathBuilder::stroke(px(1.)).dash_array(&lengths);
			builder.line_to(point(px(10.), px(0.)));
			stroke(builder).1
		};
		assert_eq!(dashes(&[5., -1.]), Vec::<f32>::new());
		assert_eq!(dashes(&[0., 0.]), Vec::<f32>::new());
		assert_eq!(dashes(&[5., 1.]), [5., 1.]);
	}

	#[test]
	fn a_trim_past_either_end_of_the_path_is_cut_to_it() {
		let mut builder = PathBuilder::stroke(px(1.)).trim(-0.5, 1.5);
		builder.line_to(point(px(10.), px(0.)));
		let (trimmed, _) = stroke(builder);
		assert_eq!((trimmed.trim_start, trimmed.trim_end), (0., 1.));
	}

	#[test]
	fn a_segment_with_no_subpath_open_starts_one_where_the_last_ended() {
		let mut builder = PathBuilder::fill();
		builder.line_to(point(px(5.), px(0.)));
		builder.move_to(point(px(1.), px(1.)));
		builder.line_to(point(px(9.), px(1.)));
		builder.close();
		builder.line_to(point(px(9.), px(9.)));
		assert_eq!(builder.build().unwrap().segments, [
			Segment::MoveTo { x: 0., y: 0. },
			Segment::LineTo { x: 5., y: 0. },
			Segment::MoveTo { x: 1., y: 1. },
			Segment::LineTo { x: 9., y: 1. },
			Segment::Close,
			Segment::MoveTo { x: 1., y: 1. },
			Segment::LineTo { x: 9., y: 9. },
		]);
	}

	#[test]
	fn a_translation_given_after_a_rotation_moves_the_rotated_path() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(1.), px(0.)));
		builder.rotate(90.);
		builder.translate(point(px(10.), px(0.)));
		// (1, 0) turns clockwise to (0, 1) and moves to (10, 1).
		assert_eq!(ends(builder), [(10., 1.)]);
	}

	#[test]
	fn radii_too_small_to_reach_the_end_are_scaled_up_until_they_do() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(0.), px(0.)));
		builder.arc_to(
			point(px(5.), px(5.)),
			px(0.),
			false,
			true,
			point(px(20.), px(0.)),
		);
		assert_eq!(ends(builder), [
			(0., 0.),
			(2.929, -7.071),
			(10., -10.),
			(17.071, -7.071),
			(20., 0.)
		]);
	}

	#[test]
	fn each_of_the_four_arcs_between_two_points_turns_as_its_flags_say() {
		// Halfway along it, of a circle of radius 10 from (0, 0) to (10, 10).
		let halfway = |large_arc, sweep| {
			let mut builder = PathBuilder::fill();
			builder.move_to(point(px(0.), px(0.)));
			builder.arc_to(
				point(px(10.), px(10.)),
				px(0.),
				large_arc,
				sweep,
				point(px(10.), px(10.)),
			);
			ends(builder)[2]
		};
		assert_eq!(halfway(false, true), (7.071, 2.929));
		assert_eq!(halfway(false, false), (2.929, 7.071));
		assert_eq!(halfway(true, true), (17.071, -7.071));
		assert_eq!(halfway(true, false), (-7.071, 17.071));
	}

	#[test]
	fn each_quarter_of_an_arc_leaves_its_start_along_the_circle() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(0.), px(0.)));
		builder.arc_to(
			point(px(10.), px(10.)),
			px(0.),
			false,
			true,
			point(px(20.), px(0.)),
		);
		let path = builder.build().unwrap();
		let Segment::CubicTo {
			control_a_x,
			control_a_y,
			..
		} = path.segments[1]
		else {
			panic!("an arc is cubic Béziers");
		};
		// A quarter of a half circle turns 45 degrees, so its handles are 4/3 tan(45/4 degrees)
		// of the radius long, and the first goes straight up from the left of the circle.
		assert_eq!((round(control_a_x), round(control_a_y)), (0., -2.652));
	}

	#[test]
	fn a_cubic_covers_where_it_bulges_past_its_ends() {
		let mut builder = PathBuilder::fill();
		builder.move_to(point(px(0.), px(0.)));
		builder.cubic_bezier_to(
			point(px(20.), px(0.)),
			point(px(0.), px(20.)),
			point(px(20.), px(20.)),
		);
		let path = builder.build().unwrap();
		assert_eq!(
			path.bounds,
			Bounds::new(point(px(0.), px(0.)), size(px(20.), px(15.)))
		);
	}
}
