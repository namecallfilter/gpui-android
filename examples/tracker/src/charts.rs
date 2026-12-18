use std::iter;

use gpui::android::{
	CubicBezier, DrawingStops, DrivenValue, StrokeTrim, TextDrawing, WindowExt, driven_canvas,
};
use gpui::{
	App, Bounds, Canvas, ContentMask, Corners, Entity, FontWeight, Hsla, LineCap, Path,
	PathBuilder, PathStyle, Pixels, Point, SharedString, StrokeOptions, TextAlign, TextStyle,
	Window, canvas, fill, linear_color_stop, linear_gradient, point, px, size,
};

use crate::metric::Metric;

/// The room left of the trend's plot, for the labels of its y axis.
pub const PLOT_LEFT: f32 = 44.;

/// The room right of the trend's plot, for half of the last label under it.
pub const PLOT_RIGHT: f32 = 20.;

const PLOT_TOP: f32 = 40.;
const PLOT_BOTTOM: f32 = 28.;
const LABEL_SIZE: f32 = 11.;

// Approximate character width per sp; canvas has no text measurement API.
const CHARACTER_WIDTH: f32 = 0.62;

const RING_WIDTH: f32 = 13.;
const RING_GAP: f32 = 4.;
const SEGMENT_GAP: f32 = 4.;

/// The colors that the charts are drawn in.
#[derive(Debug, Clone, Copy)]
pub struct ChartColors {
	pub accent: Hsla,
	/// The color of the grid's lines.
	pub grid: Hsla,
	/// The color of the labels of the axes.
	pub label: Hsla,
	/// The color of what the chart is drawn on.
	pub surface: Hsla,
	pub callout: Hsla,
	pub on_callout: Hsla,
}

/// The trend of a metric over a period, with a callout over the point the user scrubbed to.
#[derive(Debug)]
pub struct Trend {
	pub metric: Metric,
	/// Its points, from the first to the last of the period, two or more.
	pub points: Vec<f32>,
	/// The labels under the x axis, each with the point that it is under.
	pub labels: Vec<(usize, SharedString)>,
	/// The point that the user scrubbed to.
	pub selected: usize,
	/// What the callout over the selected point says.
	pub callout: SharedString,
	pub colors: ChartColors,
}

impl Trend {
	/// A canvas that draws the trend, as wide and tall as its style makes it.
	pub fn canvas(self) -> Canvas<()> {
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| self.paint(bounds, window),
		)
	}

	fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
		let plot = Bounds::from_corners(
			point(bounds.left() + px(PLOT_LEFT), bounds.top() + px(PLOT_TOP)),
			point(
				bounds.right() - px(PLOT_RIGHT),
				bounds.bottom() - px(PLOT_BOTTOM),
			),
		);
		if plot.size.width <= px(0.) || plot.size.height <= px(0.) {
			return;
		}
		let colors = self.colors;
		let highest = self.points.iter().copied().fold(0., f32::max);
		let step = nice_step(highest * 1.05 / 2.);
		let y_of = |value: f32| plot.bottom() - plot.size.height * (value / (2. * step));

		for tick in 0..=2_u8 {
			let value = step * f32::from(tick);
			let y = y_of(value);
			let mut line = if tick == 0 {
				PathBuilder::stroke(px(1.))
			} else {
				PathBuilder::stroke(px(1.)).dash_array(&[px(3.), px(4.)])
			};
			line.move_to(point(plot.left(), y));
			line.line_to(point(plot.right(), y));
			window.paint_path(built(line), colors.grid);
			let label = Bounds::new(
				point(bounds.left(), y - px(8.)),
				size(px(PLOT_LEFT - 10.), px(16.)),
			);
			let style = label_style(colors.label, TextAlign::Right, FontWeight::NORMAL);
			window.paint_text(label, self.metric.axis(value), &style);
		}

		let last = self.points.len() - 1;
		let positions: Vec<Point<Pixels>> = self
			.points
			.iter()
			.enumerate()
			.map(|(index, &value)| {
				let x = plot.left() + plot.size.width * (small(index) / small(last));
				point(x, y_of(value))
			})
			.collect();
		let tangents = tangents(&positions);
		let selected = positions[self.selected.min(last)];

		// The part up to the selected point is drawn strong and the part after it faint, each cut
		// from the same paths so that the gradient runs the same under both.
		let before = Bounds::from_corners(bounds.origin, point(selected.x, bounds.bottom()));
		let after = Bounds::from_corners(point(selected.x, bounds.top()), bounds.bottom_right());
		for (part, strength) in [(before, 1.), (after, 0.4)] {
			window.with_content_mask(Some(ContentMask { bounds: part }), |window| {
				let gradient = linear_gradient(
					180.,
					linear_color_stop(colors.accent.opacity(0.34 * strength), 0.),
					linear_color_stop(colors.accent.opacity(0.), 1.),
				);
				window.paint_path(area(&positions, &tangents, plot.bottom()), gradient);
				window.paint_path(line(&positions, &tangents), colors.accent.opacity(strength));
			});
		}

		let mut guide = PathBuilder::stroke(px(1.5)).dash_array(&[px(4.), px(4.)]);
		guide.move_to(point(selected.x, plot.top() - px(6.)));
		guide.line_to(point(selected.x, plot.bottom()));
		window.paint_path(built(guide), colors.label.opacity(0.6));
		let mut dot = PathBuilder::fill();
		circle(&mut dot, selected, px(7.));
		window.paint_path(built(dot), colors.surface);
		let mut ring = PathBuilder::stroke(px(3.));
		circle(&mut ring, selected, px(7.));
		window.paint_path(built(ring), colors.accent);

		self.paint_callout(bounds, selected.x, plot.top(), window);

		for (index, label) in &self.labels {
			let x = positions[*index].x;
			let (color, weight) = if *index == self.selected {
				(colors.accent, FontWeight::BOLD)
			} else {
				(colors.label, FontWeight::NORMAL)
			};
			let at = Bounds::new(point(x, plot.bottom() + px(8.)), size(px(0.), px(16.)));
			window.paint_text(
				at,
				label.clone(),
				&label_style(color, TextAlign::Center, weight),
			);
		}
	}

	fn paint_callout(&self, bounds: Bounds<Pixels>, x: Pixels, top: Pixels, window: &mut Window) {
		let text_size = 12.;
		let characters = small(self.callout.chars().count());
		let width = px(characters * text_size * CHARACTER_WIDTH * window.font_scale() + 24.);
		let height = px(26.);
		let left = (x - width / 2.)
			.max(bounds.left())
			.min(bounds.right() - width);
		let pill = Bounds::new(point(left, top - px(10.) - height), size(width, height));
		window.paint_quad(fill(pill, self.colors.callout).corner_radii(Corners::all(height / 2.)));
		let style = TextStyle {
			font_size: px(text_size).into(),
			..label_style(self.colors.on_callout, TextAlign::Center, FontWeight::BOLD)
		};
		window.paint_text(pill, self.callout.clone(), &style);
	}
}

/// The rings of how near each metric is to its goal, around a score, which sweep from nothing to
/// where they are as `reveal` moves from `sweep - 1` to `sweep`.
#[derive(Debug)]
pub struct Rings {
	/// How far round each ring goes, from 0 to 1, from the outermost in.
	pub progress: [f32; 3],
	pub colors: [Hsla; 3],
	pub score: SharedString,
	pub text: Hsla,
	pub muted: Hsla,
}

impl Rings {
	/// A canvas that draws the rings as large as fit in it, in its middle.
	pub fn canvas(self, reveal: &Entity<DrivenValue>, sweep: f32) -> Canvas<f32> {
		driven_canvas(
			reveal,
			move |_| DrawingStops::new((sweep - 1., 0.), (sweep, 1.), CubicBezier::LINEAR),
			|_, end, _: &mut Window, _: &mut App| *end.stop,
			move |bounds, shown, window, _| self.paint(bounds, shown, window),
		)
	}

	fn paint(&self, bounds: Bounds<Pixels>, shown: f32, window: &mut Window) {
		let side = bounds.size.width.min(bounds.size.height);
		let center = bounds.center();
		for (index, (progress, color)) in iter::zip(self.progress, self.colors).enumerate() {
			let radius = side / 2. - px(RING_WIDTH / 2. + (RING_WIDTH + RING_GAP) * small(index));
			window.paint_path(ring(center, radius, 1.), color.opacity(0.18));
			window.paint_path(ring(center, radius, progress.clamp(0., 1.) * shown), color);
		}
		let number = TextStyle {
			color: self.text,
			font_size: px(22.).into(),
			font_weight: FontWeight::BOLD,
			text_align: TextAlign::Center,
			..TextStyle::default()
		};
		let at = |dy: f32| Bounds::new(point(center.x, center.y + px(dy)), size(px(0.), px(0.)));
		window.paint_text(at(-6.), self.score.clone(), &number);
		let caption = label_style(self.muted, TextAlign::Center, FontWeight::MEDIUM);
		window.paint_text(at(14.), "score", &caption);
	}
}

/// A bar split into a segment for each of `shares`, as wide as its share of the bar.
#[derive(Debug)]
pub struct Segments {
	/// The shares, which add up to 1 or are all 0.
	pub shares: Vec<f32>,
	pub colors: Vec<Hsla>,
	/// The color of the bar while every share is 0.
	pub empty: Hsla,
}

impl Segments {
	pub fn canvas(self) -> Canvas<()> {
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| self.paint(bounds, window),
		)
	}

	fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
		let full = bounds.size.height / 2.;
		let shown: Vec<usize> = (0..self.shares.len())
			.filter(|&index| self.shares[index] > 0.)
			.collect();
		let (Some(&first), Some(&last)) = (shown.first(), shown.last()) else {
			window.paint_quad(fill(bounds, self.empty).corner_radii(Corners::all(full)));
			return;
		};
		let room = bounds.size.width - px(SEGMENT_GAP) * small(shown.len() - 1);
		let inner = px(4.);
		let mut left = bounds.left();
		// Emit a quad per share (even when zero) so Animated::Drawing interpolates matching categories.
		for (index, (&share, &color)) in iter::zip(&self.shares, &self.colors).enumerate() {
			let width = room * share;
			let start = if index == first { full } else { inner };
			let end = if index == last { full } else { inner };
			let segment = Bounds::new(point(left, bounds.top()), size(width, bounds.size.height));
			window.paint_quad(fill(segment, color).corner_radii(Corners {
				top_left: start,
				bottom_left: start,
				top_right: end,
				bottom_right: end,
			}));
			left += width;
			if share > 0. && index != last {
				left += px(SEGMENT_GAP);
			}
		}
	}
}

fn label_style(color: Hsla, align: TextAlign, weight: FontWeight) -> TextStyle {
	TextStyle {
		color,
		font_size: px(LABEL_SIZE).into(),
		font_weight: weight,
		text_align: align,
		..TextStyle::default()
	}
}

fn nice_step(least: f32) -> f32 {
	let least = least.max(1.);
	let mut power = 1.;
	while power * 10. <= least {
		power *= 10.;
	}
	[1., 2., 5., 10.]
		.into_iter()
		.map(|times| times * power)
		.find(|&step| step >= least)
		.expect("ten times the power is above the least step")
}

// Monotone cubic tangents (Fritsch-Carlson) so the curve does not overshoot peaks or dip below zero.
fn tangents(points: &[Point<Pixels>]) -> Vec<f32> {
	let slopes: Vec<f32> = points
		.windows(2)
		.map(|pair| f32::from(pair[1].y - pair[0].y) / f32::from(pair[1].x - pair[0].x))
		.collect();
	let (Some(&first), Some(&last)) = (slopes.first(), slopes.last()) else {
		return vec![0.; points.len()];
	};
	let mut tangents = Vec::with_capacity(points.len());
	tangents.push(first);
	tangents.extend(slopes.windows(2).map(|pair| {
		if pair[0] * pair[1] <= 0. {
			0.
		} else {
			f32::midpoint(pair[0], pair[1])
		}
	}));
	tangents.push(last);
	for (index, &slope) in slopes.iter().enumerate() {
		if slope.abs() < f32::EPSILON {
			tangents[index] = 0.;
			tangents[index + 1] = 0.;
			continue;
		}
		let (before, after) = (tangents[index] / slope, tangents[index + 1] / slope);
		let length = before.hypot(after);
		if length > 3. {
			tangents[index] = 3. * before / length * slope;
			tangents[index + 1] = 3. * after / length * slope;
		}
	}
	tangents
}

fn add_curve(builder: &mut PathBuilder, points: &[Point<Pixels>], tangents: &[f32]) {
	for (index, pair) in points.windows(2).enumerate() {
		let (from, to) = (pair[0], pair[1]);
		let third = (to.x - from.x) / 3.;
		builder.cubic_bezier_to(
			to,
			point(from.x + third, from.y + third * tangents[index]),
			point(to.x - third, to.y - third * tangents[index + 1]),
		);
	}
}

fn line(points: &[Point<Pixels>], tangents: &[f32]) -> Path {
	let options = StrokeOptions {
		line_width: 3.,
		line_cap: LineCap::Round,
		..StrokeOptions::default()
	};
	let mut line = PathBuilder::fill().with_style(PathStyle::Stroke(options));
	line.move_to(points[0]);
	add_curve(&mut line, points, tangents);
	built(line)
}

fn area(points: &[Point<Pixels>], tangents: &[f32], bottom: Pixels) -> Path {
	let (first, last) = (points[0], points[points.len() - 1]);
	let mut area = PathBuilder::fill();
	area.move_to(point(first.x, bottom));
	area.line_to(first);
	add_curve(&mut area, points, tangents);
	area.line_to(point(last.x, bottom));
	area.close();
	built(area)
}

fn ring(center: Point<Pixels>, radius: Pixels, shown: f32) -> Path {
	let options = StrokeOptions {
		line_width: RING_WIDTH,
		line_cap: LineCap::Round,
		..StrokeOptions::default()
	};
	let mut ring = PathBuilder::fill()
		.with_style(PathStyle::Stroke(options))
		.trim(0., shown);
	let (top, bottom) = (
		point(center.x, center.y - radius),
		point(center.x, center.y + radius),
	);
	let radii = point(radius, radius);
	ring.move_to(top);
	ring.arc_to(radii, px(0.), false, true, bottom);
	ring.arc_to(radii, px(0.), false, true, top);
	built(ring)
}

fn circle(builder: &mut PathBuilder, center: Point<Pixels>, radius: Pixels) {
	let (top, bottom) = (
		point(center.x, center.y - radius),
		point(center.x, center.y + radius),
	);
	let radii = point(radius, radius);
	builder.move_to(top);
	builder.arc_to(radii, px(0.), false, true, bottom);
	builder.arc_to(radii, px(0.), false, true, top);
	builder.close();
}

fn built(builder: PathBuilder) -> Path {
	builder
		.build()
		.expect("the charts' paths are of finite numbers")
}

/// `count`, a count of points, rings or characters, as an `f32`.
pub fn small(count: usize) -> f32 {
	f32::from(u16::try_from(count).expect("a chart counts fewer than 65,536 of anything"))
}
