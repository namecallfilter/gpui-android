//! A symbol, and the SVG documents of its elements.

use gpui::{Svg, svg};

/// A symbol of Material Symbols, such as [`ARROW_BACK`](super::ARROW_BACK).
///
/// It holds the paths of its documents itself, so the app's library keeps those of the symbols
/// that the app uses and no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol {
	pub(super) name: &'static str,
	pub(super) view_box: &'static str,
	pub(super) outlined: &'static str,
	/// `None` when the symbol has no area to fill, and is drawn filled as it is outlined.
	pub(super) filled: Option<&'static str>,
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
		let view_box = self.view_box;
		let document = format!(
			r#"<svg xmlns="http://www.w3.org/2000/svg" height="24" viewBox="{view_box}" width="24"><path d="{path}"/></svg>"#
		);
		svg().data(document.as_bytes())
	}
}
