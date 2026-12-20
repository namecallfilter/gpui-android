// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/StateTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Ripple.kt`.
//
// Copyright 2021 The Android Open Source Project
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

//! The state layers that components draw over themselves while they are interacted with.

use gpui::{Hsla, Rgba};

const PRESSED_STATE_LAYER_OPACITY: f32 = 0.1;

/// The ripple over a component whose content is `content`: the content color at the opacity of
/// the pressed state layer, as Compose's ripple is. An element that the app makes clickable takes
/// it through [`RippleElement::ripple`](gpui::android::RippleElement::ripple), so that it ripples
/// as this crate's components do.
#[must_use]
pub fn ripple(content: Hsla) -> Hsla {
	content.alpha(PRESSED_STATE_LAYER_OPACITY)
}

/// `color`, of a part of a component whose content is `content`, under the component's pressed
/// state layer, as one color, as a checked split button's trailing button is drawn. Where `color`
/// is translucent, so is the result, through which what is under the component shows.
pub(crate) fn pressed_layer(color: Hsla, content: Hsla) -> Hsla {
	let under = Rgba::from(color);
	let layer = Rgba::from(content.alpha(content.a * PRESSED_STATE_LAYER_OPACITY));
	let alpha = layer.a + under.a * (1. - layer.a);
	let over = |layer_part: f32, under_part: f32| {
		(layer_part * layer.a + under_part * under.a * (1. - layer.a)) / alpha
	};
	Hsla::from(Rgba {
		r: over(layer.r, under.r),
		g: over(layer.g, under.g),
		b: over(layer.b, under.b),
		a: alpha,
	})
}
