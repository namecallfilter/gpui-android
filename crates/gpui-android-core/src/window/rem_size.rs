use std::mem;

use crate::Pixels;
use crate::node_props::DEFAULT_REM_SIZE;

/// The size of a rem in a window.
#[derive(Debug)]
pub(super) struct RemSize {
	size: Pixels,
	/// Whether the app changed the size since the views were last put out of date for it.
	changed: bool,
	/// The sizes that the code that runs now has in its place, the innermost last.
	pub(super) overrides: Vec<Pixels>,
}

impl Default for RemSize {
	fn default() -> Self {
		Self {
			size: DEFAULT_REM_SIZE,
			changed: false,
			overrides: Vec::new(),
		}
	}
}

impl RemSize {
	pub(super) fn get(&self) -> Pixels {
		self.overrides.last().copied().unwrap_or(self.size)
	}

	pub(super) fn set(&mut self, size: Pixels) {
		self.changed |= size != self.size;
		self.size = size;
	}

	pub(super) fn has_changed(&self) -> bool {
		self.changed
	}

	/// Whether the app changed the size since the last call.
	pub(super) fn take_changed(&mut self) -> bool {
		mem::take(&mut self.changed)
	}
}
