// Adapted from gpui 0.3.0, `src/elements/img.rs`.

use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_android_wire::{ImageCachePolicy, ImageLoad};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};

use crate::android::{ImageLoadEvent, ImageRequest};
use crate::element::seal::Sealed;
use crate::element::{ElementKind, ImgNodeElement, NodeElement};
use crate::image_location::{ImageData, ImageLocation};
use crate::listeners::ElementListener;
use crate::{
	AnyElement, Bounds, DevicePixels, Element, Image, InteractiveElement, Interactivity, ObjectFit,
	RenderImage, Resource, SharedString, SharedUri, Stateful, StyleRefinement, Styled,
};

/// A source of image content.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageSource {
	/// The image content will be loaded from some resource location.
	Resource(Resource),
	/// An image that is decoded.
	Render(Arc<RenderImage>),
	/// An encoded image, which the host decodes.
	Image(Arc<Image>),
}

impl ImageSource {
	/// Where the host loads the image from: the URI of the resource, a `file` URI for its path, or
	/// the app's memory. It is nowhere for a resource that is embedded, which only the app can load
	/// from its [`AssetSource`](crate::AssetSource), and for a path that is not absolute or not UTF-8.
	pub(crate) fn location(&self) -> ImageLocation {
		match self {
			Self::Resource(Resource::Uri(uri)) => ImageLocation::Uri(SharedString::clone(uri)),
			Self::Resource(Resource::Path(path)) => match path.to_str() {
				Some(path) if path.starts_with('/') => ImageLocation::Uri(file_uri(path)),
				_ => ImageLocation::default(),
			},
			Self::Resource(Resource::Embedded(_)) => ImageLocation::default(),
			Self::Render(image) => ImageLocation::in_memory(ImageData::Frames(Arc::clone(image))),
			Self::Image(image) => ImageLocation::in_memory(ImageData::Encoded(Arc::clone(image))),
		}
	}
}

/// The bytes that the path of a `file` URI has as they are: those that RFC 3986 leaves
/// unreserved, and the slashes between the path's parts.
const AS_THEY_ARE: &AsciiSet = &NON_ALPHANUMERIC
	.remove(b'-')
	.remove(b'.')
	.remove(b'_')
	.remove(b'~')
	.remove(b'/');

fn file_uri(path: &str) -> SharedString {
	let path = percent_encoding::utf8_percent_encode(path, AS_THEY_ARE);
	format!("file://{path}").into()
}

/// Whether `uri` starts with a scheme, as RFC 3986 has one.
fn is_uri(uri: &str) -> bool {
	uri.split_once(':').is_some_and(|(scheme, _)| {
		scheme.starts_with(|first: char| first.is_ascii_alphabetic())
			&& scheme
				.chars()
				.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
	})
}

impl From<SharedUri> for ImageSource {
	fn from(value: SharedUri) -> Self {
		Self::Resource(Resource::Uri(value))
	}
}

impl<'a> From<&'a str> for ImageSource {
	fn from(s: &'a str) -> Self {
		SharedString::new(s).into()
	}
}

impl From<String> for ImageSource {
	fn from(s: String) -> Self {
		SharedString::from(s).into()
	}
}

impl From<SharedString> for ImageSource {
	fn from(s: SharedString) -> Self {
		if is_uri(&s) {
			Self::Resource(Resource::Uri(s.into()))
		} else {
			Self::Resource(Resource::Embedded(s))
		}
	}
}

impl From<&Path> for ImageSource {
	fn from(value: &Path) -> Self {
		Self::Resource(value.to_path_buf().into())
	}
}

impl From<Arc<Path>> for ImageSource {
	fn from(value: Arc<Path>) -> Self {
		Self::Resource(value.into())
	}
}

impl From<PathBuf> for ImageSource {
	fn from(value: PathBuf) -> Self {
		Self::Resource(value.into())
	}
}

impl From<Arc<RenderImage>> for ImageSource {
	fn from(value: Arc<RenderImage>) -> Self {
		Self::Render(value)
	}
}

impl From<Arc<Image>> for ImageSource {
	fn from(value: Arc<Image>) -> Self {
		Self::Image(value)
	}
}

/// The style of an image element.
pub struct ImageStyle {
	pub(crate) grayscale: bool,
	pub(crate) object_fit: ObjectFit,
	pub(crate) cache_policy: ImageCachePolicy,
	pub(crate) source_rect: Option<Bounds<DevicePixels>>,
	pub(crate) request: ImageRequest,
	pub(crate) on_load: Option<ElementListener<ImageLoadEvent>>,
	loading: Option<Box<dyn Fn() -> AnyElement>>,
	fallback: Option<Box<dyn Fn() -> AnyElement>>,
}

impl ImageStyle {
	/// Whether the host is to report how the image's load stands: for what is shown in the image's
	/// place while it is not, or for a listener of the load's end.
	pub(crate) fn reports_load(&self) -> bool {
		self.loading.is_some() || self.fallback.is_some() || self.on_load.is_some()
	}

	/// What is shown in the place of an image whose load stands as `load`.
	pub(crate) fn replacement(&self, load: ImageLoad) -> Option<AnyElement> {
		let replacement = match load {
			ImageLoad::Loading => &self.loading,
			ImageLoad::Loaded => &None,
			ImageLoad::Failed => &self.fallback,
		};
		replacement.as_ref().map(|element| element())
	}
}

impl Debug for ImageStyle {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ImageStyle")
			.field("grayscale", &self.grayscale)
			.field("object_fit", &self.object_fit)
			.field("cache_policy", &self.cache_policy)
			.field("source_rect", &self.source_rect)
			.field("request", &self.request)
			.finish_non_exhaustive()
	}
}

impl Default for ImageStyle {
	fn default() -> Self {
		Self {
			grayscale: false,
			object_fit: ObjectFit::Contain,
			cache_policy: ImageCachePolicy::MemoryAndDisk,
			source_rect: None,
			request: ImageRequest::default(),
			on_load: None,
			loading: None,
			fallback: None,
		}
	}
}

/// Style an image element.
pub trait StyledImage: Sized {
	/// Get a mutable [`ImageStyle`] from the element.
	fn image_style(&mut self) -> &mut ImageStyle;

	/// Set the image to be displayed in grayscale.
	#[must_use]
	fn grayscale(mut self, grayscale: bool) -> Self {
		self.image_style().grayscale = grayscale;
		self
	}

	/// Set the object fit for the image.
	#[must_use]
	fn object_fit(mut self, object_fit: ObjectFit) -> Self {
		self.image_style().object_fit = object_fit;
		self
	}

	/// Set what is shown in the place of an image that cannot be loaded, inside its element.
	#[must_use]
	fn with_fallback(mut self, fallback: impl Fn() -> AnyElement + 'static) -> Self {
		self.image_style().fallback = Some(Box::new(fallback));
		self
	}

	/// Set what is shown in the place of an image, inside its element, once it has been loading
	/// for 200 milliseconds and until it is loaded.
	#[must_use]
	fn with_loading(mut self, loading: impl Fn() -> AnyElement + 'static) -> Self {
		self.image_style().loading = Some(Box::new(loading));
		self
	}
}

impl StyledImage for Img {
	fn image_style(&mut self) -> &mut ImageStyle {
		&mut self.style
	}
}

impl StyledImage for Stateful<Img> {
	fn image_style(&mut self) -> &mut ImageStyle {
		&mut self.element.style
	}
}

/// An image element.
///
/// It becomes an image view on the host, which loads the image and keeps the images it has loaded.
/// Until it has this one, or if it cannot load it, it shows what
/// [`with_loading`](StyledImage::with_loading) and [`with_fallback`](StyledImage::with_fallback)
/// give it, and nothing without them.
///
/// The image is as large as its style makes it. Where that leaves its width or its height auto,
/// it is as many pixels wide or high as the image is once the host has loaded it, and as what is
/// shown in its place before. If only one of the two is auto and the other is a length in pixels
/// or rems, the image keeps its ratio.
#[derive(Debug)]
pub struct Img {
	interactivity: Interactivity,
	source: ImageSource,
	style: ImageStyle,
}

/// Create a new image element.
///
/// A host loads an image from a URI, which on Android is one of the schemes `http`, `https`,
/// `file`, `content`, `android.resource` and `data` or a path that names a file, or from the
/// absolute path of a file. An [`Image`] or a [`RenderImage`] is shown from the app's memory.
///
/// A string is a URI if it starts with a scheme, such as `file:///android_asset/cat.png`. Any
/// other string, such as `cat.png`, names an embedded resource: an asset of the app's
/// [`AssetSource`](crate::AssetSource), which the app loads into its memory once and keeps there
/// for the host. Give the path of a file as a [`Path`].
#[must_use]
pub fn img(source: impl Into<ImageSource>) -> Img {
	Img {
		interactivity: Interactivity::default(),
		source: source.into(),
		style: ImageStyle::default(),
	}
}

impl Styled for Img {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl InteractiveElement for Img {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for Img {}

impl Element for Img {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Img(Box::new(
			ImgNodeElement {
				interactivity: self.interactivity,
				source: self.source,
				style: self.style,
			},
		))))
	}
}
