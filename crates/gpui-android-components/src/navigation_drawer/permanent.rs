// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationDrawer.kt`.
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

//! Material's permanent navigation drawer.

use std::fmt;

use gpui::prelude::*;
use gpui::{AnyElement, App, Interactivity, StyleRefinement, Window, div, px};

use super::sheet::DrawerSheet;
use crate::interactive::MergedElement;

/// [Material Design navigation permanent drawer](https://m3.material.io/components/navigation-drawer/overview).
///
/// Navigation drawers provide ergonomic access to destinations in an app. They're often next to
/// app content and affect the screen's layout grid.
///
/// The permanent navigation drawer is always visible and usually used for frequently switching
/// destinations. On mobile screens, use [`ModalNavigationDrawer`](super::ModalNavigationDrawer)
/// instead.
///
/// Its [sheet](DrawerSheet) is at its left, on the theme's surface color, and its children, the
/// rest of the UI, are laid out in a column in the rest of the drawer, which is as large as its
/// parent. Accessibility services are told the sheet is a pane titled "Navigation menu", in the
/// user's language. The style that the app gives the drawer is its own.
#[derive(IntoElement)]
#[must_use]
pub struct PermanentNavigationDrawer {
	sheet: DrawerSheet,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for PermanentNavigationDrawer {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("PermanentNavigationDrawer")
			.finish_non_exhaustive()
	}
}

impl PermanentNavigationDrawer {
	/// A drawer that shows `sheet`.
	pub fn new(sheet: DrawerSheet) -> Self {
		Self {
			sheet,
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl ParentElement for PermanentNavigationDrawer {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for PermanentNavigationDrawer {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for PermanentNavigationDrawer {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for PermanentNavigationDrawer {}

impl RenderOnce for PermanentNavigationDrawer {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let mut drawer = div()
			.flex()
			.size_full()
			.child(self.sheet.permanent(window, cx))
			.child(
				div()
					.flex()
					.flex_col()
					.flex_1()
					.min_w(px(0.))
					.children(self.children),
			);
		drawer.style().refine(&self.style);
		drawer.merged(self.interactivity)
	}
}
