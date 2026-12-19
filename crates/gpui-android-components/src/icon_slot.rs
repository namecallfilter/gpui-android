//! What a component takes as an icon.

use gpui::prelude::*;
use gpui::{AnyElement, Div, Interactivity, StyleRefinement, Svg, div};

#[cfg(feature = "material-symbols")]
use crate::material_symbols::Symbol;

/// An icon that a component shows: an [`Svg`], which the component sizes and colors, or any element
/// from [`custom`](Self::custom).
///
/// A component that takes an icon takes `impl Into<IconSlot>`, so it takes an `Svg` as it is, and,
/// with the `material-symbols` feature, a [`Symbol`](crate::material_symbols::Symbol), which it
/// shows unfilled.
#[derive(Debug)]
#[must_use]
pub struct IconSlot(Icon);

impl IconSlot {
	/// Any element, which the component lays out in a box of its icon's size that centers it. The
	/// box's text color is the icon's, which the element and its children inherit, as an `svg` with
	/// no color of its own does.
	pub fn custom(element: impl IntoElement) -> Self {
		Self(Icon::Custom(
			div().flex().items_center().justify_center().child(element),
		))
	}
}

impl From<Svg> for IconSlot {
	fn from(svg: Svg) -> Self {
		Self(Icon::Svg(svg))
	}
}

#[cfg(feature = "material-symbols")]
impl From<Symbol> for IconSlot {
	fn from(symbol: Symbol) -> Self {
		symbol.svg().into()
	}
}

/// An icon as a component lays it out: an `svg`, or the box around a custom element, which the
/// component styles as it would the `svg`.
#[derive(Debug)]
pub(crate) enum Icon {
	Svg(Svg),
	Custom(Div),
}

impl Icon {
	pub(crate) fn new(slot: impl Into<IconSlot>) -> Self {
		let IconSlot(icon) = slot.into();
		icon
	}
}

impl Styled for Icon {
	fn style(&mut self) -> &mut StyleRefinement {
		match self {
			Self::Svg(svg) => svg.style(),
			Self::Custom(custom) => custom.style(),
		}
	}
}

impl InteractiveElement for Icon {
	fn interactivity(&mut self) -> &mut Interactivity {
		match self {
			Self::Svg(svg) => svg.interactivity(),
			Self::Custom(custom) => custom.interactivity(),
		}
	}
}

impl IntoElement for Icon {
	type Element = AnyElement;

	fn into_element(self) -> AnyElement {
		match self {
			Self::Svg(svg) => svg.into_any_element(),
			Self::Custom(custom) => custom.into_any_element(),
		}
	}
}
