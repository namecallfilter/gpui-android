// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Shapes.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ShapeTokens.kt`.
//
// Copyright 2022 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's shape scale.

use gpui::{Pixels, px};

/// Material surfaces can be displayed in different shapes. Shapes direct attention, identify
/// components, communicate state, and express brand.
///
/// The shape scale defines the style of container corners, offering a range of roundedness from
/// square to fully circular. Each of its sizes is the radius of a shape's corners, all four the
/// same.
///
/// To learn more about shapes, see
/// [Material Design shapes](https://m3.material.io/styles/shape/overview).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shapes {
	/// A shape style with 4 same-sized corners whose size are bigger than a rectangle's and
	/// smaller than [`small`](Self::small). By default autocomplete menu, select menu, snackbars,
	/// standard menu, and text fields use this shape.
	pub extra_small: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than
	/// [`extra_small`](Self::extra_small) and smaller than [`medium`](Self::medium). By default
	/// chips use this shape.
	pub small: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than [`small`](Self::small)
	/// and smaller than [`large`](Self::large). By default cards and small FABs use this shape.
	pub medium: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than [`medium`](Self::medium)
	/// and smaller than [`extra_large`](Self::extra_large). By default extended FABs, FABs, and
	/// navigation drawers use this shape.
	pub large: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than [`large`](Self::large)
	/// and smaller than a circle's. By default large FABs use this shape.
	pub extra_large: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than [`medium`](Self::medium)
	/// and smaller than [`extra_large`](Self::extra_large). Slightly larger variant to
	/// [`large`](Self::large).
	pub large_increased: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than [`large`](Self::large)
	/// and smaller than [`extra_extra_large`](Self::extra_extra_large). Slightly larger variant to
	/// [`extra_large`](Self::extra_large).
	pub extra_large_increased: Pixels,
	/// A shape style with 4 same-sized corners whose size are bigger than
	/// [`extra_large`](Self::extra_large) and smaller than a circle's.
	pub extra_extra_large: Pixels,
}

impl Default for Shapes {
	fn default() -> Self {
		Self {
			extra_small: px(4.),
			small: px(8.),
			medium: px(12.),
			large: px(16.),
			extra_large: px(28.),
			large_increased: px(20.),
			extra_large_increased: px(32.),
			extra_extra_large: px(48.),
		}
	}
}
