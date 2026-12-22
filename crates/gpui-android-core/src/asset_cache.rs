// Adapted from gpui 0.3.0, `src/asset_cache.rs`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{SharedString, SharedUri};

/// Where something an element shows is loaded from.
#[derive(Debug, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub enum Resource {
	/// This resource is at a given URI.
	Uri(SharedUri),
	/// This resource is at a given path in the file system.
	Path(Arc<Path>),
	/// This resource is embedded in the application binary.
	Embedded(SharedString),
}

impl From<SharedUri> for Resource {
	fn from(value: SharedUri) -> Self {
		Self::Uri(value)
	}
}

impl From<PathBuf> for Resource {
	fn from(value: PathBuf) -> Self {
		Self::Path(value.into())
	}
}

impl From<Arc<Path>> for Resource {
	fn from(value: Arc<Path>) -> Self {
		Self::Path(value)
	}
}
