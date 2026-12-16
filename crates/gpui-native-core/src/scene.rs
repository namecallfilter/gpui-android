// Adapted from gpui 0.3.0, `src/scene.rs`.

use serde::{Deserialize, Serialize};

/// The style of a border.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(C)]
pub enum BorderStyle {
	/// A solid border.
	#[default]
	Solid = 0,
	/// A dashed border.
	Dashed = 1,
}
