// Adapted from gpui 0.3.0, `src/text_system/font_fallbacks.rs`.

#![expect(
	clippy::pedantic,
	clippy::doc_paragraphs_missing_punctuation,
	reason = "vendored from GPUI; kept close to upstream"
)]

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// The fallback fonts that can be configured for a given font.
/// Fallback fonts family names are stored here.
#[derive(Default, Clone, Eq, PartialEq, Hash, Debug, Deserialize, Serialize)]
pub struct FontFallbacks(pub Arc<Vec<String>>);

impl FontFallbacks {
	/// Get the fallback fonts family names
	pub fn fallback_list(&self) -> &[String] {
		self.0.as_slice()
	}

	/// Create a font fallback from a list of strings
	pub fn from_fonts(fonts: Vec<String>) -> Self {
		FontFallbacks(Arc::new(fonts))
	}
}
