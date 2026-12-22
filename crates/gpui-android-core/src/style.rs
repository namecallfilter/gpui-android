// Adapted from gpui 0.3.0, `src/style.rs`.

#![expect(
	clippy::pedantic,
	clippy::doc_paragraphs_missing_punctuation,
	reason = "vendored from GPUI; kept close to upstream"
)]

use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::{iter, mem, option};

use gpui_util::collections::FxHashSet;
use refineable::Refineable;
use serde::{Deserialize, Serialize};

use crate::android::{
	BlendMode, Brush, ColorFilter, Edge, FontVariations, Hyphens, LineBreak, TextDirection,
	TextShadow, TileMode,
};
use crate::{
	AbsoluteLength, Background, BorderStyle, Bounds, Corners, CornersRefinement, CursorStyle,
	DefiniteLength, DevicePixels, Edges, EdgesRefinement, Font, FontFallbacks, FontFeatures,
	FontStyle, FontWeight, GridLocation, Hsla, Length, Pixels, Point, PointRefinement, Rgba,
	SharedString, Size, SizeRefinement, Styled, TextRun, black, phi, point, px, rems, size,
};

/// How to fit the image into the bounds of the element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectFit {
	/// The image will be stretched to fill the bounds of the element.
	Fill,
	/// The image will be scaled to fit within the bounds of the element.
	Contain,
	/// The image will be scaled to cover the bounds of the element.
	Cover,
	/// The image will be scaled down to fit within the bounds of the element.
	ScaleDown,
	/// The image will maintain its original size.
	None,
}

impl ObjectFit {
	/// Get the bounds of the image within the given bounds.
	pub fn get_bounds(
		&self, bounds: Bounds<Pixels>, image_size: Size<DevicePixels>,
	) -> Bounds<Pixels> {
		let image_size = image_size.map(|dimension| Pixels::from(u32::from(dimension)));
		let image_ratio = image_size.width / image_size.height;
		let bounds_ratio = bounds.size.width / bounds.size.height;

		match self {
			ObjectFit::Fill => bounds,
			ObjectFit::Contain => {
				let new_size = if bounds_ratio > image_ratio {
					size(
						image_size.width * (bounds.size.height / image_size.height),
						bounds.size.height,
					)
				} else {
					size(
						bounds.size.width,
						image_size.height * (bounds.size.width / image_size.width),
					)
				};

				Bounds {
					origin: point(
						bounds.origin.x + (bounds.size.width - new_size.width) / 2.0,
						bounds.origin.y + (bounds.size.height - new_size.height) / 2.0,
					),
					size: new_size,
				}
			}
			ObjectFit::ScaleDown => {
				if image_size.width > bounds.size.width || image_size.height > bounds.size.height {
					let new_size = if bounds_ratio > image_ratio {
						size(
							image_size.width * (bounds.size.height / image_size.height),
							bounds.size.height,
						)
					} else {
						size(
							bounds.size.width,
							image_size.height * (bounds.size.width / image_size.width),
						)
					};

					Bounds {
						origin: point(
							bounds.origin.x + (bounds.size.width - new_size.width) / 2.0,
							bounds.origin.y + (bounds.size.height - new_size.height) / 2.0,
						),
						size: new_size,
					}
				} else {
					let original_size = size(image_size.width, image_size.height);
					Bounds {
						origin: point(
							bounds.origin.x + (bounds.size.width - original_size.width) / 2.0,
							bounds.origin.y + (bounds.size.height - original_size.height) / 2.0,
						),
						size: original_size,
					}
				}
			}
			ObjectFit::Cover => {
				let new_size = if bounds_ratio > image_ratio {
					size(
						bounds.size.width,
						image_size.height * (bounds.size.width / image_size.width),
					)
				} else {
					size(
						image_size.width * (bounds.size.height / image_size.height),
						bounds.size.height,
					)
				};

				Bounds {
					origin: point(
						bounds.origin.x + (bounds.size.width - new_size.width) / 2.0,
						bounds.origin.y + (bounds.size.height - new_size.height) / 2.0,
					),
					size: new_size,
				}
			}
			ObjectFit::None => Bounds {
				origin: bounds.origin,
				size: image_size,
			},
		}
	}
}

/// The minimum size of a column or row in a grid layout
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub enum GridTemplateMinSize {
	/// The column or row size may be 0
	#[default]
	Zero,
	/// The column or row size can be determined by the min content
	MinContent,
	/// The column or row size can be determined by the max content
	MaxContent,
}

/// A simplified representation of the grid-template-* value
#[derive(
	Copy, Clone, Refineable, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize,
)]
pub struct GridTemplate {
	/// How this template directive should be repeated
	pub repeat: u16,
	/// The minimum size in the repeat(<>, minmax(_, 1fr)) equation
	pub min_size: GridTemplateMinSize,
}

/// The CSS styling that can be applied to an element via the `Styled` trait
#[derive(Clone, Refineable, Debug)]
#[refineable(Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
	/// What layout strategy should be used?
	pub display: Display,

	/// Should the element be painted on screen?
	pub visibility: Visibility,

	/// How children overflowing their container should affect layout
	#[refineable]
	pub overflow: Point<Overflow>,
	/// How much space (in points) should be reserved for the scrollbars of `Overflow::Scroll` and `Overflow::Auto` nodes.
	pub scrollbar_width: AbsoluteLength,
	/// Whether both x and y axis should be scrollable at the same time.
	pub allow_concurrent_scroll: bool,
	/// Whether scrolling should be restricted to the axis indicated by the mouse wheel.
	///
	/// This means that:
	/// - The mouse wheel alone will only ever scroll the Y axis.
	/// - Holding `Shift` and using the mouse wheel will scroll the X axis.
	///
	/// ## Motivation
	///
	/// On the web when scrolling with the mouse wheel, scrolling up and down will always scroll the Y axis, even when
	/// the mouse is over a horizontally-scrollable element.
	///
	/// The only way to scroll horizontally is to hold down `Shift` while scrolling, which then changes the scroll axis
	/// to the X axis.
	///
	/// Currently, GPUI operates differently from the web in that it will scroll an element in either the X or Y axis
	/// when scrolling with just the mouse wheel. This causes problems when scrolling in a vertical list that contains
	/// horizontally-scrollable elements, as when you get to the horizontally-scrollable elements the scroll will be
	/// hijacked.
	///
	/// Ideally we would match the web's behavior and not have a need for this, but right now we're adding this opt-in
	/// style property to limit the potential blast radius.
	pub restrict_scroll_to_axis: bool,

	/// What should the `position` value of this struct use as a base offset?
	pub position: Position,
	/// How should the position of this element be tweaked relative to the layout defined?
	#[refineable]
	pub inset: Edges<Length>,

	/// Sets the initial size of the item
	#[refineable]
	pub size: Size<Length>,
	/// Controls the minimum size of the item
	#[refineable]
	pub min_size: Size<Length>,
	/// Controls the maximum size of the item
	#[refineable]
	pub max_size: Size<Length>,
	/// Sets the preferred aspect ratio for the item. The ratio is calculated as width divided by height.
	pub aspect_ratio: Option<f32>,

	/// How large should the margin be on each side?
	#[refineable]
	pub margin: Edges<Length>,
	/// How large should the padding be on each side?
	#[refineable]
	pub padding: Edges<DefiniteLength>,
	/// How large should the border be on each side?
	#[refineable]
	pub border_widths: Edges<AbsoluteLength>,

	/// How this node's children are aligned in the cross/block axis?
	pub align_items: Option<AlignItems>,
	/// How this node should be aligned in the cross/block axis. Falls back to the parent's [`AlignItems`] if not set
	pub align_self: Option<AlignSelf>,
	/// How content contained within this item should be aligned in the cross/block axis
	pub align_content: Option<AlignContent>,
	/// How content contained within this item should be aligned in the main/inline axis
	pub justify_content: Option<JustifyContent>,
	/// How large should the gaps between items in a flex container be?
	#[refineable]
	pub gap: Size<DefiniteLength>,

	/// Which direction does the main axis flow in?
	pub flex_direction: FlexDirection,
	/// Should elements wrap, or stay in a single line?
	pub flex_wrap: FlexWrap,
	/// Sets the initial main axis size of the item
	pub flex_basis: Length,
	/// The relative rate at which this item grows when it is expanding to fill space, 0.0 is the default value, and this value must be positive.
	pub flex_grow: f32,
	/// The relative rate at which this item shrinks when it is contracting to fit into space, 1.0 is the default value, and this value must be positive.
	pub flex_shrink: f32,

	/// The fill color of this element
	pub background: Option<Fill>,

	/// The border color of this element
	pub border_color: Option<Hsla>,

	/// What the border of this element is filled with, under its color, as
	/// [`StyledExt::border_brush`](crate::android::StyledExt::border_brush) says.
	pub border_brush: Option<Brush>,

	/// The border style of this element
	pub border_style: BorderStyle,

	/// The radius of the corners of this element
	#[refineable]
	pub corner_radii: Corners<AbsoluteLength>,

	/// Box shadow of the element
	pub box_shadow: Vec<BoxShadow>,

	/// The text style of this element
	#[refineable]
	pub text: TextStyleRefinement,

	/// The mouse cursor style shown when the mouse pointer is over an element.
	pub mouse_cursor: Option<CursorStyle>,

	/// The opacity of this element
	pub opacity: Option<f32>,

	/// The grid columns of this element
	/// Roughly equivalent to the Tailwind `grid-cols-<number>`
	pub grid_cols: Option<GridTemplate>,

	/// The row span of this element
	/// Equivalent to the Tailwind `grid-rows-<number>`
	pub grid_rows: Option<GridTemplate>,

	/// The grid location of this element
	pub grid_location: Option<GridLocation>,

	/// How far from where it is laid out the element is drawn, along each axis. A fraction is of
	/// the element's own size.
	#[refineable]
	pub translate: Point<DefiniteLength>,

	/// How many times its size the element is drawn along each axis, about its center.
	#[refineable]
	pub scale: Size<f32>,

	/// How far the element is turned about its center, in degrees clockwise.
	pub rotate: f32,

	/// How far above its parent the element is, which casts a shadow under it.
	pub elevation: Pixels,

	/// The standard deviation of the blur that the element is drawn with.
	pub blur: Pixels,

	/// What the element's blur reads past the element's edges.
	pub blur_tile_mode: TileMode,

	/// What the element and what is in it are kept only as opaque as.
	pub mask_brush: Option<Brush>,

	/// Whether the element and what is in it are drawn as one picture.
	pub layer: bool,

	/// What each color of the element and what is in it is changed to.
	pub color_filter: Option<ColorFilter>,

	/// How the element is combined with what is under it.
	pub blend_mode: BlendMode,

	/// The color of the thumb of the element's scrollbar, if it scrolls, in place of the color of
	/// the Activity's theme.
	pub scrollbar_color: Option<Hsla>,

	/// Whether the element's border is an overlay, which is drawn as a border is but takes no room
	/// in layout.
	pub border_overlay: bool,

	/// The edge of the element's border that has a gap of `border_gap_length`.
	pub border_gap_edge: Edge,

	/// How far along its edge, from the edge's left or top end, the gap in the element's border
	/// starts.
	pub border_gap_start: AbsoluteLength,

	/// How long the gap in the element's border is.
	pub border_gap_length: AbsoluteLength,

	/// Whether the image, SVG or canvas that the element shows is mirrored where the window is laid
	/// out from right to left.
	pub auto_mirrored: bool,
}

impl Styled for StyleRefinement {
	fn style(&mut self) -> &mut StyleRefinement {
		self
	}
}

impl StyleRefinement {
	/// The grid location of this element
	pub fn grid_location_mut(&mut self) -> &mut GridLocation {
		self.grid_location.get_or_insert_default()
	}
}

/// The value of the visibility property, similar to the CSS property `visibility`
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Visibility {
	/// The element should be drawn as normal.
	#[default]
	Visible,
	/// The element should not be drawn, but should still take up space in the layout.
	Hidden,
}

/// The possible values of the box-shadow property
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoxShadow {
	/// What color should the shadow have?
	pub color: Hsla,
	/// How should it be offset from its element?
	pub offset: Point<Pixels>,
	/// How much should the shadow be blurred?
	pub blur_radius: Pixels,
	/// How much should the shadow spread?
	pub spread_radius: Pixels,
	/// Whether this is an inset shadow (drawn inside the element's bounds).
	pub inset: bool,
}

impl BoxShadow {
	/// Creates a new [`BoxShadow`] with the given offset and color, matching the order
	/// of the CSS `box-shadow` property. Use the builder methods to set blur radius,
	/// spread radius, and inset.
	#[must_use]
	pub fn new(offset_x: Pixels, offset_y: Pixels, color: Hsla) -> Self {
		Self {
			color,
			offset: point(offset_x, offset_y),
			blur_radius: px(0.),
			spread_radius: px(0.),
			inset: false,
		}
	}

	/// Sets the shadow blur radius.
	#[must_use]
	pub fn blur_radius(mut self, blur_radius: Pixels) -> Self {
		self.blur_radius = blur_radius;
		self
	}

	/// Sets the shadow spread radius.
	#[must_use]
	pub fn spread_radius(mut self, spread_radius: Pixels) -> Self {
		self.spread_radius = spread_radius;
		self
	}

	/// Marks the shadow as inset (drawn inside the element's bounds).
	#[must_use]
	pub fn inset(mut self) -> Self {
		self.inset = true;
		self
	}
}

/// How to handle whitespace in text
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhiteSpace {
	/// Normal line wrapping when text overflows the width of the element
	#[default]
	Normal,
	/// No line wrapping, text will overflow the width of the element
	Nowrap,
}

/// How to truncate text that overflows the width of the element
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextOverflow {
	/// Truncate the text at the end when it doesn't fit, and represent this truncation by
	/// displaying the provided string (e.g., "very long te…").
	Truncate(SharedString),
	/// Truncate the text at the start when it doesn't fit, and represent this truncation by
	/// displaying the provided string at the beginning (e.g., "…ong text here").
	/// Typically more adequate for file paths where the end is more important than the beginning.
	TruncateStart(SharedString),
	/// Truncate the text in the middle when it doesn't fit, preserving both the start and end
	/// of the string (e.g., "long fi…name.rs"). Useful for filenames where both the prefix
	/// and the extension are important context.
	TruncateMiddle(SharedString),
}

/// How to align text within the element
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
	/// Align the text to the left of the element
	#[default]
	Left,

	/// Center the text within the element
	Center,

	/// Align the text to the right of the element
	Right,

	/// Align the text to the left of the element, and widen the spaces of each line but the last of
	/// a paragraph so that it fills the element, too.
	Justify,
}

/// The properties that can be used to style text in GPUI
#[derive(Refineable, Clone, Debug, PartialEq)]
#[refineable(Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
	/// The color of the text
	pub color: Hsla,

	/// The font family to use
	pub font_family: SharedString,

	/// The font features to use
	pub font_features: FontFeatures,

	/// The values of the axes of a variable font but its weight.
	pub font_variations: FontVariations,

	/// The fallback fonts to use
	pub font_fallbacks: Option<FontFallbacks>,

	/// The font size to use, in pixels or rems.
	pub font_size: AbsoluteLength,

	/// The line height to use, in pixels or fractions
	pub line_height: DefiniteLength,

	/// The font weight, e.g. bold
	pub font_weight: FontWeight,

	/// The font style, e.g. italic
	pub font_style: FontStyle,

	/// The background color of the text
	pub background_color: Option<Hsla>,

	/// The underline style of the text
	pub underline: Option<UnderlineStyle>,

	/// The strikethrough style of the text
	pub strikethrough: Option<StrikethroughStyle>,

	/// How to handle whitespace in the text
	pub white_space: WhiteSpace,

	/// The text should be truncated if it overflows the width of the element
	pub text_overflow: Option<TextOverflow>,

	/// How the text should be aligned within the element
	pub text_align: TextAlign,

	/// The number of lines to display before truncating the text
	pub line_clamp: Option<usize>,

	/// The space added between letters, in pixels or rems or as a fraction of the font size.
	pub letter_spacing: DefiniteLength,

	/// Which way the paragraphs of the text are read
	pub text_direction: TextDirection,

	/// Whether a line of the text can end within a word
	pub hyphens: Hyphens,

	/// How the lines of a paragraph are chosen
	pub line_break: LineBreak,

	/// What the letters are filled with in the place of the color, of which only the opacity is
	/// kept, as [`StyledExt::text_brush`](crate::android::StyledExt::text_brush) says.
	// By any other name than `Option` alone, `Refineable` lets a refinement clear the field, as a
	// color given after a brush does.
	pub brush: option::Option<Brush>,
}

impl Default for TextStyle {
	fn default() -> Self {
		TextStyle {
			color: black(),
			font_family: "sans-serif".into(),
			font_features: FontFeatures::default(),
			font_variations: FontVariations::default(),
			font_fallbacks: None,
			font_size: rems(1.).into(),
			line_height: phi(),
			font_weight: FontWeight::default(),
			font_style: FontStyle::default(),
			background_color: None,
			underline: None,
			strikethrough: None,
			white_space: WhiteSpace::Normal,
			text_overflow: None,
			text_align: TextAlign::default(),
			line_clamp: None,
			letter_spacing: px(0.).into(),
			text_direction: TextDirection::default(),
			hyphens: Hyphens::default(),
			line_break: LineBreak::default(),
			brush: None,
		}
	}
}

impl TextStyle {
	/// Create a new text style with the given highlighting applied.
	pub fn highlight(mut self, style: impl Into<HighlightStyle>) -> Self {
		let style = style.into();
		if let Some(weight) = style.font_weight {
			self.font_weight = weight;
		}
		if let Some(style) = style.font_style {
			self.font_style = style;
		}

		if let Some(color) = style.color {
			self.color = self.color.blend(color);
			self.brush = None;
		}

		if let Some(brush) = style.brush {
			self.brush = Some(brush);
		}

		if let Some(factor) = style.fade_out {
			self.color.fade_out(factor);
		}

		if let Some(background_color) = style.background_color {
			self.background_color = Some(background_color);
		}

		if let Some(underline) = style.underline {
			self.underline = Some(underline);
		}

		if let Some(strikethrough) = style.strikethrough {
			self.strikethrough = Some(strikethrough);
		}

		self
	}

	/// Get the font configured for this text style.
	pub fn font(&self) -> Font {
		Font {
			family: self.font_family.clone(),
			features: self.font_features.clone(),
			fallbacks: self.font_fallbacks.clone(),
			weight: self.font_weight,
			style: self.font_style,
		}
	}

	/// Returns the rounded line height in pixels.
	pub fn line_height_in_pixels(&self, rem_size: Pixels) -> Pixels {
		self.line_height.to_pixels(self.font_size, rem_size).round()
	}

	/// Convert this text style into a [`TextRun`], for the given length of the text.
	pub fn to_run(&self, len: usize) -> TextRun {
		TextRun {
			len,
			font: Font {
				family: self.font_family.clone(),
				features: self.font_features.clone(),
				fallbacks: self.font_fallbacks.clone(),
				weight: self.font_weight,
				style: self.font_style,
			},
			color: self.color,
			background_color: self.background_color,
			underline: self.underline,
			strikethrough: self.strikethrough,
			brush: self.brush.clone(),
			shadows: Vec::new(),
			font_size: None,
			baseline_shift: None,
			letter_spacing: None,
		}
	}
}

/// A highlight style to apply, similar to a `TextStyle` except
/// for a single font, uniformly sized and spaced text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HighlightStyle {
	/// The color of the text
	pub color: Option<Hsla>,

	/// The font weight, e.g. bold
	pub font_weight: Option<FontWeight>,

	/// The font style, e.g. italic
	pub font_style: Option<FontStyle>,

	/// The background color of the text
	pub background_color: Option<Hsla>,

	/// The underline style of the text
	pub underline: Option<UnderlineStyle>,

	/// The underline style of the text
	pub strikethrough: Option<StrikethroughStyle>,

	/// Similar to the CSS `opacity` property, this will cause the text to be less vibrant.
	pub fade_out: Option<f32>,

	/// What the letters are filled with in the place of the color, of which only the opacity is
	/// kept. Where the text has a [brush](TextStyle::brush), a highlight with no brush and no color
	/// leaves its part filled with that, and one with a color draws it in the color.
	pub brush: Option<Brush>,

	/// The shadows that the letters cast, the first over the others, as CSS's `text-shadow`
	/// lists them, which a [`StyledText`](crate::StyledText)'s highlights draw, and
	/// [`TextStyle::highlight`] leaves out of the style it makes.
	pub shadows: Vec<TextShadow>,

	/// The size of the letters, which a [`StyledText`](crate::StyledText)'s highlights give
	/// them, and [`TextStyle::highlight`] leaves out of the style it makes.
	pub font_size: Option<AbsoluteLength>,

	/// How far the letters are raised from the line's baseline, or lowered if it is negative, as
	/// a superscript or a subscript is, which a [`StyledText`](crate::StyledText)'s highlights
	/// give them, and [`TextStyle::highlight`] leaves out of the style it makes.
	pub baseline_shift: Option<AbsoluteLength>,

	/// The space added between the letters: a length, or a fraction of their size. A
	/// [`StyledText`](crate::StyledText)'s highlights give it them, and
	/// [`TextStyle::highlight`] leaves it out of the style it makes.
	pub letter_spacing: Option<DefiniteLength>,
}

impl Eq for HighlightStyle {}

impl Hash for HighlightStyle {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.color.hash(state);
		self.font_weight.hash(state);
		self.font_style.hash(state);
		self.background_color.hash(state);
		self.underline.hash(state);
		self.strikethrough.hash(state);
		state.write_u32(u32::from_be_bytes(
			self.fade_out.map(|f| f.to_be_bytes()).unwrap_or_default(),
		));
		self.brush.hash(state);
		self.shadows.hash(state);
		self.font_size.map(absolute_bits).hash(state);
		self.baseline_shift.map(absolute_bits).hash(state);
		self.letter_spacing
			.map(|spacing| match spacing {
				DefiniteLength::Absolute(length) => absolute_bits(length),
				DefiniteLength::Fraction(fraction) => (2, fraction.to_bits()),
			})
			.hash(state);
	}
}

/// What tells two lengths apart, for a hash.
fn absolute_bits(length: AbsoluteLength) -> (u8, u32) {
	match length {
		AbsoluteLength::Pixels(pixels) => (0, pixels.0.to_bits()),
		AbsoluteLength::Rems(rems) => (1, rems.0.to_bits()),
	}
}

impl Style {
	/// Returns true if the style is visible and the background is opaque.
	pub fn has_opaque_background(&self) -> bool {
		self.background
			.as_ref()
			.is_some_and(|fill| fill.color().is_some_and(|color| !color.is_transparent()))
	}

	/// Get the text style in this element style.
	pub fn text_style(&self) -> Option<&TextStyleRefinement> {
		if self.text.is_some() {
			Some(&self.text)
		} else {
			None
		}
	}
}

impl Default for Style {
	fn default() -> Self {
		Style {
			display: Display::Block,
			visibility: Visibility::Visible,
			overflow: Point {
				x: Overflow::Visible,
				y: Overflow::Visible,
			},
			allow_concurrent_scroll: false,
			restrict_scroll_to_axis: false,
			scrollbar_width: AbsoluteLength::default(),
			position: Position::Relative,
			inset: Edges::auto(),
			margin: Edges::<Length>::zero(),
			padding: Edges::<DefiniteLength>::zero(),
			border_widths: Edges::<AbsoluteLength>::zero(),
			size: Size::auto(),
			min_size: Size::auto(),
			max_size: Size::auto(),
			aspect_ratio: None,
			gap: Size::default(),
			align_items: None,
			align_self: None,
			align_content: None,
			justify_content: None,
			flex_direction: FlexDirection::Row,
			flex_wrap: FlexWrap::NoWrap,
			flex_grow: 0.0,
			flex_shrink: 1.0,
			flex_basis: Length::Auto,
			background: None,
			border_color: None,
			border_brush: None,
			border_style: BorderStyle::default(),
			corner_radii: Corners::default(),
			box_shadow: Default::default(),
			text: TextStyleRefinement::default(),
			mouse_cursor: None,
			opacity: None,
			grid_rows: None,
			grid_cols: None,
			grid_location: None,
			translate: Point::default(),
			scale: size(1., 1.),
			rotate: 0.,
			elevation: Pixels::ZERO,
			blur: Pixels::ZERO,
			blur_tile_mode: TileMode::Decal,
			mask_brush: None,
			layer: false,
			color_filter: None,
			blend_mode: BlendMode::SourceOver,
			scrollbar_color: None,
			border_overlay: false,
			border_gap_edge: Edge::default(),
			border_gap_start: AbsoluteLength::default(),
			border_gap_length: AbsoluteLength::default(),
			auto_mirrored: false,
		}
	}
}

/// The properties that can be applied to an underline.
#[derive(Refineable, Copy, Clone, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UnderlineStyle {
	/// The thickness of the underline.
	pub thickness: Pixels,

	/// The color of the underline.
	pub color: Option<Hsla>,

	/// Whether the underline should be wavy, like in a spell checker.
	pub wavy: bool,
}

/// The properties that can be applied to a strikethrough.
#[derive(Refineable, Copy, Clone, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StrikethroughStyle {
	/// The thickness of the strikethrough.
	pub thickness: Pixels,

	/// The color of the strikethrough.
	pub color: Option<Hsla>,
}

/// The kinds of fill that can be applied to a shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
	/// A solid color fill.
	Color(Background),
	/// A gradient or an image, over the element's box.
	Brush(Brush),
}

impl Fill {
	/// Unwrap this fill into a solid color, if it is one.
	///
	/// If the fill is not a solid color, this method returns `None`.
	pub fn color(&self) -> Option<Background> {
		match self {
			Fill::Color(color) => Some(*color),
			Fill::Brush(_) => None,
		}
	}
}

impl Default for Fill {
	fn default() -> Self {
		Self::Color(Background::default())
	}
}

impl From<Hsla> for Fill {
	fn from(color: Hsla) -> Self {
		Self::Color(color.into())
	}
}

impl From<Rgba> for Fill {
	fn from(color: Rgba) -> Self {
		Self::Color(color.into())
	}
}

impl From<Background> for Fill {
	fn from(background: Background) -> Self {
		Self::Color(background)
	}
}

/// A solid brush is a color.
impl From<Brush> for Fill {
	fn from(brush: Brush) -> Self {
		match brush.solid() {
			Some(color) => Self::from(color),
			None => Self::Brush(brush),
		}
	}
}

impl From<TextStyle> for HighlightStyle {
	fn from(other: TextStyle) -> Self {
		Self::from(&other)
	}
}

impl From<&TextStyle> for HighlightStyle {
	fn from(other: &TextStyle) -> Self {
		Self {
			color: Some(other.color),
			font_weight: Some(other.font_weight),
			font_style: Some(other.font_style),
			background_color: other.background_color,
			underline: other.underline,
			strikethrough: other.strikethrough,
			fade_out: None,
			brush: other.brush.clone(),
			shadows: Vec::new(),
			font_size: None,
			baseline_shift: None,
			letter_spacing: None,
		}
	}
}

impl HighlightStyle {
	/// Create a highlight style with just a color
	pub fn color(color: Hsla) -> Self {
		Self {
			color: Some(color),
			..Default::default()
		}
	}

	/// Blend this highlight style with another.
	/// Non-continuous properties, like font_weight and font_style, are overwritten.
	#[must_use]
	pub fn highlight(self, other: HighlightStyle) -> Self {
		let brush = match other.color {
			Some(_) => other.brush,
			None => other.brush.or(self.brush),
		};
		Self {
			color: other
				.color
				.map(|other_color| {
					if let Some(color) = self.color {
						color.blend(other_color)
					} else {
						other_color
					}
				})
				.or(self.color),
			font_weight: other.font_weight.or(self.font_weight),
			font_style: other.font_style.or(self.font_style),
			background_color: other.background_color.or(self.background_color),
			underline: other.underline.or(self.underline),
			strikethrough: other.strikethrough.or(self.strikethrough),
			fade_out: other
				.fade_out
				.map(|source_fade| {
					self.fade_out
						.map(|dest_fade| (dest_fade * (1. + source_fade)).clamp(0., 1.))
						.unwrap_or(source_fade)
				})
				.or(self.fade_out),
			brush,
			shadows: if other.shadows.is_empty() {
				self.shadows
			} else {
				other.shadows
			},
			font_size: other.font_size.or(self.font_size),
			baseline_shift: other.baseline_shift.or(self.baseline_shift),
			letter_spacing: other.letter_spacing.or(self.letter_spacing),
		}
	}
}

impl From<Hsla> for HighlightStyle {
	fn from(color: Hsla) -> Self {
		Self {
			color: Some(color),
			..Default::default()
		}
	}
}

impl From<FontWeight> for HighlightStyle {
	fn from(font_weight: FontWeight) -> Self {
		Self {
			font_weight: Some(font_weight),
			..Default::default()
		}
	}
}

impl From<FontStyle> for HighlightStyle {
	fn from(font_style: FontStyle) -> Self {
		Self {
			font_style: Some(font_style),
			..Default::default()
		}
	}
}

impl From<Rgba> for HighlightStyle {
	fn from(color: Rgba) -> Self {
		Self {
			color: Some(color.into()),
			..Default::default()
		}
	}
}

/// Combine and merge the highlights and ranges in the two iterators.
pub fn combine_highlights(
	a: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
	b: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
) -> impl Iterator<Item = (Range<usize>, HighlightStyle)> {
	let mut endpoints = Vec::new();
	let mut highlights = Vec::new();
	for (range, highlight) in a.into_iter().chain(b) {
		if !range.is_empty() {
			let highlight_id = highlights.len();
			endpoints.push((range.start, highlight_id, true));
			endpoints.push((range.end, highlight_id, false));
			highlights.push(highlight);
		}
	}
	endpoints.sort_unstable_by_key(|(position, ..)| *position);
	let mut endpoints = endpoints.into_iter().peekable();

	let mut active_styles: FxHashSet<usize> = FxHashSet::default();
	let mut ix = 0;
	iter::from_fn(move || {
		while let Some((endpoint_ix, highlight_id, is_start)) = endpoints.peek() {
			let prev_index = mem::replace(&mut ix, *endpoint_ix);
			if ix > prev_index && !active_styles.is_empty() {
				let current_style = active_styles
					.iter()
					.fold(HighlightStyle::default(), |acc, highlight_id| {
						acc.highlight(highlights[*highlight_id].clone())
					});
				return Some((prev_index..ix, current_style));
			}

			if *is_start {
				active_styles.insert(*highlight_id);
			} else {
				active_styles.remove(highlight_id);
			}
			endpoints.next();
		}
		None
	})
}

/// Used to control how child nodes are aligned.
/// For Flexbox it controls alignment in the cross axis
/// For Grid it controls alignment in the block axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/align-items)
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum AlignItems {
	/// Items are packed toward the start of the axis
	Start,
	/// Items are packed toward the end of the axis
	End,
	/// Items are packed towards the flex-relative start of the axis.
	///
	/// For flex containers with flex_direction RowReverse or ColumnReverse this is equivalent
	/// to End. In all other cases it is equivalent to Start.
	FlexStart,
	/// Items are packed towards the flex-relative end of the axis.
	///
	/// For flex containers with flex_direction RowReverse or ColumnReverse this is equivalent
	/// to Start. In all other cases it is equivalent to End.
	FlexEnd,
	/// Items are packed along the center of the cross axis
	Center,
	/// Items are aligned such as their baselines align
	Baseline,
	/// Stretch to fill the container
	Stretch,
}
/// Used to control how child nodes are aligned.
/// Does not apply to Flexbox, and will be ignored if specified on a flex container
/// For Grid it controls alignment in the inline axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/justify-items)
pub type JustifyItems = AlignItems;
/// Used to control how the specified node is aligned.
/// Overrides the parent Node's `AlignItems` property.
/// For Flexbox it controls alignment in the cross axis
/// For Grid it controls alignment in the block axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/align-self)
pub type AlignSelf = AlignItems;
/// Used to control how the specified node is aligned.
/// Overrides the parent Node's `JustifyItems` property.
/// Does not apply to Flexbox, and will be ignored if specified on a flex child
/// For Grid it controls alignment in the inline axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/justify-self)
pub type JustifySelf = AlignItems;

/// Sets the distribution of space between and around content items
/// For Flexbox it controls alignment in the cross axis
/// For Grid it controls alignment in the block axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/align-content)
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum AlignContent {
	/// Items are packed toward the start of the axis
	Start,
	/// Items are packed toward the end of the axis
	End,
	/// Items are packed towards the flex-relative start of the axis.
	///
	/// For flex containers with flex_direction RowReverse or ColumnReverse this is equivalent
	/// to End. In all other cases it is equivalent to Start.
	FlexStart,
	/// Items are packed towards the flex-relative end of the axis.
	///
	/// For flex containers with flex_direction RowReverse or ColumnReverse this is equivalent
	/// to Start. In all other cases it is equivalent to End.
	FlexEnd,
	/// Items are centered around the middle of the axis
	Center,
	/// Items are stretched to fill the container
	Stretch,
	/// The first and last items are aligned flush with the edges of the container (no gap)
	/// The gap between items is distributed evenly.
	SpaceBetween,
	/// The gap between the first and last items is exactly THE SAME as the gap between items.
	/// The gaps are distributed evenly
	SpaceEvenly,
	/// The gap between the first and last items is exactly HALF the gap between items.
	/// The gaps are distributed evenly in proportion to these ratios.
	SpaceAround,
}

/// Sets the distribution of space between and around content items
/// For Flexbox it controls alignment in the main axis
/// For Grid it controls alignment in the inline axis
///
/// [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/justify-content)
pub type JustifyContent = AlignContent;

/// Sets the layout used for the children of this node.
///
/// Defaults to [`Display::Flex`].
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum Display {
	/// The children will follow the block layout algorithm
	Block,
	/// The children will follow the flexbox layout algorithm
	#[default]
	Flex,
	/// The children will follow the CSS Grid layout algorithm
	Grid,
	/// The children will not be laid out, and will follow absolute positioning
	None,
}

/// Controls whether flex items are forced onto one line or can wrap onto multiple lines.
///
/// Defaults to [`FlexWrap::NoWrap`]
///
/// [Specification](https://www.w3.org/TR/css-flexbox-1/#flex-wrap-property)
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum FlexWrap {
	/// Items will not wrap and stay on a single line
	#[default]
	NoWrap,
	/// Items will wrap according to this item's [`FlexDirection`]
	Wrap,
	/// Items will wrap in the opposite direction to this item's [`FlexDirection`]
	WrapReverse,
}

/// The direction of the flexbox layout main axis.
///
/// There are always two perpendicular layout axes: main (or primary) and cross (or secondary).
/// Adding items will cause them to be positioned adjacent to each other along the main axis.
/// By varying this value throughout your tree, you can create complex axis-aligned layouts.
///
/// Items are always aligned relative to the cross axis, and justified relative to the main axis.
///
/// The default behavior is [`FlexDirection::Row`].
///
/// [Specification](https://www.w3.org/TR/css-flexbox-1/#flex-direction-property)
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum FlexDirection {
	/// Defines +x as the main axis
	///
	/// Items will be added from left to right in a row.
	#[default]
	Row,
	/// Defines +y as the main axis
	///
	/// Items will be added from top to bottom in a column.
	Column,
	/// Defines -x as the main axis
	///
	/// Items will be added from right to left in a row.
	RowReverse,
	/// Defines -y as the main axis
	///
	/// Items will be added from bottom to top in a column.
	ColumnReverse,
}

/// How children overflowing their container should affect layout
///
/// In CSS the primary effect of this property is to control whether contents of a parent container that overflow that container should
/// be displayed anyway, be clipped, or trigger the container to become a scroll container. However it also has secondary effects on layout,
/// the main ones being:
///
///   - The automatic minimum size Flexbox/CSS Grid items with non-`Visible` overflow is `0` rather than being content based
///   - `Overflow::Scroll` nodes have space in the layout reserved for a scrollbar (width controlled by the `scrollbar_width` property)
///
/// In Taffy, we only implement the layout related secondary effects as we are not concerned with drawing/painting. The amount of space reserved for
/// a scrollbar is controlled by the `scrollbar_width` property. If this is `0` then `Scroll` behaves identically to `Hidden`.
///
/// <https://developer.mozilla.org/en-US/docs/Web/CSS/overflow>
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum Overflow {
	/// The automatic minimum size of this node as a flexbox/grid item should be based on the size of its content.
	/// Content that overflows this node *should* contribute to the scroll region of its parent.
	#[default]
	Visible,
	/// The automatic minimum size of this node as a flexbox/grid item should be based on the size of its content.
	/// Content that overflows this node should *not* contribute to the scroll region of its parent.
	Clip,
	/// The automatic minimum size of this node as a flexbox/grid item should be `0`.
	/// Content that overflows this node should *not* contribute to the scroll region of its parent.
	Hidden,
	/// The automatic minimum size of this node as a flexbox/grid item should be `0`. Additionally, space should be reserved
	/// for a scrollbar. The amount of space reserved is controlled by the `scrollbar_width` property.
	/// Content that overflows this node should *not* contribute to the scroll region of its parent.
	Scroll,
}

/// The positioning strategy for this item.
///
/// This controls both how the origin is determined for the [`Style::position`] field,
/// and whether or not the item will be controlled by flexbox's layout algorithm.
///
/// WARNING: this enum follows the behavior of [CSS's `position` property](https://developer.mozilla.org/en-US/docs/Web/CSS/position),
/// which can be unintuitive.
///
/// [`Position::Relative`] is the default value, in contrast to the default behavior in CSS.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
// Copy of taffy::style type of the same name, to derive JsonSchema.
pub enum Position {
	/// The offset is computed relative to the final position given by the layout algorithm.
	/// Offsets do not affect the position of any other items; they are effectively a correction factor applied at the end.
	#[default]
	Relative,
	/// The offset is computed relative to this item's closest positioned ancestor, if any.
	/// Otherwise, it is placed relative to the origin.
	/// No space is created for the item in the page layout, and its size will not be altered.
	///
	/// WARNING: to opt-out of layouting entirely, you must use [`Display::None`] instead on your [`Style`] object.
	Absolute,
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{blue, green, px, red, yellow};

	#[test]
	fn test_basic_highlight_style_combination() {
		let style_a = HighlightStyle::default();
		let style_b = HighlightStyle::default();
		let style_a = style_a.highlight(style_b);
		assert_eq!(
			style_a,
			HighlightStyle::default(),
			"Combining empty styles should not produce a non-empty style."
		);

		let style_b = HighlightStyle {
			color: Some(red()),
			strikethrough: Some(StrikethroughStyle {
				thickness: px(2.),
				color: Some(blue()),
			}),
			fade_out: Some(0.),
			font_style: Some(FontStyle::Italic),
			font_weight: Some(FontWeight(300.)),
			background_color: Some(yellow()),
			underline: Some(UnderlineStyle {
				thickness: px(2.),
				color: Some(red()),
				wavy: true,
			}),
			brush: None,
			shadows: Vec::new(),
			font_size: None,
			baseline_shift: None,
			letter_spacing: None,
		};
		let expected_style = style_b.clone();

		let style_a = style_a.highlight(style_b.clone());
		assert_eq!(
			style_a, expected_style,
			"Blending an empty style with another style should return the other style"
		);

		let style_b = style_b.highlight(Default::default());
		assert_eq!(
			style_b, expected_style,
			"Blending a style with an empty style should not change the style."
		);

		let style_c = expected_style;

		let style_d = HighlightStyle {
			color: Some(blue().alpha(0.7)),
			strikethrough: Some(StrikethroughStyle {
				thickness: px(4.),
				color: Some(crate::red()),
			}),
			fade_out: Some(0.),
			font_style: Some(FontStyle::Oblique),
			font_weight: Some(FontWeight(800.)),
			background_color: Some(green()),
			underline: Some(UnderlineStyle {
				thickness: px(4.),
				color: None,
				wavy: false,
			}),
			brush: None,
			shadows: Vec::new(),
			font_size: None,
			baseline_shift: None,
			letter_spacing: None,
		};

		let expected_style = HighlightStyle {
			color: Some(red().blend(blue().alpha(0.7))),
			strikethrough: Some(StrikethroughStyle {
				thickness: px(4.),
				color: Some(red()),
			}),
			fade_out: Some(0.),
			font_style: Some(FontStyle::Oblique),
			font_weight: Some(FontWeight(800.)),
			background_color: Some(green()),
			underline: Some(UnderlineStyle {
				thickness: px(4.),
				color: None,
				wavy: false,
			}),
			brush: None,
			shadows: Vec::new(),
			font_size: None,
			baseline_shift: None,
			letter_spacing: None,
		};

		let style_c = style_c.highlight(style_d);
		assert_eq!(
			style_c, expected_style,
			"Blending styles should blend properties where possible and override all others"
		);
	}

	#[test]
	fn test_text_style_refinement() {
		let mut style = Style::default();
		style.refine(&StyleRefinement::default().text_size(px(20.0)));
		style.refine(&StyleRefinement::default().font_weight(FontWeight::SEMIBOLD));

		assert_eq!(
			Some(AbsoluteLength::from(px(20.0))),
			style.text_style().unwrap().font_size
		);

		assert_eq!(
			Some(FontWeight::SEMIBOLD),
			style.text_style().unwrap().font_weight
		);
	}

	#[test]
	fn test_combine_highlights() {
		assert_eq!(
			combine_highlights(
				[
					(0..5, green().into()),
					(4..10, FontWeight::BOLD.into()),
					(15..20, yellow().into()),
				],
				[
					(2..6, FontStyle::Italic.into()),
					(1..3, blue().into()),
					(21..23, red().into()),
				]
			)
			.collect::<Vec<_>>(),
			[
				(0..1, HighlightStyle {
					color: Some(green()),
					..Default::default()
				}),
				(1..2, HighlightStyle {
					color: Some(blue()),
					..Default::default()
				}),
				(2..3, HighlightStyle {
					color: Some(blue()),
					font_style: Some(FontStyle::Italic),
					..Default::default()
				}),
				(3..4, HighlightStyle {
					color: Some(green()),
					font_style: Some(FontStyle::Italic),
					..Default::default()
				}),
				(4..5, HighlightStyle {
					color: Some(green()),
					font_weight: Some(FontWeight::BOLD),
					font_style: Some(FontStyle::Italic),
					..Default::default()
				}),
				(5..6, HighlightStyle {
					font_weight: Some(FontWeight::BOLD),
					font_style: Some(FontStyle::Italic),
					..Default::default()
				}),
				(6..10, HighlightStyle {
					font_weight: Some(FontWeight::BOLD),
					..Default::default()
				}),
				(15..20, HighlightStyle {
					color: Some(yellow()),
					..Default::default()
				}),
				(21..23, HighlightStyle {
					color: Some(red()),
					..Default::default()
				})
			]
		);
	}
}
