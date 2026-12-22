// Adapted from gpui 0.3.0, `src/shared_uri.rs`.

use std::fmt::{self, Debug, Display, Formatter};

use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize};

use crate::SharedString;

/// A [`SharedString`] containing a URI.
#[derive(Deref, DerefMut, Default, PartialEq, Eq, Hash, Clone, Serialize, Deserialize)]
pub struct SharedUri(SharedString);

impl Debug for SharedUri {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.0, f)
	}
}

impl Display for SharedUri {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Display::fmt(&self.0, f)
	}
}

impl<T: Into<SharedString>> From<T> for SharedUri {
	fn from(value: T) -> Self {
		Self(value.into())
	}
}
