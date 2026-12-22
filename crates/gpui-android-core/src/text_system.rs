// Adapted from gpui 0.3.0, `src/text_system.rs`.

#![expect(
	clippy::pedantic,
	clippy::absolute_paths,
	clippy::doc_paragraphs_missing_punctuation,
	reason = "vendored from GPUI; kept close to upstream"
)]

mod font_fallbacks;
mod font_features;

use core::fmt;
use std::borrow::Cow;
use std::fmt::{Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use derive_more::{Add, FromStr, Sub};
pub use font_fallbacks::*;
pub use font_features::*;
use serde::{Deserialize, Serialize};

use crate::android::{Brush, Fonts, TextLayouts, TextShadow};
use crate::{
	AbsoluteLength, DefiniteLength, Hsla, SharedString, StrikethroughStyle, UnderlineStyle,
};

/// The degree of blackness or stroke thickness of a font. This value ranges from 100.0 to 900.0,
/// with 400.0 as normal.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize, Add, Sub, FromStr)]
#[serde(transparent)]
pub struct FontWeight(pub f32);

impl Display for FontWeight {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.0)
	}
}

impl From<f32> for FontWeight {
	fn from(weight: f32) -> Self {
		FontWeight(weight)
	}
}

impl Default for FontWeight {
	#[inline]
	fn default() -> FontWeight {
		FontWeight::NORMAL
	}
}

impl Hash for FontWeight {
	fn hash<H: Hasher>(&self, state: &mut H) {
		state.write_u32(u32::from_be_bytes(self.0.to_be_bytes()));
	}
}

impl Eq for FontWeight {}

impl FontWeight {
	/// All of the font weights, in order from thinnest to thickest.
	pub const ALL: [FontWeight; 9] = [
		Self::THIN,
		Self::EXTRA_LIGHT,
		Self::LIGHT,
		Self::NORMAL,
		Self::MEDIUM,
		Self::SEMIBOLD,
		Self::BOLD,
		Self::EXTRA_BOLD,
		Self::BLACK,
	];
	/// Black weight (900), the thickest value.
	pub const BLACK: FontWeight = FontWeight(900.0);
	/// Bold weight (700).
	pub const BOLD: FontWeight = FontWeight(700.0);
	/// Extra-bold weight (800).
	pub const EXTRA_BOLD: FontWeight = FontWeight(800.0);
	/// Extra light weight (200).
	pub const EXTRA_LIGHT: FontWeight = FontWeight(200.0);
	/// Light weight (300).
	pub const LIGHT: FontWeight = FontWeight(300.0);
	/// Medium weight (500, higher than normal).
	pub const MEDIUM: FontWeight = FontWeight(500.0);
	/// Normal (400).
	pub const NORMAL: FontWeight = FontWeight(400.0);
	/// Semibold weight (600).
	pub const SEMIBOLD: FontWeight = FontWeight(600.0);
	/// Thin weight (100), the thinnest value.
	pub const THIN: FontWeight = FontWeight(100.0);
}

/// Allows italic or oblique faces to be selected.
#[derive(Clone, Copy, Eq, PartialEq, Debug, Hash, Default, Serialize, Deserialize)]
pub enum FontStyle {
	/// A face that is neither italic nor oblique.
	#[default]
	Normal,
	/// A form that is generally cursive in nature.
	Italic,
	/// A typically-sloped version of the regular face.
	Oblique,
}

impl Display for FontStyle {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Debug::fmt(self, f)
	}
}

/// A styled run of text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
	/// A number of utf8 bytes
	pub len: usize,
	/// The font to use for this run.
	pub font: Font,
	/// The color
	pub color: Hsla,
	/// The background color (if any)
	pub background_color: Option<Hsla>,
	/// The underline style (if any)
	pub underline: Option<UnderlineStyle>,
	/// The strikethrough style (if any)
	pub strikethrough: Option<StrikethroughStyle>,
	/// What the letters are filled with in the place of the color, of which only the opacity is
	/// kept (if any).
	pub brush: Option<Brush>,
	/// The shadows that the letters cast, the first over the others.
	pub shadows: Vec<TextShadow>,
	/// The size of the letters, if not the text's (if any).
	pub font_size: Option<AbsoluteLength>,
	/// How far the letters are raised from the line's baseline, or lowered if it is negative (if
	/// any).
	pub baseline_shift: Option<AbsoluteLength>,
	/// The space added between the letters, if not the text's (if any): a length, or a fraction of
	/// their size.
	pub letter_spacing: Option<DefiniteLength>,
}

impl Eq for TextRun {}

/// The configuration details for identifying a specific font.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct Font {
	/// The font family name.
	///
	/// The special name ".SystemUIFont" is used to identify the system UI font, which varies based on platform.
	pub family: SharedString,

	/// The font features to use.
	pub features: FontFeatures,

	/// The fallback fonts to use.
	pub fallbacks: Option<FontFallbacks>,

	/// The font weight.
	pub weight: FontWeight,

	/// The font style.
	pub style: FontStyle,
}

/// Get a [`Font`] for a given name.
pub fn font(family: impl Into<SharedString>) -> Font {
	Font {
		family: family.into(),
		features: FontFeatures::default(),
		weight: FontWeight::default(),
		style: FontStyle::default(),
		fallbacks: None,
	}
}

impl Font {
	/// Set this Font to be bold
	pub fn bold(mut self) -> Self {
		self.weight = FontWeight::BOLD;
		self
	}

	/// Set this Font to be italic
	pub fn italic(mut self) -> Self {
		self.style = FontStyle::Italic;
		self
	}
}

/// The app's text system, which [`App::text_system`](crate::App::text_system) returns. The host
/// lays text out and draws it; this adds the fonts that it draws text in.
/// [`WindowExt::measure_text`](crate::android::WindowExt::measure_text) lays out a text that is not
/// shown.
pub struct TextSystem {
	fonts: Arc<dyn Fonts>,
	pub(crate) layouts: Arc<dyn TextLayouts>,
}

impl TextSystem {
	pub(crate) fn new(fonts: Arc<dyn Fonts>, layouts: Arc<dyn TextLayouts>) -> Self {
		Self { fonts, layouts }
	}

	/// Adds `fonts`, each the bytes of a TrueType or OpenType font or a collection of them, to the
	/// families that their data names, as upstream GPUI does. Text in those families that the app
	/// shows in the same turn is drawn in them, and text it showed before is laid out again in
	/// them.
	///
	/// # Errors
	///
	/// Returns an error, and adds none of `fonts`, if any is not a font the host can read.
	pub fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
		self.fonts.add(fonts)
	}
}

impl Debug for TextSystem {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TextSystem").finish_non_exhaustive()
	}
}
