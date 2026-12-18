// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonMain/kotlin/androidx/graphics/shapes/Features.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! The parts of a polygon's outline.

use gpui::Point;

use super::cubic::Cubic;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Feature {
	Edge(Vec<Cubic>),
	/// A corner, rounded or not, which a morph matches to corners that turn the same way.
	Corner {
		cubics: Vec<Cubic>,
		/// Whether the outline turns outward here, as it does at each corner of a convex polygon.
		convex: bool,
	},
}

impl Feature {
	pub(super) fn cubics(&self) -> &[Cubic] {
		match self {
			Self::Edge(cubics) | Self::Corner { cubics, .. } => cubics,
		}
	}

	pub(super) fn transformed(&self, f: &impl Fn(Point<f32>) -> Point<f32>) -> Self {
		let cubics = self
			.cubics()
			.iter()
			.map(|cubic| cubic.transformed(f))
			.collect();
		match *self {
			Self::Edge(_) => Self::Edge(cubics),
			Self::Corner { convex, .. } => Self::Corner { cubics, convex },
		}
	}
}
