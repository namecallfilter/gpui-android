// Adapted from Material Components for Android 1.14.0, `lib/java/com/google/android/material/sidesheet/SideSheetBehavior.java`, `lib/java/com/google/android/material/sidesheet/SideSheetDialog.java`, `lib/java/com/google/android/material/sidesheet/res/values/dimens.xml`, `lib/java/com/google/android/material/sidesheet/res/values/styles.xml` and `lib/java/com/google/android/material/sidesheet/res/values/tokens.xml`.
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

//! Material's side sheets: modal and standard.

use std::fmt;

use gpui::android::{AccessibleElement, Bound, DrivenElement, StyledExt, WindowExt};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Interactivity, ReadGlobal, StyleRefinement, Window, div, px};

use crate::navigation_drawer::{Anchor, container, modal_layer, slide_in};
use crate::side_back::Edge;
use crate::{DrawerState, Theme};

/// A side sheet: at the right edge, 256 dp wide, `m3_comp_sheet_side_docked_container_width`.
const SHEET: Anchor = Anchor {
	edge: Edge::Right,
	width: 256.,
};

const MODAL_ELEVATION: f32 = 1.;

/// [Material Design side sheet](https://m3.material.io/components/side-sheets/overview).
///
/// Side sheets show secondary content anchored to the side of the screen.
///
/// A modal side sheet blocks interaction with the rest of the app's content with a scrim. It
/// slides in from off the window's right edge as its state opens, over a scrim that dims the
/// window, in a layer of its own that takes all input while the sheet is open or opening, and
/// wherever the app declares it. Its state's [`open`](DrawerState::open) and
/// [`close`](DrawerState::close) move it.
///
/// Its children are laid out in a column, as tall as the window and padded by the top, the bottom
/// and the right of the safe area, in a sheet 256 dp wide unless the window is narrower, on the
/// theme's surface container low color, with the theme's large corners at its left, raised 1 dp.
/// The style that the app gives it is the sheet's, though it slides in at its own width, which a
/// width or margin in the style does not change.
///
/// A finger that drags the sheet or the scrim right closes it, whether or not the app thread is
/// free, and it settles open or closed by the way the finger flings it, and else by which is
/// nearer. A tap on the scrim, back and an accessibility service's dismiss close an open sheet,
/// and Android's predictive back gesture scales the sheet as it moves.
///
/// Accessibility services see only the sheet while it is open, and are told it is a pane titled
/// "Side Sheet", in the user's language. They do not see the scrim.
#[derive(IntoElement)]
#[must_use]
pub struct ModalSideSheet {
	state: Entity<DrawerState>,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for ModalSideSheet {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ModalSideSheet")
			.field("state", &self.state)
			.finish_non_exhaustive()
	}
}

impl ModalSideSheet {
	/// A sheet whose state is `state`, which shows its children while it is open.
	pub fn new(state: &Entity<DrawerState>) -> Self {
		Self {
			state: state.clone(),
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl ParentElement for ModalSideSheet {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for ModalSideSheet {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ModalSideSheet {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ModalSideSheet {}

impl RenderOnce for ModalSideSheet {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			state,
			children,
			style,
			interactivity,
		} = self;
		let scheme = Theme::global(cx).colors.scheme(window);
		let corner = Theme::global(cx).shapes.large;
		let mut sheet = container(&state, SHEET.edge, children, cx)
			.bg(scheme.surface_container_low)
			.text_color(scheme.on_surface)
			.rounded_tl(corner)
			.rounded_bl(corner)
			.elevation(px(MODAL_ELEVATION))
			.accessibility(|a| a.pane_title(window.host_strings().side_sheet.clone()));
		sheet.style().refine(&style);
		sheet.interactivity().merge(interactivity);
		let sheet = slide_in(&state, SHEET, sheet, cx);
		modal_layer(
			&state, SHEET, // gestures_enabled=
			true, sheet, window, cx,
		)
	}
}

/// [Material Design side sheet](https://m3.material.io/components/side-sheets/overview).
///
/// Side sheets show secondary content anchored to the side of the screen.
///
/// A standard side sheet sits beside the app's content, which keeps working while it is open. The
/// app lays it out at the right end of a row, as tall as the row, with the content before it. As
/// its state opens, it grows from nothing to 256 dp wide, as the sheet in it slides in from off its
/// right edge, so the content beside it narrows by as much. It is hidden while its state is
/// closed. Its state's [`open`](DrawerState::open) and [`close`](DrawerState::close) move it.
///
/// Its children are laid out in a column, as tall as the sheet and padded by the top, the bottom
/// and the right of the safe area, in a sheet on the theme's surface color. The style that the app
/// gives it is the sheet's, though it opens to 256 dp wide, which a width or margin in the style
/// does not change.
///
/// A finger that drags the sheet right closes it, whether or not the app thread is free, and it
/// settles open or closed by the way the finger flings it, and else by which is nearer. Back and an
/// accessibility service's dismiss close an open sheet, and Android's predictive back gesture
/// scales the sheet as it moves.
///
/// Accessibility services see the sheet while it is open, and are told it is a pane titled "Side
/// Sheet", in the user's language.
#[derive(IntoElement)]
#[must_use]
pub struct StandardSideSheet {
	state: Entity<DrawerState>,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for StandardSideSheet {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("StandardSideSheet")
			.field("state", &self.state)
			.finish_non_exhaustive()
	}
}

impl StandardSideSheet {
	/// A sheet whose state is `state`, which shows its children while it is open.
	pub fn new(state: &Entity<DrawerState>) -> Self {
		Self {
			state: state.clone(),
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl ParentElement for StandardSideSheet {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for StandardSideSheet {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for StandardSideSheet {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for StandardSideSheet {}

impl RenderOnce for StandardSideSheet {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			state,
			children,
			style,
			interactivity,
		} = self;
		let scheme = Theme::global(cx).colors.scheme(window);
		let mut sheet = container(&state, SHEET.edge, children, cx)
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.accessibility(|a| a.pane_title(window.host_strings().side_sheet.clone()));
		sheet.style().refine(&style);
		sheet.interactivity().merge(interactivity);
		let drawer = state.read(cx);
		let value = drawer.offset();
		div()
			.id(("standard-side-sheet", state.entity_id().as_u64()))
			.relative()
			.flex_none()
			.h_full()
			.overflow_hidden()
			.bind(value, Bound::width([(0., px(0.)), (1., px(SHEET.width))]))
			.bind(value, Bound::hidden_at(0.))
			.drag(drawer.drag(SHEET, cx))
			.child(
				div()
					.absolute()
					.top_0()
					.left_0()
					.h_full()
					.w(px(SHEET.width))
					.child(sheet),
			)
	}
}
