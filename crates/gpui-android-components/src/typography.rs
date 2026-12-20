// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Typography.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TypographyTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TypeScaleTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TypefaceTokens.kt`.
//
// Copyright 2021 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's type scale.

use gpui::{FontWeight, Pixels, Styled, px};

/// The Material Design type scale includes a range of contrasting styles that support the needs of
/// your product and its content.
///
/// Use typography to make writing legible and beautiful. Material's default type scale includes
/// contrasting and flexible styles to support a wide range of use cases.
///
/// The type scale is a combination of fifteen styles that are supported by the type system. It
/// contains reusable categories of text, each with an intended application and meaning.
///
/// The emphasized versions of the baseline styles add dynamism and personality to the baseline
/// styles. It can be used to further stylize select pieces of text. The emphasized states have
/// pragmatic uses, such as creating clearer division of content and drawing users' eyes to relevant
/// material.
///
/// To learn more about typography, see
/// [Material Design typography](https://m3.material.io/styles/typography/overview).
#[derive(Debug, Clone, PartialEq)]
pub struct Typography {
	/// `display_large` is the largest display text.
	pub display_large: TypeStyle,
	/// `display_medium` is the second largest display text.
	pub display_medium: TypeStyle,
	/// `display_small` is the smallest display text.
	pub display_small: TypeStyle,
	/// `headline_large` is the largest headline, reserved for short, important text or numerals.
	/// For headlines, you can choose an expressive font, such as a display, handwritten, or script
	/// style. These unconventional font designs have details and intricacy that help attract the
	/// eye.
	pub headline_large: TypeStyle,
	/// `headline_medium` is the second largest headline, reserved for short, important text or
	/// numerals. For headlines, you can choose an expressive font, such as a display, handwritten,
	/// or script style. These unconventional font designs have details and intricacy that help
	/// attract the eye.
	pub headline_medium: TypeStyle,
	/// `headline_small` is the smallest headline, reserved for short, important text or numerals.
	/// For headlines, you can choose an expressive font, such as a display, handwritten, or script
	/// style. These unconventional font designs have details and intricacy that help attract the
	/// eye.
	pub headline_small: TypeStyle,
	/// `title_large` is the largest title, and is typically reserved for medium-emphasis text that
	/// is shorter in length. Serif or sans serif typefaces work well for subtitles.
	pub title_large: TypeStyle,
	/// `title_medium` is the second largest title, and is typically reserved for medium-emphasis
	/// text that is shorter in length. Serif or sans serif typefaces work well for subtitles.
	pub title_medium: TypeStyle,
	/// `title_small` is the smallest title, and is typically reserved for medium-emphasis text that
	/// is shorter in length. Serif or sans serif typefaces work well for subtitles.
	pub title_small: TypeStyle,
	/// `body_large` is the largest body, and is typically used for long-form writing as it works
	/// well for small text sizes. For longer sections of text, a serif or sans serif typeface is
	/// recommended.
	pub body_large: TypeStyle,
	/// `body_medium` is the second largest body, and is typically used for long-form writing as it
	/// works well for small text sizes. For longer sections of text, a serif or sans serif typeface
	/// is recommended.
	pub body_medium: TypeStyle,
	/// `body_small` is the smallest body, and is typically used for long-form writing as it works
	/// well for small text sizes. For longer sections of text, a serif or sans serif typeface is
	/// recommended.
	pub body_small: TypeStyle,
	/// `label_large` text is a call to action used in different types of buttons (such as text,
	/// outlined and contained buttons) and in tabs, dialogs, and cards. Button text is typically
	/// sans serif, using all caps text.
	pub label_large: TypeStyle,
	/// `label_medium` is one of the smallest font sizes. It is used sparingly to annotate imagery
	/// or to introduce a headline.
	pub label_medium: TypeStyle,
	/// `label_small` is one of the smallest font sizes. It is used sparingly to annotate imagery or
	/// to introduce a headline.
	pub label_small: TypeStyle,
	/// An emphasized version of [`display_large`](Self::display_large).
	pub display_large_emphasized: TypeStyle,
	/// An emphasized version of [`display_medium`](Self::display_medium).
	pub display_medium_emphasized: TypeStyle,
	/// An emphasized version of [`display_small`](Self::display_small).
	pub display_small_emphasized: TypeStyle,
	/// An emphasized version of [`headline_large`](Self::headline_large).
	pub headline_large_emphasized: TypeStyle,
	/// An emphasized version of [`headline_medium`](Self::headline_medium).
	pub headline_medium_emphasized: TypeStyle,
	/// An emphasized version of [`headline_small`](Self::headline_small).
	pub headline_small_emphasized: TypeStyle,
	/// An emphasized version of [`title_large`](Self::title_large).
	pub title_large_emphasized: TypeStyle,
	/// An emphasized version of [`title_medium`](Self::title_medium).
	pub title_medium_emphasized: TypeStyle,
	/// An emphasized version of [`title_small`](Self::title_small).
	pub title_small_emphasized: TypeStyle,
	/// An emphasized version of [`body_large`](Self::body_large).
	pub body_large_emphasized: TypeStyle,
	/// An emphasized version of [`body_medium`](Self::body_medium).
	pub body_medium_emphasized: TypeStyle,
	/// An emphasized version of [`body_small`](Self::body_small).
	pub body_small_emphasized: TypeStyle,
	/// An emphasized version of [`label_large`](Self::label_large).
	pub label_large_emphasized: TypeStyle,
	/// An emphasized version of [`label_medium`](Self::label_medium).
	pub label_medium_emphasized: TypeStyle,
	/// An emphasized version of [`label_small`](Self::label_small).
	pub label_small_emphasized: TypeStyle,
}

impl Default for Typography {
	/// Material's type scale, in the system's sans-serif typeface, which a text has unless it is
	/// given another.
	fn default() -> Self {
		Self {
			display_large: style(57., 64., FontWeight::NORMAL, -0.2),
			display_medium: style(45., 52., FontWeight::NORMAL, 0.),
			display_small: style(36., 44., FontWeight::NORMAL, 0.),
			headline_large: style(32., 40., FontWeight::NORMAL, 0.),
			headline_medium: style(28., 36., FontWeight::NORMAL, 0.),
			headline_small: style(24., 32., FontWeight::NORMAL, 0.),
			title_large: style(22., 28., FontWeight::NORMAL, 0.),
			title_medium: style(16., 24., FontWeight::MEDIUM, 0.2),
			title_small: style(14., 20., FontWeight::MEDIUM, 0.1),
			body_large: style(16., 24., FontWeight::NORMAL, 0.5),
			body_medium: style(14., 20., FontWeight::NORMAL, 0.2),
			body_small: style(12., 16., FontWeight::NORMAL, 0.4),
			label_large: style(14., 20., FontWeight::MEDIUM, 0.1),
			label_medium: style(12., 16., FontWeight::MEDIUM, 0.5),
			label_small: style(11., 16., FontWeight::MEDIUM, 0.5),
			display_large_emphasized: style(57., 64., FontWeight::MEDIUM, 0.),
			display_medium_emphasized: style(45., 52., FontWeight::MEDIUM, 0.),
			display_small_emphasized: style(36., 44., FontWeight::MEDIUM, 0.),
			headline_large_emphasized: style(32., 40., FontWeight::MEDIUM, 0.),
			headline_medium_emphasized: style(28., 36., FontWeight::MEDIUM, 0.),
			headline_small_emphasized: style(24., 32., FontWeight::MEDIUM, 0.),
			title_large_emphasized: style(22., 28., FontWeight::MEDIUM, 0.),
			title_medium_emphasized: style(16., 24., FontWeight::BOLD, 0.15),
			title_small_emphasized: style(14., 20., FontWeight::BOLD, 0.1),
			body_large_emphasized: style(16., 24., FontWeight::MEDIUM, 0.15),
			body_medium_emphasized: style(14., 20., FontWeight::MEDIUM, 0.25),
			body_small_emphasized: style(12., 16., FontWeight::MEDIUM, 0.4),
			label_large_emphasized: style(14., 20., FontWeight::BOLD, 0.1),
			label_medium_emphasized: style(12., 16., FontWeight::BOLD, 0.5),
			label_small_emphasized: style(11., 16., FontWeight::BOLD, 0.5),
		}
	}
}

impl Typography {
	/// This type scale with its display, headline and large title styles in the `brand` font
	/// family, and the rest in the `plain` one, as Material's brand and plain typefaces divide
	/// them.
	#[must_use]
	pub fn with_fonts(self, brand: &'static str, plain: &'static str) -> Self {
		let in_brand = |style: TypeStyle| TypeStyle {
			font_family: Some(brand),
			..style
		};
		let in_plain = |style: TypeStyle| TypeStyle {
			font_family: Some(plain),
			..style
		};
		Self {
			display_large: in_brand(self.display_large),
			display_medium: in_brand(self.display_medium),
			display_small: in_brand(self.display_small),
			headline_large: in_brand(self.headline_large),
			headline_medium: in_brand(self.headline_medium),
			headline_small: in_brand(self.headline_small),
			title_large: in_brand(self.title_large),
			title_medium: in_plain(self.title_medium),
			title_small: in_plain(self.title_small),
			body_large: in_plain(self.body_large),
			body_medium: in_plain(self.body_medium),
			body_small: in_plain(self.body_small),
			label_large: in_plain(self.label_large),
			label_medium: in_plain(self.label_medium),
			label_small: in_plain(self.label_small),
			display_large_emphasized: in_brand(self.display_large_emphasized),
			display_medium_emphasized: in_brand(self.display_medium_emphasized),
			display_small_emphasized: in_brand(self.display_small_emphasized),
			headline_large_emphasized: in_brand(self.headline_large_emphasized),
			headline_medium_emphasized: in_brand(self.headline_medium_emphasized),
			headline_small_emphasized: in_brand(self.headline_small_emphasized),
			title_large_emphasized: in_brand(self.title_large_emphasized),
			title_medium_emphasized: in_plain(self.title_medium_emphasized),
			title_small_emphasized: in_plain(self.title_small_emphasized),
			body_large_emphasized: in_plain(self.body_large_emphasized),
			body_medium_emphasized: in_plain(self.body_medium_emphasized),
			body_small_emphasized: in_plain(self.body_small_emphasized),
			label_large_emphasized: in_plain(self.label_large_emphasized),
			label_medium_emphasized: in_plain(self.label_medium_emphasized),
			label_small_emphasized: in_plain(self.label_small_emphasized),
		}
	}
}

/// A style of the type scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeStyle {
	/// The size of the text, which grows with the system's font scale as a size in sp does.
	pub size: Pixels,
	/// The height of each line, which grows with the text.
	pub line_height: Pixels,
	/// The weight of the text's font.
	pub weight: FontWeight,
	/// The space added between the letters, which grows with the text.
	pub tracking: Pixels,
	/// The font family, such as one the app has added to the text system, or `None` for the
	/// family that the text inherits, which is the system's sans-serif unless an ancestor sets
	/// another.
	pub font_family: Option<&'static str>,
}

fn style(size: f32, line_height: f32, weight: FontWeight, tracking: f32) -> TypeStyle {
	TypeStyle {
		size: px(size),
		line_height: px(line_height),
		weight,
		tracking: px(tracking),
		font_family: None,
	}
}

/// Gives an element's text a style of the type scale.
pub trait TypeStyleExt: Styled {
	/// Sets the size, the line height, the font weight and the letter spacing of this element's
	/// text to `style`'s, and its font family too where `style` has one.
	///
	/// These values cascade to its child elements.
	#[must_use]
	fn type_style(self, style: TypeStyle) -> Self {
		use gpui::android::StyledExt;

		let styled = self
			.text_size(style.size)
			.line_height(style.line_height)
			.font_weight(style.weight)
			.letter_spacing(style.tracking);
		match style.font_family {
			Some(family) => styled.font_family(family),
			None => styled,
		}
	}
}

impl<E: Styled> TypeStyleExt for E {}
