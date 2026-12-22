//! Where the host loads an image from. An image that the app has in memory is at a URI of its own too,
//! where the host reads it on the thread it loads images on.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
#[cfg(any(target_os = "android", test))]
use std::time::Duration;

use gpui_util::collections::FxHashMap;
use parking_lot::Mutex;

#[cfg(target_arch = "wasm32")]
use crate::android::wasm;
use crate::{AssetSource, Image, ImageFormat, ImageSource, RenderImage, Resource, SharedString};

/// The images in memory that a location is held of, by their URIs. The host's threads have nothing
/// else of the app to look in.
static IN_MEMORY: Mutex<BTreeMap<SharedString, Weak<ImageInMemory>>> = Mutex::new(BTreeMap::new());

/// How long a frame is shown for at least. GPUI shows each for a frame of the display at least, also
/// one with no delay, as a [`Frame`](image::Frame) has unless it is given one.
#[cfg(any(target_os = "android", test))]
const SHORTEST_FRAME: Duration = Duration::from_millis(16);

/// Where the host loads an image from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ImageLocation {
	/// The URI of the image, which is empty if there is no image.
	Uri(SharedString),
	/// An image that the host can read for as long as this is held.
	InMemory(Arc<ImageInMemory>),
}

impl ImageLocation {
	pub(crate) fn in_memory(data: ImageData) -> Self {
		Self::in_memory_at(data.uri(), data)
	}

	/// The image `data` at `uri`, or the one that is already held there.
	pub(crate) fn in_memory_at(uri: SharedString, data: ImageData) -> Self {
		let mut in_memory = IN_MEMORY.lock();
		let held = in_memory.get(&uri).and_then(Weak::upgrade);
		Self::InMemory(held.unwrap_or_else(|| {
			#[cfg(target_arch = "wasm32")]
			wasm::hold_image(&uri, &data);
			let image = Arc::new(ImageInMemory {
				uri: uri.clone(),
				data,
			});
			in_memory.insert(uri, Arc::downgrade(&image));
			image
		}))
	}

	/// The URI that the host is given, which is empty if there is no image.
	pub(crate) fn uri(&self) -> &SharedString {
		match self {
			Self::Uri(uri) => uri,
			Self::InMemory(image) => &image.uri,
		}
	}
}

impl Default for ImageLocation {
	fn default() -> Self {
		Self::Uri(SharedString::default())
	}
}

/// Where the host loads the image of a source from.
pub(crate) type LocateImage<'a> = &'a dyn Fn(&ImageSource) -> ImageLocation;

/// The images of an app's assets that the app showed, in its memory for the host to read, by path.
/// The app shares them with its windows, whose canvases draw images too. None is dropped, as
/// [`SvgRenderer`](crate::svg_renderer::SvgRenderer) drops no SVG.
pub(crate) struct EmbeddedImages {
	assets: Arc<dyn AssetSource>,
	held: RefCell<FxHashMap<SharedString, ImageLocation>>,
}

impl EmbeddedImages {
	pub(crate) fn new(assets: Arc<dyn AssetSource>) -> Self {
		Self {
			assets,
			held: RefCell::default(),
		}
	}

	/// Where the host loads the image of `source` from, which [`ImageSource::location`] does not
	/// know for an asset: the app's memory once the asset is loaded, or nowhere if there is no such
	/// asset or it fails to load. A failure is logged, and the asset is asked for again the next
	/// time.
	pub(crate) fn location(&self, source: &ImageSource) -> ImageLocation {
		let ImageSource::Resource(Resource::Embedded(path)) = source else {
			return source.location();
		};
		if let Some(location) = self.held.borrow().get(path) {
			return location.clone();
		}
		let bytes = match self.assets.load(path) {
			Ok(Some(bytes)) => bytes,
			Ok(None) => return ImageLocation::default(),
			Err(error) => {
				log::error!("failed to load the image asset {path}: {error:?}");
				return ImageLocation::default();
			}
		};
		// The host goes by the bytes for the format that they are in.
		let image = Image::from_bytes(ImageFormat::Png, bytes.into_owned());
		let location = ImageLocation::in_memory(ImageData::Encoded(Arc::new(image)));
		self.held
			.borrow_mut()
			.insert(path.clone(), location.clone());
		location
	}
}

/// An image that the app has in memory, and the URI that the host reads it at.
#[derive(Debug)]
pub(crate) struct ImageInMemory {
	uri: SharedString,
	#[cfg_attr(
		not(any(target_os = "android", test)),
		expect(dead_code, reason = "only a host reads it")
	)]
	data: ImageData,
}

impl PartialEq for ImageInMemory {
	fn eq(&self, other: &Self) -> bool {
		self.uri == other.uri
	}
}

impl Drop for ImageInMemory {
	fn drop(&mut self) {
		let mut in_memory = IN_MEMORY.lock();
		// Another thread can have put the image there again since the last location of it was dropped.
		if in_memory
			.get(&self.uri)
			.is_some_and(|image| image.strong_count() == 0)
		{
			in_memory.remove(&self.uri);
			#[cfg(target_arch = "wasm32")]
			wasm::release_image(&self.uri);
		}
	}
}

/// What an image in memory is made of.
#[derive(Debug, Clone)]
pub(crate) enum ImageData {
	/// An encoded image, which the host decodes.
	Encoded(Arc<Image>),
	/// The pixels of each of its frames.
	Frames(Arc<RenderImage>),
}

impl ImageData {
	fn uri(&self) -> SharedString {
		match self {
			Self::Encoded(image) => format!("gpui-image:encoded/{:x}", image.id()),
			// A module loaded in place of another numbers its images from 0 again, while the
			// host's image cache keeps the pixels of the other's at their URIs.
			#[cfg(target_arch = "wasm32")]
			Self::Frames(image) => {
				format!(
					"gpui-image:frames/{}/{}",
					wasm::first_image_named(),
					image.id.0
				)
			}
			#[cfg(not(target_arch = "wasm32"))]
			Self::Frames(image) => format!("gpui-image:frames/{}", image.id.0),
		}
		.into()
	}
}

#[cfg(any(target_os = "android", test))]
fn read(uri: &str) -> Option<ImageData> {
	let image = IN_MEMORY.lock().get(uri).and_then(Weak::upgrade)?;
	Some(image.data.clone())
}

/// The encoded image in memory at `uri`, if the app still shows one there.
#[cfg(any(target_os = "android", test))]
pub(crate) fn read_encoded(uri: &str) -> Option<Arc<Image>> {
	match read(uri)? {
		ImageData::Encoded(image) => Some(image),
		ImageData::Frames(_) => None,
	}
}

/// The frame at `index` of the decoded image in memory at `uri`, if the app still shows one there
/// and it has that many: its width and height, how many milliseconds it is shown for, and then its
/// pixels row by row from the top, each an Android color, `0xAARRGGBB`.
#[cfg(any(target_os = "android", test))]
pub(crate) fn read_frame(uri: &str, index: usize) -> Option<Vec<i32>> {
	let ImageData::Frames(image) = read(uri)? else {
		return None;
	};
	let (pixels, _) = image.as_bytes(index)?.as_chunks();
	let size = image.size(index);
	let shown = Duration::from(image.delay(index)).max(SHORTEST_FRAME);
	let mut frame = Vec::with_capacity(3 + pixels.len());
	frame.extend([
		size.width.0,
		size.height.0,
		i32::try_from(shown.as_millis()).unwrap_or(i32::MAX),
	]);
	frame.extend(pixels.iter().copied().map(i32::from_le_bytes));
	Some(frame)
}

#[cfg(test)]
mod tests {
	use image::{Delay, Frame, RgbaImage};

	use super::*;
	use crate::ImageFormat;

	fn encoded(bytes: &[u8]) -> ImageLocation {
		let image = Image::from_bytes(ImageFormat::Png, bytes.to_vec());
		ImageLocation::in_memory(ImageData::Encoded(Arc::new(image)))
	}

	fn bytes_at(uri: &str) -> Option<Vec<u8>> {
		read_encoded(uri).map(|image| image.bytes.clone())
	}

	#[test]
	fn an_image_is_read_for_as_long_as_a_location_of_it_is_held() {
		let bytes = b"held twice";
		for first_goes_first in [true, false] {
			let (first, second) = (encoded(bytes), encoded(bytes));
			let uri = first.uri().clone();
			assert_eq!(second.uri(), &uri, "the same bytes are at one URI");

			let (goes, stays) = if first_goes_first {
				(first, second)
			} else {
				(second, first)
			};
			drop(goes);
			assert_eq!(bytes_at(&uri).as_deref(), Some(&bytes[..]));
			drop(stays);
			assert_eq!(bytes_at(&uri), None);
			assert!(
				!IN_MEMORY.lock().contains_key(&uri),
				"nothing is left of it"
			);
		}
	}

	#[test]
	fn a_frame_is_read_as_android_has_its_pixels() {
		let pixels = |pixels: [[u8; 4]; 2]| {
			RgbaImage::from_raw(2, 1, pixels.concat()).expect("two pixels are four bytes each")
		};
		let red_and_clear_blue = [[0, 0, 0xff, 0xff], [0xff, 0, 0, 0x80]];
		let image = RenderImage::new(vec![
			Frame::from_parts(
				pixels(red_and_clear_blue),
				0,
				0,
				Delay::from_numer_denom_ms(500, 1),
			),
			Frame::new(pixels([[0; 4]; 2])),
		]);
		let location = ImageLocation::in_memory(ImageData::Frames(Arc::new(image)));

		let red = 0xffff_0000_u32.cast_signed();
		let clear_blue = 0x8000_00ff_u32.cast_signed();
		assert_eq!(
			read_frame(location.uri(), 0),
			Some(vec![2, 1, 500, red, clear_blue])
		);
		assert_eq!(
			read_frame(location.uri(), 1),
			Some(vec![2, 1, 16, 0, 0]),
			"a frame with no delay is shown for a frame of the display"
		);
		assert_eq!(read_frame(location.uri(), 2), None);
		assert_eq!(bytes_at(location.uri()), None, "it is not encoded");
		assert_eq!(read_frame(encoded(b"no frames").uri(), 0), None);
	}
}
