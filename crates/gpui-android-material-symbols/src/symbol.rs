//! A symbol, and the vector paths of its elements.

use gpui::android::SvgElement;
use gpui::{SharedString, Svg, svg};

/// A symbol of Material Symbols, such as [`ARROW_BACK`](super::ARROW_BACK).
///
/// It holds the paths of its symbols itself, so the app's library keeps those of the symbols
/// that the app uses and no others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol {
	pub(super) name: &'static str,
	pub(super) view_box: [i16; 4],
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

	fn element(self, path: &'static str) -> Svg {
		let [min_x, min_y, width, height] = self.view_box;
		svg().vector_path(
			[
				f32::from(min_x),
				f32::from(min_y),
				f32::from(width),
				f32::from(height),
			],
			SharedString::new_static(path),
		)
	}
}
