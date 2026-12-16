// Adapted from gpui 0.2.2, `src/elements/svg.rs`.

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::{
	AnyElement, Element, InteractiveElement, Interactivity, SharedString, StyleRefinement, Styled,
};

/// An SVG element.
///
/// It shows an SVG asset of the app in one color, the text color of its own style, and nothing
/// if its style gives it none. The SVG is scaled until it is as wide as the element, keeps its
/// proportions, and is in the middle of the element. It is cut to the element.
///
/// An SVG has no size of its own: an element whose style leaves its width or its height auto is
/// as large along it as its parent makes it.
#[derive(Debug)]
pub struct Svg {
	interactivity: Interactivity,
	path: Option<SharedString>,
}

/// Create a new SVG element.
#[must_use]
pub fn svg() -> Svg {
	Svg {
		interactivity: Interactivity::default(),
		path: None,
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
		self.path = Some(path.into());
		self
	}
}

impl Styled for Svg {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.interactivity.base_style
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
		AnyElement(ElementKind::Node(NodeElement::Svg {
			interactivity: self.interactivity,
			path: self.path,
		}))
	}
}
