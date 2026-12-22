use gpui_android_wire as wire;
use serde::{Deserialize, Serialize};

use super::{BlendMode, Brush, host_view};
use crate::node_props::{dp, object_fit, rgba, times_size};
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

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): what a
/// closure paints, combined with what is under it by a [`BlendMode`].
pub trait BlendedDrawing {
	/// Invoke the given function with each thing that it paints combined with what is under it by
	/// `mode`: a path, a quad, a line of text or an image where it is drawn, and a
	/// [layer](LayeredDrawing::with_layer) or a host command as one picture, over all of the clip
	/// around it. What a layer in it paints is over what is under it in that layer again, unless a
	/// blend mode in the layer says otherwise. A canvas that uses a mode is cut to its bounds.
	///
	/// What is under a thing is what was drawn before it in the layer it is in, or else in the
	/// window: a mode that takes away from what is under it, such as [`BlendMode::Clear`] or
	/// [`BlendMode::DestinationIn`], leaves the window black there. Paint in a layer to combine only
	/// what the layer paints.
	///
	/// An element around the canvas that is faded fades each thing that the canvas paints on its
	/// own, a hole too, unless every mode of the canvas is in one of its layers. Give an element that
	/// fades a canvas that also blends outside of its layers a [`layer`](super::StyledExt::layer).
	///
	/// The mode is part of the display list the canvas sends, and not one of its numbers, so lists
	/// that differ in it do not have the same commands.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn with_blend_mode<R>(&mut self, mode: BlendMode, f: impl FnOnce(&mut Self) -> R) -> R;
}

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): a path painted
/// with a [`Brush`].
pub trait BrushDrawing {
	/// Paint `path` with `brush`, over what was painted before it, as
	/// [`paint_path`](Window::paint_path) paints it with a color: a gradient or an image fills the
	/// bounds of the path, unless the brush is [`relative_to`](Brush::relative_to) a box of its
	/// own. A brush with a number that is not finite paints nothing, and so does an image until it
	/// is loaded.
	///
	/// Every number and color of the brush is in the display list the canvas sends, so a list
	/// that differs from another only in these has the same commands.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn paint_path_brush(&mut self, path: Path, brush: &Brush);
}

/// What [`BrushDrawing`] was called before a path could be painted with any [`Brush`].
#[deprecated(note = "use `BrushDrawing::paint_path_brush`")]
pub trait GradientDrawing {
	/// Paint `path` with `gradient`, as [`BrushDrawing::paint_path_brush`] paints it.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	fn paint_path_gradient(&mut self, path: Path, gradient: &Brush);
}

/// What a gradient [`Brush`] was called before a path could be painted with any brush.
#[deprecated(
	note = "use `Brush`: `Gradient::linear` is `Brush::linear_gradient`, and `Gradient::radial` is `Brush::radial_gradient`"
)]
pub type Gradient = Brush;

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

impl BlendedDrawing for Window {
	fn with_blend_mode<R>(&mut self, mode: BlendMode, f: impl FnOnce(&mut Self) -> R) -> R {
		self.drawing().blend(mode.to_wire());
		let result = f(self);
		self.drawing().end();
		result
	}
}

impl BrushDrawing for Window {
	fn paint_path_brush(&mut self, path: Path, brush: &Brush) {
		let Some(source) = brush.image_source() else {
			path.paint(brush, "", self.drawing());
			return;
		};
		let location = self.locate_image(source);
		path.paint(brush, location.uri(), self.drawing());
		self.hold_canvas_image(location);
	}
}

#[expect(
	deprecated,
	reason = "the deprecated trait is still implemented for the apps that use it"
)]
impl GradientDrawing for Window {
	fn paint_path_gradient(&mut self, path: Path, gradient: &Brush) {
		self.paint_path_brush(path, gradient);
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

/// A change of each color that a [`Layer`] or an [element](super::StyledExt::color_filter) draws, as
/// Android's `ColorMatrix` makes it: a 4 by 5 matrix, row by row, that a color's red, green, blue
/// and alpha, each from 0 to 255, and 1 are multiplied by to get its new red, green, blue and
/// alpha, each held to that range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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

	pub(crate) fn to_wire(self) -> wire::ColorMatrixBuf {
		wire::ColorMatrixBuf::new(&self.matrix)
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

/// What this engine adds to [`Window`] for drawing in a [`canvas`](crate::canvas): a line of
/// text that the host lays out, which needs no measuring, where GPUI's `shape_line` would.
pub trait TextDrawing {
	/// Paint `text` on one line in the vertical middle of `bounds`, with the middle of the font's
	/// height there, and against the side of `bounds` that the style's `text_align` gives, or in
	/// the middle of them. `bounds` places the line and does not cut it: a line wider than them
	/// goes past them, and one in bounds of no size is placed at that point.
	///
	/// The line has the style's color, font family, size, weight, italic, letter spacing,
	/// underline and strikethrough, which are the font's own lines in the text's color, whatever
	/// their thickness, color and wave. Its size is in sp, as an element's text is, so it follows
	/// the system font scale where what is drawn around it does not.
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
			TextAlign::Left | TextAlign::Justify => (bounds.left(), 0.),
			TextAlign::Center => (bounds.center().x, 0.5),
			TextAlign::Right => (bounds.right(), 1.),
		};
		let rem_size = self.rem_size();
		let size = dp(style.font_size, rem_size);
		let line = wire::TextLine {
			x: x.into(),
			y: bounds.center().y.into(),
			anchor,
			size,
			weight: style.font_weight.0,
			letter_spacing: times_size(style.letter_spacing, size, rem_size),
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
		let location = self.locate_image(&source.into());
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
