use crate::element::seal::Sealed;
use crate::{ObjectFit, SharedString, Svg};

/// What this engine adds to [`svg`](crate::svg): rendering a single vector path directly on the
/// host without XML parsing or CPU rasterization, drawing a document in its own colors, and
/// fitting the SVG to the element as an image is.
pub trait SvgElement: Sealed {
	/// Draws the SVG path `data` inside `view_box` (`[min_x, min_y, width, height]`) directly as a
	/// vector in the element's text color.
	///
	/// A `view_box` with non-finite values or non-positive width or height, or empty `data`, shows
	/// nothing.
	#[must_use]
	fn vector_path(self, view_box: [f32; 4], data: impl Into<SharedString>) -> Self;

	/// Draws the SVG document in its own colors, as a multicolored logo or illustration has them,
	/// and not in one color. The element then needs no text color, and its text color changes
	/// nothing. A [`vector_path`](Self::vector_path) has no colors of its own, and is drawn in one
	/// still.
	#[must_use]
	fn preserve_colors(self) -> Self;

	/// Fits the SVG to the element as `fit` says, as [`object_fit`](crate::StyledImage::object_fit)
	/// fits an image, in place of scaling it until it is as wide as the element. The SVG is as
	/// large as its own width and height, or its view box's, say in dp for [`ObjectFit::None`] and
	/// [`ObjectFit::ScaleDown`]. With [`ObjectFit::None`] it is at the element's top left corner
	/// whatever the layout direction.
	#[must_use]
	fn object_fit(self, fit: ObjectFit) -> Self;
}

impl SvgElement for Svg {
	fn vector_path(mut self, view_box: [f32; 4], data: impl Into<SharedString>) -> Self {
		self.set_vector_path(view_box, data.into());
		self
	}

	fn preserve_colors(mut self) -> Self {
		self.fit.preserves_colors = true;
		self
	}

	fn object_fit(mut self, fit: ObjectFit) -> Self {
		self.fit.object_fit = Some(fit);
		self
	}
}
