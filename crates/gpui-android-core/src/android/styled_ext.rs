use serde::{Deserialize, Serialize};

use super::{Brush, Edge, FontVariations};
use crate::{AbsoluteLength, DefiniteLength, Hsla, Pixels, Styled, transparent_black};

/// What this engine adds to [`Styled`]: transforms, which move, scale and turn where an element is
/// drawn without changing its layout, elevation, which casts a shadow under it, a border that
/// takes no room, and a gap in a border.
///
/// An element is scaled and turned about its center, and then moved by its translation. A scale
/// that is not a finite number draws nothing. A touch goes to where the element is drawn. Android gives a view no touch outside its parent, so an
/// element that moves far is put in a parent that covers where it goes.
pub trait StyledExt: Styled {
	/// Draw the element `x` right of where it is laid out: a length, or a fraction of the
	/// element's own width, which the host reads on each layout, or of the length that
	/// [`translate_x_relative_to`](super::FrameElement::translate_x_relative_to) gives.
	#[must_use]
	fn translate_x(mut self, x: impl Into<DefiniteLength>) -> Self {
		self.style().translate.x = Some(x.into());
		self
	}

	/// Draw the element `y` down from where it is laid out: a length, or a fraction of the
	/// element's own height, which the host reads on each layout, or of the length that
	/// [`translate_y_relative_to`](super::FrameElement::translate_y_relative_to) gives.
	#[must_use]
	fn translate_y(mut self, y: impl Into<DefiniteLength>) -> Self {
		self.style().translate.y = Some(y.into());
		self
	}

	/// Draw the element `scale` times its size.
	#[must_use]
	fn scale(self, scale: f32) -> Self {
		self.scale_x(scale).scale_y(scale)
	}

	/// Draw the element `scale` times its width.
	#[must_use]
	fn scale_x(mut self, scale: f32) -> Self {
		self.style().scale.width = Some(scale);
		self
	}

	/// Draw the element `scale` times its height.
	#[must_use]
	fn scale_y(mut self, scale: f32) -> Self {
		self.style().scale.height = Some(scale);
		self
	}

	/// Draw the element turned `degrees` clockwise.
	#[must_use]
	fn rotate(mut self, degrees: f32) -> Self {
		self.style().rotate = Some(degrees);
		self
	}

	/// Raise the element `elevation` above its parent, which casts a shadow under it, past its
	/// bounds, from its corners, as a light above the window lights it. The element is drawn in
	/// its place among its siblings all the same, so one after it is drawn over it and its shadow.
	/// The shadow is drawn past the element's parent and cut off only where an ancestor cuts off
	/// what is in it, as a box shadow is.
	///
	/// Android draws the shadow only on a canvas that the GPU draws, as a window's is, and not on
	/// one that draws into a bitmap.
	#[must_use]
	fn elevation(mut self, elevation: Pixels) -> Self {
		self.style().elevation = Some(elevation);
		self
	}

	/// Draw the element blurred, with everything in it, its background and its border, as CSS's
	/// `blur` filter does, with `radius` as the standard deviation. Its shadows are not blurred.
	///
	/// The blur spreads past the element's bounds, but what is drawn past them is cut off there
	/// before it is blurred, and the element's opacity fades it as one picture. Android blurs a view
	/// from Android 12 on, and only on a canvas that the GPU draws. On Android 10 and 11 the element
	/// is drawn as it is with no blur.
	#[must_use]
	fn blur(mut self, radius: Pixels) -> Self {
		self.style().blur = Some(radius);
		self
	}

	/// Have the element's [blur](Self::blur) read what `mode` says past the element's edges, in
	/// place of transparency, which fades the blurred element out toward its edges as CSS's
	/// `blur` filter does.
	#[must_use]
	fn blur_tile_mode(mut self, mode: TileMode) -> Self {
		self.style().blur_tile_mode = Some(mode);
		self
	}

	/// Draw the thumb of the scrollbar of an element that scrolls in `color`, in place of the color
	/// of the Activity's theme. A transparent color hides the scrollbar. Android shows the scrollbar
	/// while the element is scrolled and fades it out after, and a list shows none.
	#[must_use]
	fn scrollbar_color(mut self, color: impl Into<Hsla>) -> Self {
		self.style().scrollbar_color = Some(color.into());
		self
	}

	/// Make the element's border an overlay: it is drawn as a border is, inside the element's
	/// bounds and over what is in it, with the same widths, color and corners, but it takes no room
	/// in layout, so the element's padding starts at its edges and what it scrolls ends with its
	/// padding, as Compose's `Modifier.border` has it. An element whose overflow is hidden cuts what
	/// is in it at its bounds, not inside the overlay, which is drawn over what is cut.
	#[must_use]
	fn border_overlay(mut self) -> Self {
		self.style().border_overlay = Some(true);
		self
	}

	/// Leave a gap `length` long in the element's border along `edge`, which starts `start` from
	/// the edge's left or top end, whichever way the element's text runs, as the notch of an
	/// outlined text field's label does. The gap cuts the border across that edge's width, and
	/// across the arc of a corner it reaches, but never across the straight part of another edge.
	/// A start or a length below 0 is 0. An element has one gap, which a later call moves.
	#[must_use]
	fn border_gap(
		mut self, edge: Edge, start: impl Into<AbsoluteLength>, length: impl Into<AbsoluteLength>,
	) -> Self {
		let style = self.style();
		style.border_gap_edge = Some(edge);
		style.border_gap_start = Some(start.into());
		style.border_gap_length = Some(length.into());
		self
	}

	/// Put the gap in the element's border along `edge`, which is the top unless this says
	/// otherwise, for a gap whose start and length are [bound](super::Bound::border_gap_start) to a
	/// value. Bind both, since [`border_gap`](Self::border_gap) would give both a value: one that
	/// stays where it is is bound with one stop.
	#[must_use]
	fn border_gap_edge(mut self, edge: Edge) -> Self {
		self.style().border_gap_edge = Some(edge);
		self
	}

	/// Show the drawing of an `img`, an `svg` or a canvas mirrored where the window is laid out from
	/// right to left, as Android shows a drawable that is `autoMirrored`. It is for a drawing with a
	/// direction, as an arrow that points back or a bar that fills has, and most have none: a logo, a
	/// photo, a clock or a check mark is the same either way. It does nothing for other elements, or
	/// for the element's own background, border and corners, which
	/// [are mirrored](super::LayoutDirection) without it.
	#[must_use]
	fn auto_mirrored(mut self) -> Self {
		self.style().auto_mirrored = Some(true);
		self
	}

	/// Sets the space added between the letters of this element's text: a length, or a fraction
	/// of the text's size. A length in pixels or rems grows with the text as the system's font scale
	/// does, as a letter spacing in sp does.
	///
	/// This value cascades to its child elements.
	#[must_use]
	fn letter_spacing(mut self, spacing: impl Into<DefiniteLength>) -> Self {
		self.text_style().letter_spacing = Some(spacing.into());
		self
	}

	/// Fills this element's border with `brush` in the place of its color, over the element's whole
	/// box, so that it lines up with a brush given to [`bg`](Styled::bg).
	/// [`relative_to`](Brush::relative_to) gives the brush another box, from the element's top left.
	/// The border is as wide as [`border_1`](Styled::border_1) and its like say.
	///
	/// A [`border_color`](Styled::border_color) given after the brush is drawn over it. A hover,
	/// focus or press style shows no brush, and leaves the border as it is.
	#[must_use]
	fn border_brush(mut self, brush: impl Into<Brush>) -> Self {
		let brush = brush.into();
		let color = brush.solid();
		let style = self.style();
		style.border_color = Some(color.unwrap_or_else(transparent_black));
		if color.is_none() {
			style.border_brush = Some(brush);
		}
		self
	}

	/// Fills the letters of this element's text with `brush` in the place of its color, as CSS's
	/// `background-clip: text` does, over the box of each text: the width that it is laid out in,
	/// by the height of its lines. [`relative_to`](Brush::relative_to) gives the brush another box,
	/// from the text's top left.
	///
	/// The brush takes the place of a color given before it, here or on an element around this one,
	/// of which only the opacity is kept, and a [`text_color`](Styled::text_color) given after it
	/// takes the brush's place. A part of a [`StyledText`](crate::StyledText) whose highlight has a
	/// color is drawn in it, and one whose highlight has a [brush](crate::HighlightStyle::brush) is
	/// filled with that over its own box.
	///
	/// This value cascades to its child elements. A [`text_input`](super::text_input) and an
	/// [`svg`](crate::svg) are drawn in the color.
	#[must_use]
	fn text_brush(mut self, brush: impl Into<Brush>) -> Self {
		let brush = brush.into();
		if let Some(color) = brush.solid() {
			return self.text_color(color);
		}
		self.text_style().brush = Some(Some(brush));
		self
	}

	/// Sets the values of the axes of this element's variable font but its weight, which
	/// [`font_weight`](Styled::font_weight) gives. A run of the text in another font or weight
	/// is drawn with them too.
	///
	/// This value cascades to its child elements.
	#[must_use]
	fn font_variations(mut self, variations: FontVariations) -> Self {
		self.text_style().font_variations = Some(variations);
		self
	}
}

impl<E: Styled> StyledExt for E {}

/// What the [blur](StyledExt::blur) of an element reads past the element's edges, as Android's
/// `Shader.TileMode` says.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TileMode {
	/// Transparency, so the element fades out toward its edges.
	#[default]
	Decal,
	/// The color at the nearest edge, so the element's edges keep their opacity.
	Clamp,
	/// The element again, beside itself.
	Repeat,
	/// The element again, beside itself and mirrored.
	Mirror,
}
