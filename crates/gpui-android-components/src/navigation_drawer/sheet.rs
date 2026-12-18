// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/NavigationDrawer.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/NavigationDrawerTokens.kt`.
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

//! The sheet of a navigation drawer, which holds its content.

use std::fmt;

use gpui::android::{
	AccessibleElement, BackHandlingElement, Bound, DrivenElement, MeasuredElement, SafeAreaElement,
	Sides, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Bounds, Div, Entity, Pixels, ReadGlobal, Stateful, Window, div, px, relative,
};

use super::state::{Anchor, DRAWER, DrawerState, DrawerValue};
use crate::Theme;
use crate::side_back::Edge;

/// The content of a navigation drawer's sheet, which the drawer draws as its kind of drawer has
/// it.
///
/// Its children are laid out in a column, as tall as the drawer and padded by the top, the
/// bottom and the left of the safe area, in a sheet as wide as the drawer up to 360 dp.
#[derive(Default)]
#[must_use]
pub struct DrawerSheet {
	children: Vec<AnyElement>,
}

impl fmt::Debug for DrawerSheet {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DrawerSheet").finish_non_exhaustive()
	}
}

impl DrawerSheet {
	/// A sheet with no content.
	pub fn new() -> Self {
		Self::default()
	}

	/// The sheet of a permanent drawer, in the layout at its left: on the theme's surface color.
	pub(super) fn permanent(self, window: &Window, cx: &App) -> Div {
		let scheme = Theme::global(cx).colors.scheme(window);
		div()
			.flex_none()
			.w(px(DRAWER.width))
			.max_w_full()
			.h_full()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.accessibility(|a| a.pane_title(window.host_strings().navigation_menu.clone()))
			.child(column(self.children, DRAWER.edge))
	}

	/// The sheet of a drawer whose state is `state`, of `kind`, which slides in from off its left
	/// edge as the drawer opens, as [`container`] and [`slide_in`] have it.
	pub(super) fn sliding(
		self, state: &Entity<DrawerState>, kind: Sliding, window: &Window, cx: &App,
	) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let corner = Theme::global(cx).shapes.large;
		let sheet = container(state, DRAWER.edge, self.children, cx)
			.text_color(scheme.on_surface)
			.map(|sheet| match kind {
				Sliding::Modal => sheet
					.bg(scheme.surface_container_low)
					.rounded_tr(corner)
					.rounded_br(corner),
				Sliding::Dismissible => sheet.bg(scheme.surface),
			})
			.accessibility(|a| a.pane_title(window.host_strings().navigation_menu.clone()));
		slide_in(state, DRAWER, sheet, cx)
	}
}

impl ParentElement for DrawerSheet {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

#[derive(Clone, Copy)]
pub(super) enum Sliding {
	/// Over the content and a scrim, on the theme's surface container low color, with the theme's
	/// large corners at its right: `ModalDrawerSheet`.
	Modal,
	/// Beside the content, which it pushes aside, on the theme's surface color:
	/// `DismissibleDrawerSheet`.
	Dismissible,
}

/// The container of a sheet at `edge` whose state is `state`, with `children` in a column padded
/// by the safe area at the top, the bottom and `edge`, which tells the state the size that the host
/// lays it out at. Back closes the sheet while it is open or opening, and its predictive gesture
/// scales the sheet. An accessibility service's dismiss closes the sheet while it is open.
pub(crate) fn container(
	state: &Entity<DrawerState>, edge: Edge, children: Vec<AnyElement>, cx: &App,
) -> Stateful<Div> {
	let drawer = state.read(cx);
	let back = drawer.back();
	let scale = drawer.back_scale(edge);
	let backed = (drawer.target_value() == DrawerValue::Open).then(|| state.clone());
	let dismissed = drawer.is_open().then(|| state.clone());
	let laid_out = state.clone();
	let content = column(children, edge).when_some(scale, |content, scale| {
		content
			.bind(back, scale.content_scale_x())
			.bind(back, scale.content_translate_x())
	});
	div()
		.id(("sheet-container", state.entity_id().as_u64()))
		.flex()
		.size_full()
		.on_layout(move |bounds: &Bounds<Pixels>, _, cx| {
			laid_out.update(cx, |state, cx| state.laid_out(bounds.size, cx));
		})
		.when_some(dismissed, |container, state| {
			container.on_dismiss_action(move |_, _, cx| {
				state.update(cx, |state, cx| state.close(cx).detach());
			})
		})
		.when_some(backed, |container, state| {
			container
				.on_back(move |_, _, cx| state.update(cx, |state, cx| state.backed(edge, cx)))
				.back_value(back)
		})
		.when_some(scale, |container, scale| {
			container
				.bind(back, scale.scale_x())
				.bind(back, scale.translate_x())
				.bind(back, scale.scale_y())
		})
		.child(content)
}

/// `sheet`, as tall as its parent and as wide as `anchor` has it, at the edge of its parent that
/// `anchor` has, which slides in from off that edge as the state `state` opens, and is hidden while
/// it is closed.
pub(crate) fn slide_in(
	state: &Entity<DrawerState>, anchor: Anchor, sheet: impl IntoElement, cx: &App,
) -> Stateful<Div> {
	let value = state.read(cx).value();
	let Anchor { edge, width } = anchor;
	div()
		.id(("sliding-sheet", state.entity_id().as_u64()))
		.absolute()
		.top_0()
		.map(|slid| match edge {
			Edge::Left => slid.left_0(),
			Edge::Right => slid.right_0(),
		})
		.h_full()
		.w(px(width))
		.max_w_full()
		.bind(
			value,
			Bound::translate_x([(0., relative(-edge.sign())), (1., relative(0.))]),
		)
		.bind(value, Bound::hidden_at(0.))
		.child(sheet)
}

fn column(children: Vec<AnyElement>, edge: Edge) -> Div {
	let side = match edge {
		Edge::Left => Sides::LEFT,
		Edge::Right => Sides::RIGHT,
	};
	div()
		.flex()
		.flex_col()
		.size_full()
		.safe_area_padding_at(Sides::TOP | Sides::BOTTOM | side)
		.children(children)
}
