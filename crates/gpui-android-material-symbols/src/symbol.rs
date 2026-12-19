//! A symbol, and the vector paths of its elements.

use gpui::android::SvgElement;
use gpui::{SharedString, Svg, svg};

/// A symbol of Material Symbols, such as [`ARROW_BACK`](super::ARROW_BACK).
///
/// It holds the paths of its symbols itself, so the app's library keeps those of the symbols
/// that the app uses and no others.
///
/// An app can make a symbol of its own vector paths with [`new`](Self::new), and give it where a
/// Material Symbol goes. `Svg` implements `From<Symbol>`, which is the symbol's
/// [`svg`](Self::svg).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol {
	name: &'static str,
	view_box: [i16; 4],
	outlined: &'static str,
	filled: Option<&'static str>,
}

impl Symbol {
	/// A symbol named `name` whose paths are in the view box `view_box`, as its minimum x and y,
	/// width and height: `outlined` when it is shown unfilled, and `filled` when it is shown
	/// filled, or `outlined` then too where `filled` is `None`, as for a symbol with no area to
	/// fill. A path is the `d` of an SVG `path` element.
	#[must_use]
	pub const fn new(
		name: &'static str, view_box: [i16; 4], outlined: &'static str,
		filled: Option<&'static str>,
	) -> Self {
		Self {
			name,
			view_box,
			outlined,
			filled,
		}
	}

	/// The symbol's name in Material Symbols, such as `arrow_back`.
	#[must_use]
	pub const fn name(self) -> &'static str {
		self.name
	}

	/// The view box of the symbol's paths: its minimum x and y, width and height.
	#[must_use]
	pub const fn view_box(self) -> [i16; 4] {
		self.view_box
	}

	/// The path of the symbol shown unfilled.
	#[must_use]
	pub const fn outlined_path(self) -> &'static str {
		self.outlined
	}

	/// The path of the symbol shown filled, or `None` where it is filled as it is outlined.
	#[must_use]
	pub const fn filled_path(self) -> Option<&'static str> {
		self.filled
	}

	/// An `svg` element that shows the symbol unfilled.
	#[must_use]
	pub fn svg(self) -> Svg {
		self.element(self.outlined)
	}

	/// An `svg` element that shows the symbol filled, as Material shows the icon of a selected
	/// navigation item.
	#[must_use]
	pub fn svg_filled(self) -> Svg {
		self.element(self.filled.unwrap_or(self.outlined))
	}

	/// An `svg` element that shows the symbol filled.
	#[deprecated(since = "0.9.0", note = "renamed to `svg_filled`")]
	#[must_use]
	pub fn filled(self) -> Svg {
		self.svg_filled()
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

impl From<Symbol> for Svg {
	fn from(symbol: Symbol) -> Self {
		symbol.svg()
	}
}
