// Adapted from gpui 0.3.0, `src/svg_renderer.rs`.

use std::sync::Arc;

use gpui_util::collections::FxHashMap;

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

#[cfg(test)]
mod tests {
	use std::borrow::Cow;
	use std::sync::atomic::{AtomicUsize, Ordering};

	use anyhow::anyhow;

	use super::*;
	use crate::Result;

	const QUARTER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="2" height="1"/></svg>"#;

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
}
