//! A symbol, and the SVG documents of its elements.

use gpui::{Svg, svg};

/// A symbol of Material Symbols, such as [`ARROW_BACK`](super::ARROW_BACK).
///
/// It holds the paths of its documents itself, so the app's library keeps those of the symbols
/// that the app uses and no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol {
	pub(super) name: &'static str,
	pub(super) view_box: ViewBox,
	pub(super) outlined: &'static str,
	/// `None` when the symbol has no area to fill, and is drawn filled as it is outlined.
	pub(super) filled: Option<&'static str>,
}

/// The view box of a symbol's paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ViewBox {
	Standard,
	/// That of symbols that Google drew before the standard one and has not drawn again.
	Legacy960,
	/// That of symbols that Google drew in 24 units, and has not drawn again.
	Legacy24,
}

impl ViewBox {
	fn attribute(self) -> &'static str {
		match self {
			Self::Standard => "0 -960 960 960",
			Self::Legacy960 => "0 96 960 960",
			Self::Legacy24 => "0 0 24 24",
		}
	}
}

impl Symbol {
	/// The symbol's name in Material Symbols, such as `arrow_back`.
	#[must_use]
	pub const fn name(self) -> &'static str {
		self.name
	}

	/// An `svg` element that shows the symbol unfilled.
	#[must_use]
	pub fn svg(self) -> Svg {
		self.element(self.outlined)
	}

	/// An `svg` element that shows the symbol filled, as Material shows the icon of a selected
	/// navigation item.
	#[must_use]
	pub fn filled(self) -> Svg {
		self.element(self.filled.unwrap_or(self.outlined))
	}

	fn element(self, path: &str) -> Svg {
		let view_box = self.view_box.attribute();
		let document = format!(
			r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="{view_box}" width="24"><path d="{path}"/></svg>"#
		);
		svg().data(document.as_bytes())
	}
}
