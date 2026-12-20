//! The values of the axes of a variable font.

use std::sync::{Arc, LazyLock};

use serde::{Deserialize, Serialize};

/// The values of the axes of a variable font but its weight, which the text's font weight gives,
/// such as `wdth` for its width or `opsz` for its optical size, as CSS's
/// `font-variation-settings` gives them. A font that does not have an axis leaves it out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FontVariations(Arc<Vec<(String, f32)>>);

impl Default for FontVariations {
	/// Shares one empty list, since a default `TextStyle` is built many times per frame.
	fn default() -> Self {
		static EMPTY: LazyLock<Arc<Vec<(String, f32)>>> = LazyLock::new(Arc::default);
		Self(Arc::clone(&EMPTY))
	}
}

impl FontVariations {
	/// The value of each axis by its tag, such as `("wdth", 75.)`.
	///
	/// # Panics
	///
	/// Panics if a tag is not four ASCII letters or digits, or is `wght`, which the text's font
	/// weight gives, or if a value is not finite.
	pub fn new(axes: impl IntoIterator<Item = (impl Into<String>, f32)>) -> Self {
		let axes: Vec<(String, f32)> = axes
			.into_iter()
			.map(|(tag, value)| {
				let tag = tag.into();
				assert!(
					tag.len() == 4 && tag.bytes().all(|byte| byte.is_ascii_alphanumeric()),
					"an axis tag {tag:?} is four ASCII letters or digits"
				);
				assert!(tag != "wght", "the font weight gives the `wght` axis");
				assert!(
					value.is_finite(),
					"invalid value {value} of the axis {tag:?}"
				);
				(tag, value)
			})
			.collect();
		Self(Arc::new(axes))
	}

	/// The value of each axis by its tag.
	pub(crate) fn axes(&self) -> &[(String, f32)] {
		&self.0
	}
}
