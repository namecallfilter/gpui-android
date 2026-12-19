// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Badge.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/BadgeTokens.kt`.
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

//! Material's badges.

use std::fmt;

use gpui::prelude::*;
use gpui::{
	AnyElement, App, Interactivity, ReadGlobal, Refineable, StyleRefinement, Window, div, px,
	relative,
};

use crate::interactive::MergedElement;
use crate::{Theme, TypeStyleExt};

const SIZE: f32 = 6.;
const LARGE_SIZE: f32 = 16.;
const CONTENT_PADDING: f32 = 4.;
const OFFSET: f32 = 6.;
const CONTENT_HORIZONTAL_OFFSET: f32 = 12.;
const CONTENT_VERTICAL_OFFSET: f32 = 14.;

/// [Material Design badge](https://m3.material.io/components/badges/overview).
///
/// A badge represents dynamic information such as a number of pending requests in a navigation
/// bar.
///
/// Badges can be icon only or contain short text.
///
/// See [`BadgedBox`] for a top-level layout that will properly place the badge relative to content
/// such as text or an icon.
///
/// A badge with no children is a dot of the theme's error color, 6 dp across. Its children, which
/// it takes through [`ParentElement`](gpui::ParentElement), make it a pill of that color at least
/// 16 dp wide and tall, with 4 dp of padding at each side, which lays them out in a row, centered.
/// Text in it is in the theme's on error color and label small type style, and on one line. A badge
/// with content is laid out as any element is, so a parent that stretches its children, as a flex
/// column does across it and a flex row down it unless it is told otherwise, stretches it; a dot
/// keeps its size. A badge keeps its size in a parent too small for its children. It takes no
/// touches, so a touch goes through it to what is under it, and the style that the app gives it is
/// its own.
#[derive(IntoElement, Default)]
#[must_use]
pub struct Badge {
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for Badge {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Badge")
			.field("children", &self.children.len())
			.finish_non_exhaustive()
	}
}

impl Badge {
	/// A badge with no content, until it is given children.
	pub fn new() -> Self {
		Self::default()
	}

	fn has_content(&self) -> bool {
		!self.children.is_empty()
	}
}

impl ParentElement for Badge {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for Badge {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Badge {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Badge {}

impl RenderOnce for Badge {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let colors = theme.colors.scheme(window);
		let has_content = self.has_content();
		let badge = div()
			.flex()
			.items_center()
			.justify_center()
			.flex_shrink_0()
			.rounded_full()
			.bg(colors.error);
		let mut badge = if has_content {
			badge
				.min_w(px(LARGE_SIZE))
				.min_h(px(LARGE_SIZE))
				.px(px(CONTENT_PADDING))
				.text_color(colors.on_error)
				.type_style(theme.typography.label_small)
				.whitespace_nowrap()
				.children(self.children)
		} else {
			badge.size(px(SIZE))
		};
		badge.style().refine(&self.style);
		badge.merged(self.interactivity)
	}
}

/// Material Design badge box.
///
/// A badge represents dynamic information such as a number of pending requests in a navigation
/// bar.
///
/// Badges can be icon only or contain short text.
///
/// A common use case is to display a badge with navigation bar items. For more information, see
/// [Navigation Bar](https://m3.material.io/components/navigation-bar/overview).
///
/// The box is as big as its anchor unless the app's style or the box's parent makes it bigger, as a
/// parent that stretches its children does, as a flex column does across it and a flex row down it
/// unless it is told otherwise; the box then centers the anchor in itself. The badge is drawn over
/// the box's top right corner and past its bounds: a badge with no content starts 6 dp in from the
/// box's right edge, with its top at the box's top, and one with content starts 12 dp in from that
/// edge and reaches 14 dp down over the box's top. It is placed against the box's padding box,
/// inside its border. The box takes no touches, and the style that the app gives the box, or the
/// badge, is its own.
#[derive(IntoElement)]
#[must_use]
pub struct BadgedBox {
	badge: Badge,
	anchor: AnyElement,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for BadgedBox {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("BadgedBox")
			.field("badge", &self.badge)
			.finish_non_exhaustive()
	}
}

impl BadgedBox {
	/// A box that draws `badge` over `anchor`.
	pub fn new(badge: Badge, anchor: impl IntoElement) -> Self {
		Self {
			badge,
			anchor: anchor.into_any_element(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl Styled for BadgedBox {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for BadgedBox {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for BadgedBox {}

impl RenderOnce for BadgedBox {
	fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
		let (across, down) = if self.badge.has_content() {
			(CONTENT_HORIZONTAL_OFFSET, CONTENT_VERTICAL_OFFSET)
		} else {
			(OFFSET, OFFSET)
		};
		// The badge's left edge is at the box's right edge and its bottom at the box's top, each
		// moved back over the box by a negative margin, so no size needs to be known.
		let badge = div()
			.absolute()
			.left(relative(1.))
			.bottom(relative(1.))
			.ml(px(-across))
			.mb(px(-down))
			.child(self.badge);
		let mut badged = div()
			.flex()
			.items_center()
			.justify_center()
			.child(self.anchor)
			.child(badge);
		badged.style().refine(&self.style);
		badged.merged(self.interactivity)
	}
}
