// Adapted from gpui 0.3.0, `src/assets.rs`.

use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{Delay, Frame};
use smallvec::SmallVec;

use crate::{DevicePixels, Result, SharedString, Size, size};

/// A source of assets for this app to use.
pub trait AssetSource: 'static + Send + Sync {
	/// Load the given asset from the source path.
	///
	/// # Errors
	///
	/// Returns an error if the source cannot be read. An asset that the source does not have is
	/// `Ok(None)`.
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>>;

	/// List the assets at the given path.
	///
	/// # Errors
	///
	/// Returns an error if the source cannot be read.
	fn list(&self, path: &str) -> Result<Vec<SharedString>>;
}

impl AssetSource for () {
	fn load(&self, _path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok(None)
	}

	fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
		Ok(vec![])
	}
}

/// A unique identifier for the image cache.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ImageId(pub usize);

/// An image that is decoded, in BGRA format: its frames' pixels have their blue where those of an
/// [`RgbaImage`](image::RgbaImage) have their red.
pub struct RenderImage {
	/// The ID associated with this image.
	pub id: ImageId,
	data: SmallVec<[Frame; 1]>,
}

impl PartialEq for RenderImage {
	fn eq(&self, other: &Self) -> bool {
		self.id == other.id
	}
}

impl Eq for RenderImage {}

impl Hash for RenderImage {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.id.hash(state);
	}
}

impl RenderImage {
	/// Create a new image from the given data.
	///
	/// An image with more than one frame plays them over and over, as an animated image that is
	/// loaded does.
	#[must_use]
	pub fn new(data: impl Into<SmallVec<[Frame; 1]>>) -> Self {
		static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

		Self {
			id: ImageId(NEXT_ID.fetch_add(1, Ordering::Relaxed)),
			data: data.into(),
		}
	}

	/// Convert this image into a byte slice.
	#[must_use]
	pub fn as_bytes(&self, frame_index: usize) -> Option<&[u8]> {
		self.data
			.get(frame_index)
			.map(|frame| frame.buffer().as_raw().as_slice())
	}

	/// Get the size of this image, in pixels, which is none if the image has no such frame.
	#[must_use]
	pub fn size(&self, frame_index: usize) -> Size<DevicePixels> {
		self.data.get(frame_index).map_or_default(|frame| {
			let (width, height) = frame.buffer().dimensions();
			size(width.into(), height.into())
		})
	}

	/// Get how long this frame is shown for, which is 100 ms if the image has no such frame.
	#[must_use]
	pub fn delay(&self, frame_index: usize) -> Delay {
		self.data
			.get(frame_index)
			.map_or(Delay::from_numer_denom_ms(100, 1), Frame::delay)
	}

	/// Get the number of frames for this image.
	#[must_use]
	pub fn frame_count(&self) -> usize {
		self.data.len()
	}
}

impl Debug for RenderImage {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RenderImage")
			.field("id", &self.id)
			.field("frames", &self.data.len())
			.finish_non_exhaustive()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn empty_render_image_does_not_panic() {
		let image = RenderImage::new(SmallVec::new());
		assert_eq!(image.frame_count(), 0);
		assert_eq!(image.size(0), Size::default());
		assert_eq!(image.as_bytes(0), None);
		assert_eq!(image.delay(0), Delay::from_numer_denom_ms(100, 1));
	}
}
