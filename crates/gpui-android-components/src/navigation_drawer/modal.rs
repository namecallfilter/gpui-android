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

//! Material's modal navigation drawer.

use std::fmt;

use gpui::android::{Accessibility, AccessibleElement, Bound, DrivenElement, Overlay, overlay};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Entity, Hsla, Interactivity, ReadGlobal, StyleRefinement, Window, div,
};

use super::sheet::{DrawerSheet, Sliding};
use super::state::{Anchor, DRAWER, DrawerState, DrawerValue};
use crate::Theme;
use crate::dialog::SCRIM_OPACITY;
use crate::interactive::MergedElement;

/// [Material Design navigation drawer](https://m3.material.io/components/navigation-drawer/overview).
///
/// Navigation drawers provide ergonomic access to destinations in an app.
///
/// Modal navigation drawers block interaction with the rest of an app's content with a scrim.
/// They are elevated above most of the app's UI and don't affect the screen's layout grid.
///
/// The drawer's children, the rest of the UI, are laid out in a column as large as the drawer's
/// parent. Its [sheet](DrawerSheet) slides in over them from off the drawer's left edge as the
/// drawer opens, in a layer of its own over a scrim that dims them, and the layer takes all input
/// while the drawer is open or opening. Its state's [`open`](DrawerState::open) and
/// [`close`](DrawerState::close) move it.
///
/// A finger that drags the children right opens the drawer, and one that drags the sheet or the
/// scrim left closes it, whether or not the app thread is free, unless the app
/// [disables gestures](Self::gestures_enabled). The drawer settles open or closed as Compose's
/// does, by the way the finger flings it at 400 dp a second or faster, and else by which is
/// nearer. A tap on the scrim, back and an accessibility service's dismiss close an open drawer,
/// and Android's predictive back gesture scales the sheet as it moves.
///
/// Accessibility services see only the sheet while the drawer is open, and are told it is a pane
/// titled "Navigation menu", in the user's language. They do not see the scrim.
///
/// The style that the app gives the drawer is that of the column of its children.
#[derive(IntoElement)]
#[must_use]
pub struct ModalNavigationDrawer {
	state: Entity<DrawerState>,
	sheet: DrawerSheet,
	gestures_enabled: bool,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ModalNavigationDrawer {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ModalNavigationDrawer")
			.field("state", &self.state)
			.field("gestures_enabled", &self.gestures_enabled)
			.finish_non_exhaustive()
	}
}

impl ModalNavigationDrawer {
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

	/// Whether or not the drawer can be interacted by gestures: a finger's drag, and a tap on the
	/// scrim.
	pub fn gestures_enabled(mut self, enabled: bool) -> Self {
		self.gestures_enabled = enabled;
		self
	}
}

impl ParentElement for ModalNavigationDrawer {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for ModalNavigationDrawer {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ModalNavigationDrawer {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ModalNavigationDrawer {}

impl RenderOnce for ModalNavigationDrawer {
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
		let opens = gestures_enabled.then(|| drawer.drag(DRAWER));
		let sheet = sheet.sliding(&state, Sliding::Modal, window, cx);
		let layer = modal_layer(&state, DRAWER, gestures_enabled, sheet, window, cx);
		let mut root = div()
			.id(("navigation-drawer", state.entity_id().as_u64()))
			.flex()
			.flex_col()
			.size_full()
			.when_some(opens, DrivenElement::drag)
			.children(children)
			.child(layer);
		root.style().refine(&style);
		root.merged(interactivity)
	}
}

/// The overlay of a modal sheet at `anchor` whose state is `state`: a scrim over the window, which
/// dims what is under it as the sheet opens, and `sheet` over it. The overlay is hidden and passes
/// touches through while the sheet is closed, and takes all input while the sheet is open or
/// opening. While `gestures_enabled`, a finger that drags the overlay toward its edge closes the
/// sheet, and a tap on the scrim closes an open one. Accessibility services do not see the scrim.
pub(crate) fn modal_layer(
	state: &Entity<DrawerState>, anchor: Anchor, gestures_enabled: bool, sheet: impl IntoElement,
	window: &Window, cx: &App,
) -> Overlay {
	let scheme = Theme::global(cx).colors.scheme(window);
	let drawer = state.read(cx);
	let id = state.entity_id().as_u64();
	let value = drawer.value();
	let shown = drawer.is_open() || drawer.target_value() == DrawerValue::Open;
	let closes = gestures_enabled.then(|| drawer.drag(anchor));
	let dismissed = (gestures_enabled && drawer.is_open()).then(|| state.clone());
	let scrim = div()
		.id(("sheet-scrim", id))
		.absolute()
		.size_full()
		.bg(Hsla::from(scheme.scrim).alpha(SCRIM_OPACITY))
		.bind(value, Bound::opacity([(0., 0.), (1., 1.)]))
		.accessibility(Accessibility::hidden)
		.when_some(dismissed, |scrim, state| {
			scrim.on_click(move |_, _, cx| {
				state.update(cx, |state, cx| state.close(cx).detach());
			})
		});
	let layer = div()
		.id(("sheet-layer", id))
		.size_full()
		.bind(value, Bound::hidden_at(0.))
		.when_some(closes, DrivenElement::drag)
		.child(scrim)
		.child(sheet);
	overlay().when(shown, Overlay::modal).child(layer)
}
