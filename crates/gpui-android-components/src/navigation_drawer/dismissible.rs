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

//! Material's dismissible navigation drawer.

use std::fmt;

use gpui::android::{Bound, DrivenElement};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Interactivity, StyleRefinement, Window, div, px};

use super::sheet::{DrawerSheet, Sliding};
use super::state::{DRAWER, DrawerState};
use crate::interactive::MergedElement;

/// [Material Design navigation drawer](https://m3.material.io/components/navigation-drawer/overview).
///
/// Navigation drawers provide ergonomic access to destinations in an app. They're often next to
/// app content and affect the screen's layout grid.
///
/// Dismissible standard drawers can be used for layouts that prioritize content (such as a photo
/// gallery) or for apps where users are unlikely to switch destinations often. They should use a
/// visible navigation menu icon to open and close the drawer.
///
/// The drawer's children, the rest of the UI, are laid out in a column as large as the drawer's
/// parent. As the drawer opens, its [sheet](DrawerSheet) slides in from off the drawer's left
/// edge on the theme's surface color, and pushes the children right by its width, out past the
/// drawer's right edge. Its state's [`open`](DrawerState::open) and
/// [`close`](DrawerState::close) move it, and a finger that drags anywhere in the drawer opens
/// and closes it as it does a [`ModalNavigationDrawer`](super::ModalNavigationDrawer), unless the
/// app [disables gestures](Self::gestures_enabled). Back and an accessibility service's dismiss
/// close an open drawer, and Android's predictive back gesture scales the sheet as it moves.
///
/// Accessibility services see the sheet while the drawer is open, and are told it is a pane
/// titled "Navigation menu", in the user's language.
///
/// The style that the app gives the drawer is that of the box of its sheet and its children.
#[derive(IntoElement)]
#[must_use]
pub struct DismissibleNavigationDrawer {
	state: Entity<DrawerState>,
	sheet: DrawerSheet,
	gestures_enabled: bool,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for DismissibleNavigationDrawer {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DismissibleNavigationDrawer")
			.field("state", &self.state)
			.field("gestures_enabled", &self.gestures_enabled)
			.finish_non_exhaustive()
	}
}

impl DismissibleNavigationDrawer {
	/// A drawer whose state is `state`, which shows `sheet` when it is open.
	pub fn new(state: &Entity<DrawerState>, sheet: DrawerSheet) -> Self {
		Self {
			state: state.clone(),
			sheet,
			gestures_enabled: true,
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Whether or not the drawer can be interacted by gestures.
	pub fn gestures_enabled(mut self, enabled: bool) -> Self {
		self.gestures_enabled = enabled;
		self
	}
}

impl ParentElement for DismissibleNavigationDrawer {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for DismissibleNavigationDrawer {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for DismissibleNavigationDrawer {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for DismissibleNavigationDrawer {}

impl RenderOnce for DismissibleNavigationDrawer {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			state,
			sheet,
			gestures_enabled,
			children,
			style,
			interactivity,
		} = self;
		let drawer = state.read(cx);
		let id = state.entity_id().as_u64();
		let value = drawer.offset();
		let width = drawer.width(DRAWER.width);
		let drag = gestures_enabled.then(|| drawer.drag(DRAWER, cx));
		let content = div()
			.flex()
			.flex_col()
			.size_full()
			.bind(value, Bound::translate_x([(0., px(0.)), (1., width)]))
			.children(children);
		let mut root = div()
			.id(("navigation-drawer", id))
			.relative()
			.size_full()
			.when_some(drag, DrivenElement::drag)
			.child(content)
			.child(sheet.sliding(&state, Sliding::Dismissible, window, cx));
		root.style().refine(&style);
		root.merged(interactivity)
	}
}
