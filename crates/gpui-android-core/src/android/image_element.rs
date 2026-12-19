use gpui_android_wire::ImageCachePolicy;

use crate::element::seal::Sealed;
use crate::{Bounds, DevicePixels, StyledImage};

/// What this engine adds to [`img`](crate::img): where the host keeps the image, and which part of
/// it the element shows.
pub trait ImageElement: StyledImage + Sealed {
	/// Have the host keep the image where `policy` says once it is loaded, and look for it there
	/// before it loads it. The default is [`ImageCachePolicy::MemoryAndDisk`].
	///
	/// A policy that an element is given after its image is loaded is for the next time the host
	/// loads one for it.
	#[must_use]
	fn cache_policy(mut self, policy: ImageCachePolicy) -> Self {
		self.image_style().cache_policy = policy;
		self
	}

	/// Show only the part of the image inside `rect`, in the image's pixels from its top left
	/// corner, as [`RenderImage::size`](crate::RenderImage::size) counts them: one tile of a sprite
	/// sheet, say. The part is shown as if it were the whole image, so an element with no size of
	/// its own takes the part's, and [`object_fit`](StyledImage::object_fit) fits the part to the
	/// element.
	///
	/// The part is cut to the image where `rect` reaches past it, and an element whose `rect` is
	/// wholly outside its image shows nothing and takes no room.
	#[must_use]
	fn source_rect(mut self, rect: Bounds<DevicePixels>) -> Self {
		self.image_style().source_rect = Some(rect);
		self
	}
}

impl<E: StyledImage + Sealed> ImageElement for E {}
