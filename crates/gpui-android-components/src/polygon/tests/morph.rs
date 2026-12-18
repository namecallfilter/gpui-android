// Adapted from graphics-shapes 1.1.0, `graphics/graphics-shapes/src/commonTest/kotlin/androidx/graphics/shapes/MorphTest.kt`.
//
// Copyright 2024 The Android Open Source Project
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

use gpui::point;

use super::assert::cubics_equalish;
use crate::polygon::cubic::Cubic;
use crate::{CornerRounding, Morph, RoundedPolygon, Rounding};

#[test]
fn cubics_test() {
	let poly1 = RoundedPolygon::regular(
		3,
		1.,
		point(0.5, 0.5),
		Rounding::All(CornerRounding::UNROUNDED),
	);
	let morph11 = Morph::new(poly1.clone(), poly1.clone());
	let cubics11: Vec<Cubic> = morph11.as_cubics(0.).collect();
	assert_ne!(cubics11.len(), 0);
	// A morph may leave out curves of no length, so that its curves need not be the shape's, but
	// each of its curves is one of the shape's when it morphs a shape into itself.
	for morph_cubic in &cubics11 {
		assert!(
			poly1
				.cubics
				.iter()
				.any(|cubic| cubics_equalish(morph_cubic, cubic)),
			"{morph_cubic:?} is not one of the shape's curves"
		);
	}
}
