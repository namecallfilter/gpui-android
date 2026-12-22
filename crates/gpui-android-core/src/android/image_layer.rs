use gpui_android_wire::{self as wire, AnchorAlign};

use crate::node_props::rgba;
use crate::{Anchor, Hsla, ImageSource, Pixels, Point, Size};

/// An image that is drawn over an [`InlineImage`](super::InlineImage), which
/// [`InlineImage::layer`](super::InlineImage::layer) puts it on: a badge on an icon, a status dot
/// on an avatar or a flag on a map pin. It is in the middle of that image unless
/// [`anchor`](Self::anchor) says otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageLayer {
	pub(super) picture: Picture,
	/// `None` for the middle.
	anchor: Option<Anchor>,
	offset: Point<Pixels>,
}

impl ImageLayer {
	/// A layer of `size` that is loaded from `source`, as [`img`](crate::img) loads an image.
	///
	/// # Panics
	///
	/// Panics if a side of `size` is negative or not finite.
	#[must_use]
	pub fn new(source: impl Into<ImageSource>, size: Size<Pixels>) -> Self {
		Self::of(Picture::new(source.into(), Some(size.width), size.height))
	}

	/// A layer that is loaded from `source` and is `height` high, and as wide as the ratio of the
	/// loaded image makes it there. It is not drawn until it is loaded.
	///
	/// # Panics
	///
	/// Panics if `height` is negative or not finite.
	#[must_use]
	pub fn with_height(source: impl Into<ImageSource>, height: Pixels) -> Self {
		Self::of(Picture::new(source.into(), None, height))
	}

	fn of(picture: Picture) -> Self {
		Self {
			picture,
			anchor: None,
			offset: Point::default(),
		}
	}

	/// Puts that corner, or the middle of that side, of the layer on the same one of the inline
	/// image. In a right-to-left window the left is the right, as it is in the rest of the layout.
	#[must_use]
	pub fn anchor(mut self, anchor: Anchor) -> Self {
		self.anchor = Some(anchor);
		self
	}

	/// Moves the layer from there by `offset`, right and down, or left and down in a right-to-left
	/// window. A negative offset from a top corner has it hang over the image's edge.
	///
	/// # Panics
	///
	/// Panics if `offset` is not finite.
	#[must_use]
	pub fn offset(mut self, offset: Point<Pixels>) -> Self {
		assert!(
			f32::from(offset.x).is_finite() && f32::from(offset.y).is_finite(),
			"invalid image layer offset {offset:?}"
		);
		self.offset = offset;
		self
	}

	/// Draws `color` behind the layer, over all of its size.
	#[must_use]
	pub fn background(mut self, color: impl Into<Hsla>) -> Self {
		self.picture.background = Some(color.into());
		self
	}

	/// The layer as a run sends it, loaded from `source`.
	pub(super) fn to_wire<'source>(&self, source: &'source str) -> wire::ImageLayer<'source> {
		use AnchorAlign::{Center, End, Start};

		let (across, down) = match self.anchor {
			Some(Anchor::TopLeft) => (Start, Start),
			Some(Anchor::TopCenter) => (Center, Start),
			Some(Anchor::TopRight) => (End, Start),
			Some(Anchor::LeftCenter) => (Start, Center),
			None => (Center, Center),
			Some(Anchor::RightCenter) => (End, Center),
			Some(Anchor::BottomLeft) => (Start, End),
			Some(Anchor::BottomCenter) => (Center, End),
			Some(Anchor::BottomRight) => (End, End),
		};
		wire::ImageLayer {
			source,
			width: self.picture.width.map(f32::from),
			height: self.picture.height.into(),
			background: self.picture.background.map(rgba),
			across,
			down,
			offset_x: self.offset.x.into(),
			offset_y: self.offset.y.into(),
		}
	}
}

/// What an inline image and a layer of one both are.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Picture {
	pub(super) source: ImageSource,
	/// `None` for the width that the loaded image's ratio gives it at its height.
	pub(super) width: Option<Pixels>,
	pub(super) height: Pixels,
	pub(super) background: Option<Hsla>,
}

impl Picture {
	/// # Panics
	///
	/// Panics if a side is negative or not finite.
	pub(super) fn new(source: ImageSource, width: Option<Pixels>, height: Pixels) -> Self {
		let drawable = |side: Pixels| f32::from(side).is_finite() && side >= Pixels::ZERO;
		assert!(
			width.is_none_or(drawable) && drawable(height),
			"invalid inline image size {width:?} by {height:?}"
		);
		Self {
			source,
			width,
			height,
			background: None,
		}
	}
}
