use gpui_android_wire as wire;
use serde::Serialize;

use super::host_view;
use crate::node_props::{dp, gradient, object_fit, rgba, times_size};
use crate::{
	Background, Bounds, Corners, FontStyle, Hsla, ImageSource, LinearColorStop, ObjectFit, Path,
	Pixels, Point, Rgba, SharedString, Size, TextAlign, TextStyle, Window, point, px, size,
};

/// What this engine adds to [`Window`](crate::Window) for drawing in a
/// [`canvas`](crate::canvas): drawing in other coordinates, as a group.
pub trait TransformedDrawing {
	/// Invoke the given function with what it paints drawn in the coordinates `transform` makes
	/// of those around it: a point is scaled about their origin, then rotated about it, then
	/// translated. Transforms inside it apply first, and a content mask inside it is in its
	/// coordinates.
	///
	/// Every number of the transform is in the display list the canvas sends, so a list that
	/// differs from another only in these numbers has the same commands.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn with_transform<R>(&mut self, transform: Transform, f: impl FnOnce(&mut Self) -> R) -> R;
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): what a
/// closure paints, cut to the inside of a path.
pub trait ClippedDrawing {
	/// Invoke the given function with what it paints cut to the inside of `path`, by its fill
	/// rule, inside any clip around it, in the coordinates the function paints in. A stroked path
	/// cuts to the inside of its outline by the even-odd rule: its width and dashes do not count.
	///
	/// Every number of the path is in the display list the canvas sends, so a list that differs
	/// from another only in these numbers has the same commands.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn with_clip_path<R>(&mut self, path: &Path, f: impl FnOnce(&mut Self) -> R) -> R;
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): what a
/// closure paints, drawn as one picture.
pub trait LayeredDrawing {
	/// Invoke the given function with what it paints drawn on a layer of its own, which is then
	/// drawn as `layer` says: faded and filtered as one picture, so what the function paints over
	/// itself does not show through where it overlaps.
	///
	/// The opacity and every number of the color filter are in the display list the canvas
	/// sends, so a list that differs from another only in these numbers has the same commands.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn with_layer<R>(&mut self, layer: Layer, f: impl FnOnce(&mut Self) -> R) -> R;
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): a path painted
/// with a gradient through any number of colors.
pub trait GradientDrawing {
	/// Paint `path` with `gradient`, over what was painted before it, as
	/// [`paint_path`](Window::paint_path) paints it with a gradient background: the gradient spans
	/// the bounds of the path. A gradient with a number that is not finite paints nothing.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn paint_path_gradient(&mut self, path: Path, gradient: &Gradient);
}

impl ClippedDrawing for Window {
	fn with_clip_path<R>(&mut self, path: &Path, f: impl FnOnce(&mut Self) -> R) -> R {
		path.clip(self.drawing());
		let result = f(self);
		self.drawing().end();
		result
	}
}

impl LayeredDrawing for Window {
	fn with_layer<R>(&mut self, layer: Layer, f: impl FnOnce(&mut Self) -> R) -> R {
		let matrix = layer.color_filter.map(|filter| filter.matrix);
		self.drawing().layer(layer.opacity, matrix.as_ref());
		let result = f(self);
		self.drawing().end();
		result
	}
}

impl GradientDrawing for Window {
	fn paint_path_gradient(&mut self, path: Path, gradient: &Gradient) {
		path.paint_gradient(gradient, self.drawing());
	}
}

/// How [`LayeredDrawing::with_layer`] draws a layer over what is under it. The default draws it as
/// it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
	/// From 0, where the layer is not seen, to 1, where it is drawn as it is. The host holds it to
	/// that range.
	pub opacity: f32,
	/// What each color of the layer is changed to, before it is faded.
	pub color_filter: Option<ColorFilter>,
}

impl Default for Layer {
	fn default() -> Self {
		Self {
			opacity: 1.,
			color_filter: None,
		}
	}
}

/// A change of each color that a [`Layer`] draws, as Android's `ColorMatrix` makes it: a 4 by 5
/// matrix, row by row, that a color's red, green, blue and alpha, each from 0 to 255, and 1 are
/// multiplied by to get its new red, green, blue and alpha, each held to that range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorFilter {
	matrix: [f32; 20],
}

impl ColorFilter {
	/// The change that `matrix` makes, row by row: the last number of a row is added to it, from 0
	/// to 255.
	#[must_use]
	pub const fn matrix(matrix: [f32; 20]) -> Self {
		Self { matrix }
	}

	/// Each color changed to `color`, at its alpha times that of `color`: what is drawn keeps its
	/// shape and its opacity and takes `color` in place of its colors, as a tinted icon does.
	#[must_use]
	pub fn tint(color: impl Into<Hsla>) -> Self {
		let Rgba { r, g, b, a } = color.into().to_rgb();
		let (r, g, b) = (r * 255., g * 255., b * 255.);
		#[rustfmt::skip]
		let matrix = [
			0., 0., 0., 0., r,
			0., 0., 0., 0., g,
			0., 0., 0., 0., b,
			0., 0., 0., a, 0.,
		];
		Self { matrix }
	}
}

/// A gradient through any number of colors, where a [`Background`] goes through two, which
/// [`GradientDrawing::paint_path_gradient`] paints a path with. It is mixed in sRGB whatever color
/// space it is given.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
	shape: GradientShape,
	stops: wire::ColorStopsBuf,
}

/// Where a [`Gradient`] goes, in the box it fills.
#[derive(Debug, Clone, Copy, PartialEq)]
enum GradientShape {
	/// `from` and `to` are where the ends of the line its stops are along are, as fractions of the
	/// way along the span it is placed across: Android holds each stop from 0 to 1 along the line,
	/// and GPUI places one wherever its percentage is.
	Linear {
		angle: f32,
		from: f32,
		to: f32,
	},
	Radial {
		center: Point<f32>,
		radius: f32,
	},
}

impl Gradient {
	/// A gradient along a line at `angle`, as [`linear_gradient`](crate::linear_gradient) is: in
	/// degrees as in CSS, where 0 is up and it turns clockwise. It goes through `stops`, whose
	/// percentages are fractions of the way from its start, at 0, to its end, at 1, or before or
	/// past them, and has the nearer end stop's color before the first and past the last. A stop
	/// before the one before it is where that one is.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn linear(angle: f32, stops: impl IntoIterator<Item = LinearColorStop>) -> Self {
		let stops: Vec<wire::ColorStop> = stops.into_iter().map(color_stop).collect();
		Self::along(angle, &stops)
	}

	/// A gradient out from `center` in a circle, as [`radial_gradient`] is: `center` is in
	/// fractions of the width and the height of the box it fills, `radius` is a fraction of the
	/// box's shorter side, and a stop's percentage is how far out from the center it is, where 1 is
	/// at the radius, held from 0 to 1. A stop before the one before it is where that one is.
	///
	/// # Panics
	///
	/// Panics if there are fewer than two stops.
	#[must_use]
	pub fn radial(
		center: Point<f32>, radius: f32, stops: impl IntoIterator<Item = LinearColorStop>,
	) -> Self {
		Self::new(
			GradientShape::Radial { center, radius },
			stops.into_iter().map(color_stop),
		)
	}

	/// The gradient that `background` is, or `None` if it is not one or fills nothing.
	pub(crate) fn of(background: &Background) -> Option<Self> {
		let gradient = gradient(background)?;
		let stops = [
			wire::ColorStop {
				at: gradient.start,
				color: gradient.start_color,
			},
			wire::ColorStop {
				at: gradient.end,
				color: gradient.end_color,
			},
		];
		Some(match gradient.kind {
			wire::GradientKind::Linear => Self::along(gradient.angle, &stops),
			wire::GradientKind::Radial => {
				let center = point(gradient.center_x, gradient.center_y);
				let shape = GradientShape::Radial {
					center,
					radius: gradient.radius,
				};
				Self::new(shape, stops)
			}
		})
	}

	/// What paints in `bounds` with the gradient, or `None` if a number of it is not finite.
	///
	/// A linear gradient is placed in `bounds` as GPUI's shaders place it: its angle is turned as
	/// the bounds are stretched from a square, and it spans the bounds along whichever of their
	/// sides that direction is closer to.
	pub(crate) fn paint(&self, bounds: &Bounds<Pixels>) -> Option<wire::Paint<'_>> {
		let stops = self.stops.as_records();
		let finite = match self.shape {
			GradientShape::Linear { angle, from, to } => {
				[angle, from, to].into_iter().all(f32::is_finite)
			}
			GradientShape::Radial { center, radius } => {
				[center.x, center.y, radius].into_iter().all(f32::is_finite)
			}
		};
		if !finite || !stops.iter().all(|stop| stop.at.is_finite()) {
			return None;
		}
		let Bounds { origin, size } = *bounds;
		let (left, top) = (f32::from(origin.x), f32::from(origin.y));
		let (width, height) = (f32::from(size.width), f32::from(size.height));
		Some(match self.shape {
			GradientShape::Linear { angle, from, to } => {
				// GPUI's angles are CSS's: 0 points up and they turn clockwise.
				let angle = (angle % 360. - 90.).to_radians();
				let (mut x, mut y) = (angle.cos(), angle.sin());
				if width > height {
					y *= height / width;
				} else if height > 0. {
					x *= width / height;
				}
				let span = if x.abs() > y.abs() { width } else { height };
				let length = x.hypot(y);
				let (x, y) = (x / length * span, y / length * span);
				let start_x = left + (width - x) / 2.;
				let start_y = top + (height - y) / 2.;
				let line = wire::LinearGradient {
					start_x: start_x + x * from,
					start_y: start_y + y * from,
					end_x: start_x + x * to,
					end_y: start_y + y * to,
				};
				wire::Paint::LinearGradient { line, stops }
			}
			GradientShape::Radial { center, radius } => {
				let circle = wire::RadialGradient {
					center_x: left + width * center.x,
					center_y: top + height * center.y,
					radius: width.min(height) * radius,
				};
				wire::Paint::RadialGradient { circle, stops }
			}
		})
	}

	/// A linear gradient whose line ends at its first and last stops where they are off its span,
	/// so that every stop is from 0 to 1 along it.
	fn along(angle: f32, stops: &[wire::ColorStop]) -> Self {
		let from = stops.iter().map(|stop| stop.at).fold(0., f32::min);
		let to = stops.iter().map(|stop| stop.at).fold(1., f32::max);
		let stops = stops.iter().map(|stop| wire::ColorStop {
			at: (stop.at - from) / (to - from),
			color: stop.color,
		});
		Self::new(GradientShape::Linear { angle, from, to }, stops)
	}

	fn new(shape: GradientShape, stops: impl IntoIterator<Item = wire::ColorStop>) -> Self {
		let mut sent = wire::ColorStopsBuf::default();
		for stop in stops {
			sent.push(&stop);
		}
		let count = sent.as_records().iter().len();
		assert!(count >= 2, "a gradient has at least two stops, not {count}");
		Self { shape, stops: sent }
	}
}

fn color_stop(stop: LinearColorStop) -> wire::ColorStop {
	wire::ColorStop {
		at: stop.percentage,
		color: rgba(stop.color),
	}
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): a line of
/// text that the host lays out, which needs no measuring, where GPUI's `shape_line` would.
pub trait TextDrawing {
	/// Paint `text` on one line in the vertical middle of `bounds`, with the middle of the font's
	/// height there, and against the side of `bounds` that the style's `text_align` gives, or in
	/// the middle of them. `bounds` places the line and does not cut it: a line wider than them
	/// goes past them, and one in bounds of no size is placed at that point.
	///
	/// The line has the style's color, font family, size, weight, italic, letter spacing,
	/// underline and strikethrough. Its size is in sp, as an element's text is, so it follows the
	/// system font scale where what is drawn around it does not.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures, and in a debug build if `text` has a line break, as
	/// GPUI's `shape_line` does.
	fn paint_text(
		&mut self, bounds: Bounds<Pixels>, text: impl Into<SharedString>, style: &TextStyle,
	);
}

impl TextDrawing for Window {
	fn paint_text(
		&mut self, bounds: Bounds<Pixels>, text: impl Into<SharedString>, style: &TextStyle,
	) {
		let text = text.into();
		debug_assert!(!text.contains('\n'), "a canvas draws text on one line");
		let (x, anchor) = match style.text_align {
			TextAlign::Left => (bounds.left(), 0.),
			TextAlign::Center => (bounds.center().x, 0.5),
			TextAlign::Right => (bounds.right(), 1.),
		};
		let size = dp(style.font_size);
		let line = wire::TextLine {
			x: x.into(),
			y: bounds.center().y.into(),
			anchor,
			size,
			weight: style.font_weight.0,
			letter_spacing: times_size(style.letter_spacing, size),
			color: rgba(style.color),
			italic: style.font_style != FontStyle::Normal,
			underline: style.underline.is_some(),
			strikethrough: style.strikethrough.is_some(),
		};
		self.drawing().text(&line, &style.font_family, &text);
	}
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): what the app's
/// own code on the host draws.
pub trait HostCommandDrawing {
	/// Has the command that the app's code on the host registered as `name` with
	/// `GpuiHost.registerCanvasCommand` draw on the canvas in `bounds`, with `numbers` and with
	/// `arguments` as a JSON object, inside the clips and transforms around it.
	///
	/// The bounds and the numbers are in the display list the canvas sends, so a list that differs
	/// from another only in these numbers has the same commands; the name and the arguments are
	/// not. The host throws if no command is registered as `name`.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures, and if `arguments` are not serialized as a JSON
	/// object, as a struct or a map with string keys is.
	fn paint_host_command(
		&mut self, name: &str, bounds: Bounds<Pixels>, numbers: &[f32], arguments: &impl Serialize,
	);
}

impl HostCommandDrawing for Window {
	fn paint_host_command(
		&mut self, name: &str, bounds: Bounds<Pixels>, numbers: &[f32], arguments: &impl Serialize,
	) {
		let rect = wire::CommandRect {
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
		};
		let arguments = host_view::object(arguments, "a canvas command").to_string();
		self.drawing().custom(&rect, numbers, name, &arguments);
	}
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): an image from
/// any source that [`img`](crate::img) takes, which the host loads.
pub trait ImageDrawing {
	/// Paint the image from `source` in `bounds`, fitted to them as `fit` says, as an image
	/// element is to its bounds, cut to `corner_radii`, and in grayscale if `grayscale`.
	///
	/// The host loads the image as an image element does, at the image's own size, and nothing is
	/// drawn in its place until it is loaded, or if it cannot be. An animated image plays while the
	/// canvas is shown. A corner is no rounder than half the shorter side of `bounds`.
	///
	/// An embedded resource, which an image element loads from the app's
	/// [`AssetSource`](crate::AssetSource), draws nothing: give its bytes as an [`Image`](crate::Image).
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn paint_image_source(
		&mut self, bounds: Bounds<Pixels>, corner_radii: Corners<Pixels>,
		source: impl Into<ImageSource>, fit: ObjectFit, grayscale: bool,
	);
}

impl ImageDrawing for Window {
	fn paint_image_source(
		&mut self, bounds: Bounds<Pixels>, corner_radii: Corners<Pixels>,
		source: impl Into<ImageSource>, fit: ObjectFit, grayscale: bool,
	) {
		let rect = wire::ImageRect {
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
			top_left_radius: corner_radii.top_left.into(),
			top_right_radius: corner_radii.top_right.into(),
			bottom_right_radius: corner_radii.bottom_right.into(),
			bottom_left_radius: corner_radii.bottom_left.into(),
			fit: object_fit(fit),
			grayscale,
		};
		let location = source.into().location();
		self.drawing().image(&rect, location.uri());
		self.hold_canvas_image(location);
	}
}

/// A change of the coordinates that what a canvas draws is in: a point is scaled about `origin`,
/// then rotated about it, then moved by the translation. The default changes nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
	/// How far the origin moves.
	pub translation: Point<Pixels>,
	/// In degrees, clockwise.
	pub rotation: f32,
	/// How many times larger along each axis.
	pub scale: Size<f32>,
	/// The point, in the coordinates that what the transform draws is in, that scaling and
	/// rotating keep in place, as CSS's `transform-origin` does. The translation moves it too.
	pub origin: Point<Pixels>,
}

impl Default for Transform {
	fn default() -> Self {
		Self {
			translation: point(px(0.), px(0.)),
			rotation: 0.,
			scale: size(1., 1.),
			origin: point(px(0.), px(0.)),
		}
	}
}

/// Creates a background that is a gradient out from `center`, in a circle: an element's, or what a
/// path is painted with.
///
/// `center` is in fractions of the width and the height of the box the gradient fills, which are
/// the path's bounds for a path, and `radius` is a fraction of the box's shorter side. A stop's
/// percentage is how far out from the center it is, where 1.0 is at the radius. So a gradient with
/// the center `point(0.5, 0.5)`, the radius 0.5 and stops at 0.0 and 1.0 goes from the middle of a
/// square to the middles of its sides, and has its last color in the corners. It is mixed in sRGB
/// whatever color space it is given.
#[must_use]
pub fn radial_gradient(
	center: Point<f32>, radius: f32, from: impl Into<LinearColorStop>,
	to: impl Into<LinearColorStop>,
) -> Background {
	Background::radial_gradient(center, radius, from.into(), to.into())
}

/// What this engine adds to [`PathBuilder`](crate::PathBuilder): dashes that start part of the way
/// into their lengths.
pub trait DashPhase {
	/// Start the dashes of the stroke `phase` into their lengths, as SVG's `stroke-dashoffset`
	/// does: a phase of the length of the first dash starts the stroke with the first gap. It
	/// takes the lengths over again past their end, and a phase below 0 goes back into them from
	/// their end. A solid stroke is drawn as it is.
	#[must_use]
	fn dash_phase(self, phase: Pixels) -> Self;
}

/// What this engine adds to [`PathBuilder`](crate::PathBuilder): a stroke that shows only part
/// of its path.
pub trait StrokeTrim {
	/// Show only the part of the stroke from `start` to `end`, as fractions of the path's length
	/// over all of its subpaths in turn: 0 is where it starts and 1 where it ends. Each is clamped
	/// to that range, and a start past the end shows nothing. Dashes start where the part shown
	/// does. A fill is not trimmed.
	#[must_use]
	fn trim(self, start: f32, end: f32) -> Self;
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{linear_color_stop, rgb};

	#[test]
	fn a_gradient_across_wide_bounds_is_turned_as_they_are_stretched() {
		let stops = [
			linear_color_stop(rgb(0xff_0000), 0.),
			linear_color_stop(rgb(0x00_00ff), 1.),
		];
		let gradient = Gradient::linear(45., stops);
		let bounds = Bounds::new(point(px(0.), px(0.)), size(px(40.), px(20.)));
		let Some(wire::Paint::LinearGradient { line, .. }) = gradient.paint(&bounds) else {
			panic!("a linear gradient paints one");
		};
		let ends = [line.start_x, line.start_y, line.end_x, line.end_y];
		let ends = ends.map(|number| (number * 1000.).round() / 1000.);
		assert_eq!(ends, [2.111, 18.944, 37.889, 1.056]);
	}
}
