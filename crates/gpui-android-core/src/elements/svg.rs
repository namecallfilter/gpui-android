// Adapted from gpui 0.3.0, `src/elements/svg.rs`.

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement, SvgNodeElement};
use crate::{
	AnyElement, Element, InteractiveElement, Interactivity, ObjectFit, SharedString,
	StyleRefinement, Styled,
};

/// An SVG element.
///
/// It shows an SVG asset of the app, or the SVG it is given, in one color: the text color of its
/// own style, or else the one that an element around it gives, which moves as that element says,
/// and nothing if neither gives it one. The SVG is scaled until it is as wide as the
/// element, keeps its proportions, and is in the middle of the element. It is cut to the element.
/// [`SvgElement`](crate::android::SvgElement) draws it in its own colors, and fits it otherwise.
///
/// An SVG has no size of its own: an element whose style leaves its width or its height auto is
/// as large along it as its parent makes it.
#[derive(Debug)]
pub struct Svg {
	interactivity: Interactivity,
	source: Option<SvgSource>,
	pub(crate) fit: SvgFit,
}

/// How an [`Svg`] is drawn in its element, which [`SvgElement`](crate::android::SvgElement) sets.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SvgFit {
	/// Whether a document is drawn in its own colors, and not in one.
	pub(crate) preserves_colors: bool,
	/// How the SVG is fitted to the element, which is as wide as the element for none.
	pub(crate) object_fit: Option<ObjectFit>,
}

/// A single SVG path inside its view box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SvgPathData {
	pub(crate) min_x: f32,
	pub(crate) min_y: f32,
	pub(crate) width: f32,
	pub(crate) height: f32,
	pub(crate) data: SharedString,
}

/// Where the document of an [`Svg`] is.
#[derive(Debug)]
pub(crate) enum SvgSource {
	/// The asset of the app at this path.
	Asset(SharedString),
	/// The document itself.
	Document(SharedString),
	/// A single vector path drawn directly in its view box.
	Path(SvgPathData),
}

/// Create a new SVG element.
#[must_use]
pub fn svg() -> Svg {
	Svg {
		interactivity: Interactivity::default(),
		source: None,
		fit: SvgFit::default(),
	}
}

impl Svg {
	/// Set the path to the SVG file for this element.
	///
	/// The path names an asset of the app's
	/// [`AssetSource`](crate::AssetSource). Text in the SVG is not drawn, and an asset that is
	/// not UTF-8, as a compressed `.svgz` is not, shows nothing.
	#[must_use]
	pub fn path(mut self, path: impl Into<SharedString>) -> Self {
		self.source = Some(SvgSource::Asset(path.into()));
		self
	}

	/// Set the raw SVG data for this element.
	/// The SVG will be rendered directly from the provided bytes.
	///
	/// What [`path`](Self::path) says of an asset holds for it.
	#[must_use]
	pub fn data(mut self, data: &[u8]) -> Self {
		self.source = match str::from_utf8(data) {
			Ok(document) => Some(SvgSource::Document(document.into())),
			Err(error) => {
				log::error!("the data of an SVG is not UTF-8 text: {error}");
				None
			}
		};
		self
	}

	pub(crate) fn set_vector_path(&mut self, view_box: [f32; 4], data: SharedString) {
		let [min_x, min_y, width, height] = view_box;
		self.source = if view_box.iter().all(|value| value.is_finite())
			&& width > 0.
			&& height > 0.
			&& !data.is_empty()
		{
			Some(SvgSource::Path(SvgPathData {
				min_x,
				min_y,
				width,
				height,
				data,
			}))
		} else {
			None
		};
	}
}

impl Styled for Svg {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl InteractiveElement for Svg {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for Svg {}

impl Element for Svg {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Svg(Box::new(
			SvgNodeElement {
				interactivity: self.interactivity,
				source: self.source,
				fit: self.fit,
			},
		))))
	}
}
