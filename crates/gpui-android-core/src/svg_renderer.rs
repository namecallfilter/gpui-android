// Adapted from gpui 0.3.0, `src/svg_renderer.rs`.

use std::sync::Arc;

use gpui_util::collections::FxHashMap;
#[cfg(any(target_os = "android", test))]
use resvg::tiny_skia::{Pixmap, Transform};
#[cfg(any(target_os = "android", test))]
use resvg::usvg::{self, Options, Tree};
#[cfg(any(target_os = "android", test))]
use thiserror::Error;

use crate::{AssetSource, SharedString};

/// The SVG documents of an app's assets, which the app thread sends the host for it to render.
pub(crate) struct SvgRenderer {
	asset_source: Arc<dyn AssetSource>,
	/// Every document that was loaded, by path. None is dropped: an app shows a set of icons, as
	/// upstream keeps every SVG it painted in the sprite atlas of the window.
	documents: FxHashMap<SharedString, SharedString>,
}

impl SvgRenderer {
	pub(crate) fn new(asset_source: Arc<dyn AssetSource>) -> Self {
		Self {
			asset_source,
			documents: FxHashMap::default(),
		}
	}

	/// Returns the text of the SVG asset at `path`, or `None` if the asset source has no asset
	/// there, fails to load it, or has one that is not UTF-8, as a compressed `.svgz` is not.
	///
	/// A document is kept once it is loaded. An asset that has none is asked for again the next
	/// time, and a failure is logged each time.
	pub(crate) fn document(&mut self, path: SharedString) -> Option<SharedString> {
		if let Some(document) = self.documents.get(&path) {
			return Some(document.clone());
		}
		let bytes = match self.asset_source.load(&path) {
			Ok(bytes) => bytes?,
			Err(error) => {
				log::error!("failed to load the SVG asset {path}: {error:?}");
				return None;
			}
		};
		let Ok(document) = String::from_utf8(bytes.into_owned()) else {
			log::error!("the SVG asset {path} is not UTF-8 text");
			return None;
		};
		let document = SharedString::from(document);
		self.documents.insert(path, document.clone());
		Some(document)
	}
}

/// Why an SVG document has no mask.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Error)]
pub(crate) enum SvgError {
	/// The document is not an SVG, or the SVG has no size.
	#[error("the document is not an SVG that can be rendered")]
	Invalid(#[source] usvg::Error),
	/// Scaled to the width asked for, the SVG has no pixel or is larger than a mask can be.
	#[error("the SVG cannot be scaled to the width asked for")]
	Unscalable,
}

/// Returns how much of each pixel the SVG `document` covers once it is scaled until it is `width`
/// pixels wide, row by row from the top, `width` bytes a row. The number of rows follows from the
/// SVG's own proportions, rounded to a whole pixel.
///
/// Text is not supported and no font is loaded: an SVG shows as it would without its `text`
/// elements.
///
/// # Errors
///
/// Returns an error if the document is not an SVG or cannot be scaled to `width`.
#[cfg(any(target_os = "android", test))]
pub(crate) fn mask(document: &str, width: u32) -> Result<Vec<u8>, SvgError> {
	let tree = Tree::from_str(document, &Options::default()).map_err(SvgError::Invalid)?;
	let svg_size = tree.size();
	let wide = f32::from(u16::try_from(width).map_err(|_| SvgError::Unscalable)?);
	let scaled = svg_size.scale_to_width(wide).ok_or(SvgError::Unscalable)?;
	let scaled = scaled.to_int_size();
	let mut pixmap = Pixmap::new(scaled.width(), scaled.height()).ok_or(SvgError::Unscalable)?;
	let scale = wide / svg_size.width();
	resvg::render(
		&tree,
		Transform::from_scale(scale, scale),
		&mut pixmap.as_mut(),
	);
	Ok(pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect())
}

#[cfg(test)]
mod tests {
	use std::borrow::Cow;
	use std::sync::atomic::{AtomicUsize, Ordering};

	use anyhow::anyhow;

	use super::*;
	use crate::Result;

	const QUARTER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="2" height="1"/></svg>"#;
	const QUARTER_WITH_TEXT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="2" height="1"/><text x="0" y="2" font-size="2">A</text></svg>"#;
	const FULL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2"/></svg>"#;

	#[derive(Default)]
	struct Assets {
		loads: AtomicUsize,
	}

	impl AssetSource for Assets {
		fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
			self.loads.fetch_add(1, Ordering::Relaxed);
			match path {
				"quarter.svg" => Ok(Some(Cow::Borrowed(QUARTER.as_bytes()))),
				"compressed.svgz" => Ok(Some(Cow::Borrowed(&[0x1f, 0x8b, 0xff]))),
				"unreadable.svg" => Err(anyhow!("the disk is gone")),
				_ => Ok(None),
			}
		}

		fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
			Ok(vec![])
		}
	}

	/// A renderer of `assets`' documents, and how many times it asks `assets` for one.
	fn renderer() -> (SvgRenderer, impl Fn() -> usize) {
		let assets = Arc::new(Assets::default());
		let loads = {
			let assets = Arc::clone(&assets);
			move || assets.loads.load(Ordering::Relaxed)
		};
		(SvgRenderer::new(assets), loads)
	}

	#[test]
	fn a_document_is_loaded_once_for_a_path() {
		let (mut renderer, loads) = renderer();

		assert_eq!(renderer.document("quarter.svg".into()).unwrap(), QUARTER);
		assert_eq!(renderer.document("quarter.svg".into()).unwrap(), QUARTER);

		assert_eq!(loads(), 1);
	}

	#[test]
	fn an_asset_that_is_missing_not_text_or_fails_to_load_has_no_document_and_is_asked_for_again() {
		for path in ["absent.svg", "compressed.svgz", "unreadable.svg"] {
			let (mut renderer, loads) = renderer();

			assert_eq!(renderer.document(path.into()), None, "{path}");
			assert_eq!(renderer.document(path.into()), None, "{path}");

			assert_eq!(loads(), 2, "{path}");
		}
	}

	#[test]
	fn a_mask_is_the_alpha_of_the_svg_scaled_to_the_width_asked_for() {
		let covered = [255, 255, 255, 255, 0, 0, 0, 0];
		let clear = [0; 8];
		assert_eq!(
			mask(QUARTER, 8).unwrap(),
			[covered, covered, clear, clear].concat(),
			"eight pixels wide, and four high as the SVG's proportions make it"
		);
		assert_eq!(mask(FULL, 4).unwrap(), [255; 8]);
	}

	#[test]
	fn text_in_an_svg_is_left_out() {
		assert_eq!(
			mask(QUARTER_WITH_TEXT, 64).unwrap(),
			mask(QUARTER, 64).unwrap()
		);
	}

	#[test]
	fn a_document_that_is_not_an_svg_is_invalid() {
		let error = mask("not an SVG", 4).unwrap_err();

		assert!(matches!(error, SvgError::Invalid(_)), "{error:?}");
	}

	#[test]
	fn an_svg_with_no_pixel_or_too_many_at_the_width_asked_for_is_unscalable() {
		for width in [0, u32::MAX] {
			let error = mask(QUARTER, width).unwrap_err();
			assert!(matches!(error, SvgError::Unscalable), "{width}: {error:?}");
		}
	}
}
