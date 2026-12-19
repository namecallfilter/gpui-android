// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Divider.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/DividerTokens.kt`.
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

//! Material's dividers.

use gpui::prelude::*;
use gpui::{
	AlignSelf, App, Interactivity, ReadGlobal, Refineable, StyleRefinement, Window, div, px,
};

use crate::Theme;
use crate::interactive::MergedElement;

const THICKNESS: f32 = 1.;

/// [Material Design divider](https://m3.material.io/components/divider/overview).
///
/// A divider is a thin line that groups content in lists and layouts.
///
/// A horizontal divider is 1 dp tall and as wide as its parent, and a vertical one is 1 dp wide
/// and stretches down the row it is in, whatever the alignment of the row's children, unless the
/// app's style sizes it. It fills its bounds with the theme's outline variant color, so its height,
/// or a vertical one's width, is its thickness, which it keeps in a parent too small for its
/// children. It takes no touches, so it has no box around it, and the style the app gives it is
/// the divider's own.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct Divider {
	direction: Direction,
	style: StyleRefinement,
	interactivity: Interactivity,
}

#[derive(Debug, Clone, Copy)]
enum Direction {
	Horizontal,
	Vertical,
}

impl Divider {
	/// A horizontal divider, which goes across its parent.
	pub fn horizontal() -> Self {
		Self::new(Direction::Horizontal)
	}

	/// A vertical divider, which goes down its parent.
	pub fn vertical() -> Self {
		Self::new(Direction::Vertical)
	}

	fn new(direction: Direction) -> Self {
		Self {
			direction,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl Styled for Divider {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Divider {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Divider {}

impl RenderOnce for Divider {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let color = Theme::global(cx).colors.scheme(window).outline_variant;
		let mut divider = match self.direction {
			Direction::Horizontal => div().w_full().h(px(THICKNESS)),
			// A height of 100% of a row as tall as its content is none, so the divider stretches,
			// which a set height would only align to the row's top.
			Direction::Vertical => {
				div()
					.w(px(THICKNESS))
					.when(self.style.size.height.is_none(), |mut divider| {
						divider.style().align_self = Some(AlignSelf::Stretch);
						divider
					})
			}
		}
		.flex_shrink_0()
		.bg(color);
		divider.style().refine(&self.style);
		divider.merged(self.interactivity)
	}
}
