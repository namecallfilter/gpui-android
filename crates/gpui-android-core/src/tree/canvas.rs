use crate::image_location::ImageLocation;
use crate::{DefiniteLength, Length, Pixels, Size, StyleRefinement, size};

/// What the tree keeps of a canvas, or of the drawings around what a node shows: the sizes that
/// decide the size its display list is drawn at, and the images it draws.
#[derive(Debug, Default)]
pub(super) struct Canvas {
	/// The size the canvas's style gave it when it was last drawn, if the style gave it an
	/// absolute width and height.
	styled: Option<Size<Pixels>>,
	/// The size the host last reported laying the canvas out at, unless its style's size changed
	/// since.
	laid_out: Option<Size<Pixels>>,
	/// The size the canvas was last drawn at, or `None` if it was left blank.
	drawn: Option<Size<Pixels>>,
	/// Where the host loads the images that the canvas draws from, which are held for as long as
	/// it draws them.
	images: Vec<ImageLocation>,
}

impl Canvas {
	/// The size to draw the canvas at when its style gives it `styled`: the one the host laid it
	/// out at, unless the style's size changed since, or else the style's, if it has one.
	pub(super) fn size(&self, styled: Option<Size<Pixels>>) -> Option<Size<Pixels>> {
		if styled == self.styled {
			self.laid_out.or(styled)
		} else {
			styled
		}
	}

	/// Records that the canvas was drawn at `drawn`, or left blank, when its style gave it
	/// `styled`, with the images at `images`.
	pub(super) fn drawn(
		&mut self, styled: Option<Size<Pixels>>, drawn: Option<Size<Pixels>>,
		images: Vec<ImageLocation>,
	) {
		if styled != self.styled {
			self.styled = styled;
			self.laid_out = None;
		}
		self.drawn = drawn;
		self.images = images;
	}

	/// Records that the host laid the canvas out at `size`, and returns whether the canvas is to
	/// be drawn again at it.
	pub(super) fn laid_out(&mut self, size: Size<Pixels>) -> bool {
		self.laid_out = Some(size);
		self.drawn != Some(size)
	}
}

/// The size `style` gives an element, if it gives it an absolute width and height.
pub(super) fn styled_size(style: &StyleRefinement, rem_size: Pixels) -> Option<Size<Pixels>> {
	let absolute = |length: Option<Length>| match length? {
		Length::Definite(DefiniteLength::Absolute(length)) => Some(length.to_pixels(rem_size)),
		Length::Definite(DefiniteLength::Fraction(_)) | Length::Auto => None,
	};
	Some(size(
		absolute(style.size.width)?,
		absolute(style.size.height)?,
	))
}
