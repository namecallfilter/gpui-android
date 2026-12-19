use gpui_android_wire as wire;

use crate::node_props::{dp, object_fit, rgba, times_size};
use crate::{
	Background, Bounds, Corners, FontStyle, ImageSource, LinearColorStop, ObjectFit, Pixels, Point,
	SharedString, Size, TextAlign, TextStyle, Window, point, px, size,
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

/// A change of the coordinates that what a canvas draws is in: a point is scaled about the
/// origin, then rotated about it, then moved by the translation. The default changes nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
	/// How far the origin moves.
	pub translation: Point<Pixels>,
	/// In degrees, clockwise.
	pub rotation: f32,
	/// How many times larger along each axis.
	pub scale: Size<f32>,
}

impl Default for Transform {
	fn default() -> Self {
		Self {
			translation: point(px(0.), px(0.)),
			rotation: 0.,
			scale: size(1., 1.),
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
