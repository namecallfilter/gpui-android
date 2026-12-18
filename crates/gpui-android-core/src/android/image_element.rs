use gpui_android_wire::ImageCachePolicy;

use crate::StyledImage;
use crate::element::seal::Sealed;

/// What this engine adds to [`img`](crate::img): where the host keeps the image.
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
}

impl<E: StyledImage + Sealed> ImageElement for E {}
