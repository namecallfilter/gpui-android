use crate::element::seal::Sealed;
use crate::{SharedString, Svg};

/// What this engine adds to [`svg`](crate::svg): rendering a single vector path directly on the
/// host without XML parsing or CPU rasterization.
pub trait SvgElement: Sealed {
	/// Draws the SVG path `data` inside `view_box` (`[min_x, min_y, width, height]`) directly as a
	/// vector in the element's text color.
	///
	/// A `view_box` with non-finite values or non-positive width or height, or empty `data`, shows
	/// nothing.
	#[must_use]
	fn vector_path(self, view_box: [f32; 4], data: impl Into<SharedString>) -> Self;
}

impl SvgElement for Svg {
	fn vector_path(mut self, view_box: [f32; 4], data: impl Into<SharedString>) -> Self {
		self.set_vector_path(view_box, data.into());
		self
	}
}
