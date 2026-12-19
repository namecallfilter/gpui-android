use gpui_android_wire::ImageCachePolicy;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::element::seal::Sealed;
use crate::listeners::ElementListener;
use crate::{App, Bounds, DevicePixels, SharedString, Size, StyledImage, Window};

/// What this engine adds to [`img`](crate::img): where the host keeps the image, which part of it
/// the element shows, what the host's request for it has besides its URI, and how its load ends.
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

	/// Have the host send each `(name, value)` of `headers` as an HTTP header with its request
	/// for the image, after the headers of the element's earlier calls. They are for an image that
	/// the host loads over HTTP, and the host loads the image again when they change.
	#[must_use]
	fn headers(
		mut self,
		headers: impl IntoIterator<Item = (impl Into<SharedString>, impl Into<SharedString>)>,
	) -> Self {
		let request = &mut self.image_style().request;
		request.headers.extend(
			headers
				.into_iter()
				.map(|(name, value)| (name.into(), value.into())),
		);
		self
	}

	/// Give the host's image request interceptors `options` as the JSON value of `tag`, which
	/// replaces the value of an earlier call with that tag. An interceptor that an app registers
	/// with `GpuiHost.registerImageRequestInterceptor` reads them from the `options` of its
	/// `ImageRequestContext` to change the request, and the host loads the image again when they
	/// change.
	///
	/// # Panics
	///
	/// Panics if `options` has no JSON, as a map whose keys are not strings has not.
	#[must_use]
	fn request_options(mut self, tag: impl Into<String>, options: &impl Serialize) -> Self {
		let options =
			serde_json::to_value(options).expect("the options of an image request have JSON");
		self.image_style()
			.request
			.options
			.insert(tag.into(), options);
		self
	}

	/// Have the host load the image again each time `key` changes, as for a retry once it could
	/// not load it, though the element's image is the same. The host looks for the image where its
	/// [`cache_policy`](Self::cache_policy) keeps it, as it does for any load.
	#[must_use]
	fn retry_key(mut self, key: u64) -> Self {
		self.image_style().request.retry_key = Some(key);
		self
	}

	/// Call `listener` each time the host's load of the image ends, with how it ended. A host
	/// that has loaded the image before the element has a listener tells it of that load.
	#[must_use]
	fn on_load(
		mut self, listener: impl Fn(&ImageLoadEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.image_style().on_load = Some(ElementListener::new(listener));
		self
	}
}

impl<E: StyledImage + Sealed> ImageElement for E {}

/// How the host's load of an image ended, which an [`on_load`](ImageElement::on_load) listener is
/// told.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageLoadEvent {
	/// The image is loaded and shown. It is `size` of its own pixels large, or the part of it is
	/// that the element's [`source_rect`](ImageElement::source_rect) shows.
	Loaded {
		/// The width and height of the image, or of the part of it that is shown.
		size: Size<DevicePixels>,
	},
	/// The image cannot be loaded.
	Failed {
		/// What the host says went wrong.
		error: SharedString,
	},
}

/// What the host's request for an image has besides its URI, which serializes as the wire's
/// `ImageRequest` has it.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ImageRequest {
	#[serde(skip_serializing_if = "Vec::is_empty")]
	headers: Vec<(SharedString, SharedString)>,
	#[serde(skip_serializing_if = "Map::is_empty")]
	options: Map<String, Value>,
	#[serde(skip_serializing_if = "Option::is_none")]
	retry_key: Option<u64>,
}

impl ImageRequest {
	/// The request as the wire's `ImageRequest` has it, which is empty for one with nothing.
	pub(crate) fn to_wire(&self) -> SharedString {
		if self.headers.is_empty() && self.options.is_empty() && self.retry_key.is_none() {
			return SharedString::default();
		}
		serde_json::to_string(self)
			.expect("headers, JSON values and a number have JSON")
			.into()
	}
}
