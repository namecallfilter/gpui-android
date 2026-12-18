//! A symbol, and the asset source that serves the symbols' SVG documents.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString, Svg, svg};

use super::symbols::DOCUMENTS;

/// A symbol of Material Symbols, such as [`ARROW_BACK`](super::ARROW_BACK).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(pub(crate) &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fill {
	Outlined,
	Filled,
}

impl Fill {
	fn folder(self) -> &'static str {
		match self {
			Self::Outlined => "material-symbols/outlined/",
			Self::Filled => "material-symbols/filled/",
		}
	}
}

impl Symbol {
	/// The symbol's name in Material Symbols, such as `arrow_back`.
	#[must_use]
	pub const fn name(self) -> &'static str {
		self.0
	}

	/// An `svg` element that shows the symbol unfilled, which [`MaterialSymbols`] serves at
	/// `material-symbols/outlined/` and the symbol's name, such as
	/// `material-symbols/outlined/arrow_back.svg`.
	#[must_use]
	pub fn svg(self) -> Svg {
		svg().path(self.path(Fill::Outlined))
	}

	/// An `svg` element that shows the symbol filled, as Material shows the icon of a selected
	/// navigation item, which [`MaterialSymbols`] serves at `material-symbols/filled/` and the
	/// symbol's name.
	#[must_use]
	pub fn filled(self) -> Svg {
		svg().path(self.path(Fill::Filled))
	}

	fn path(self, fill: Fill) -> String {
		format!("{}{}.svg", fill.folder(), self.0)
	}
}

/// The [`AssetSource`] of the symbols, which serves the document of each at the path that its
/// element loads.
///
/// An app whose only assets are the symbols gives it to `Application::with_assets`. One that has
/// assets of its own serves the symbols with [`get`](Self::get) from its own source's `load`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaterialSymbols;

impl MaterialSymbols {
	/// The SVG document at `path` if it is that of a symbol, as the elements that
	/// [`Symbol::svg`] and [`Symbol::filled`] make load it, and `None` otherwise.
	#[must_use]
	pub fn get(path: &str) -> Option<&'static str> {
		let (fill, rest) = [Fill::Outlined, Fill::Filled]
			.into_iter()
			.find_map(|fill| Some((fill, path.strip_prefix(fill.folder())?)))?;
		let name = rest.strip_suffix(".svg")?;
		let index = DOCUMENTS
			.binary_search_by_key(&name, |(name, ..)| name)
			.ok()?;
		let (_, outlined, filled) = DOCUMENTS[index];
		Some(match fill {
			Fill::Outlined => outlined,
			Fill::Filled => filled,
		})
	}
}

impl AssetSource for MaterialSymbols {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok(Self::get(path).map(|document| Cow::Borrowed(document.as_bytes())))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		let paths = [Fill::Outlined, Fill::Filled].into_iter().flat_map(|fill| {
			DOCUMENTS
				.iter()
				.map(move |(name, ..)| Symbol(name).path(fill))
		});
		Ok(paths
			.filter(|asset| asset.starts_with(path))
			.map(SharedString::from)
			.collect())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::material_symbols::HOME;

	#[test]
	fn each_symbol_is_served_at_the_paths_of_its_elements() {
		for (name, outlined, filled) in DOCUMENTS {
			let symbol = Symbol(name);
			assert_eq!(
				MaterialSymbols::get(&symbol.path(Fill::Outlined)),
				Some(outlined)
			);
			assert_eq!(
				MaterialSymbols::get(&symbol.path(Fill::Filled)),
				Some(filled)
			);
		}
	}

	#[test]
	fn other_paths_are_not_served() {
		for path in [
			"material-symbols/outlined/not_a_symbol.svg",
			"material-symbols/rounded/arrow_back.svg",
			"material-symbols/outlined/arrow_back",
			"icons/arrow_back.svg",
		] {
			assert_eq!(MaterialSymbols::get(path), None, "{path}");
		}
	}

	#[test]
	fn a_filled_symbol_is_another_document() {
		let home = |fill| MaterialSymbols::get(&HOME.path(fill));
		assert_ne!(home(Fill::Outlined), home(Fill::Filled));
	}

	#[test]
	fn a_folder_lists_its_symbols() {
		let filled = MaterialSymbols.list("material-symbols/filled/").unwrap();
		assert_eq!(filled.len(), DOCUMENTS.len());
		assert!(filled.contains(&SharedString::from("material-symbols/filled/home.svg")));
		let all = MaterialSymbols.list("material-symbols/").unwrap();
		assert_eq!(all.len(), 2 * DOCUMENTS.len());
	}
}
