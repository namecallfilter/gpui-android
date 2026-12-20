// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingToolbar.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FloatingToolbarTokens.kt`.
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

//! Material's floating toolbars.

use std::fmt;

use gpui::android::{
	Animated, Bound, DrivenElement, DrivenValue, MeasuredElement, StyledExt, Timing,
	TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	Along, AnyElement, App, Axis, Bounds, Div, ElementId, Entity, Interactivity, Pixels,
	ReadGlobal, Stateful, StyleRefinement, Window, div, px,
};

use super::Colors;
use crate::expansion::Expansion;
use crate::floating_action_button::{Raised, Size as FabSize};
use crate::motion::lerped;
use crate::{BarAction, FloatingActionButton, Theme};

const CONTAINER_SIZE: f32 = 64.;
const CONTENT_PADDING: f32 = 8.;
const TOOLBAR_TO_FAB_GAP: f32 = 8.;
const FAB_COLLAPSED_SIZE: f32 = FabSize::Medium.container();
const FAB_EXPANDED_SIZE: f32 = FabSize::Baseline.container();
const EXPANDED_ELEVATION_WITH_FAB: f32 = 1.;
const FAB_ELEVATION: f32 = 3.;
const FARTHEST_EXIT: f32 = 100_000.;

/// [Material Design floating toolbar](https://m3.material.io/components/toolbars/overview).
///
/// A floating toolbar displays navigation and key actions in a row, or in a column, and floats
/// over the rest of the content. It can be positioned anywhere on the screen, and can hide as the
/// content under it scrolls, with [`exit_always`](Self::exit_always).
///
/// - See [`FloatingToolbar::horizontal`] for one that lays its items out in a row.
/// - See [`FloatingToolbar::vertical`] for one that lays them out in a column.
///
/// The toolbar is in the theme's surface container color, or its primary container color when it
/// is [vibrant](Self::vibrant), with fully rounded ends. Its items are icon buttons, or
/// [custom](BarAction::custom) elements, which it takes with [`item`](Self::item) and
/// [`items`](Self::items), and shows 8 dp in from its edges, in a row at least 64 dp tall or a
/// column at least 64 dp wide. The icons of the standard and outlined ones, and the custom ones,
/// are in the toolbar's content color: the theme's on surface color, or its on primary container
/// color when the toolbar is vibrant. Its [leading](Self::leading_items) and
/// [trailing](Self::trailing_items) items, before and after the others, show only while it is
/// [expanded](Self::expanded), and grow in and shrink out along its axis with the theme's
/// `fast_spatial` as it expands and collapses. A touch on the toolbar reaches nothing under it.
///
/// A toolbar with a [FAB](Self::fab) shows its row or column beside the FAB, with all its items in
/// it, while it is expanded. As it collapses, the row narrows, or the column shortens, to nothing
/// toward the FAB, and the FAB grows from 56 dp square to 80, with the theme's `fast_spatial`.
///
/// The toolbar is where the app lays it out, and the style that the app gives it is its own: with
/// a FAB, that of a box around the toolbar and the FAB, which keeps them in its middle when the app
/// or a parent makes it longer or thicker than they are, as upstream's layout does.
#[derive(IntoElement)]
#[must_use]
pub struct FloatingToolbar {
	id: ElementId,
	axis: Axis,
	expanded: bool,
	leading: Vec<BarAction>,
	items: Vec<BarAction>,
	trailing: Vec<BarAction>,
	fab: Option<FloatingActionButton>,
	fab_at_start: bool,
	vibrant: bool,
	exit: Option<(Entity<DrivenValue>, FloatingToolbarExitDirection)>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

/// Which way a [`FloatingToolbar`] leaves the window as it [exits](FloatingToolbar::exit_always).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatingToolbarExitDirection {
	/// Down, out of the bottom of the window.
	Bottom,
	/// Up, out of its top.
	Top,
	/// Left, out of its start.
	Start,
	/// Right, out of its end.
	End,
}

impl fmt::Debug for FloatingToolbar {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("FloatingToolbar")
			.field("id", &self.id)
			.field("axis", &self.axis)
			.field("expanded", &self.expanded)
			.field("leading", &self.leading)
			.field("items", &self.items)
			.field("trailing", &self.trailing)
			.field("fab", &self.fab)
			.field("fab_at_start", &self.fab_at_start)
			.field("vibrant", &self.vibrant)
			.finish_non_exhaustive()
	}
}

impl FloatingToolbar {
	/// An expanded toolbar that lays its items out in a row.
	pub fn horizontal(id: impl Into<ElementId>) -> Self {
		Self::along(id, Axis::Horizontal)
	}

	/// An expanded toolbar that lays its items out in a column.
	pub fn vertical(id: impl Into<ElementId>) -> Self {
		Self::along(id, Axis::Vertical)
	}

	fn along(id: impl Into<ElementId>, axis: Axis) -> Self {
		Self {
			id: id.into(),
			axis,
			expanded: true,
			leading: Vec::new(),
			items: Vec::new(),
			trailing: Vec::new(),
			fab: None,
			fab_at_start: false,
			vibrant: false,
			exit: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Whether the toolbar is expanded, showing its leading and trailing items, or with a FAB all
	/// its items. While a touch exploration service, such as a screen reader, is on, the toolbar is
	/// expanded whatever this says, since the user reaches only the items in sight.
	pub fn expanded(mut self, expanded: bool) -> Self {
		self.expanded = expanded;
		self
	}

	/// Puts `item` at the end of the toolbar's items, which show whether it is expanded or not,
	/// unless it has a FAB.
	pub fn item(mut self, item: impl Into<BarAction>) -> Self {
		self.items.push(item.into());
		self
	}

	/// Puts `items` at the end of the toolbar's items, in order.
	pub fn items(mut self, items: impl IntoIterator<Item = impl Into<BarAction>>) -> Self {
		self.items.extend(items.into_iter().map(Into::into));
		self
	}

	/// Puts `items` before the toolbar's other items, to show only while it is expanded.
	pub fn leading_items(mut self, items: impl IntoIterator<Item = impl Into<BarAction>>) -> Self {
		self.leading.extend(items.into_iter().map(Into::into));
		self
	}

	/// Puts `items` after the toolbar's other items, to show only while it is expanded.
	pub fn trailing_items(mut self, items: impl IntoIterator<Item = impl Into<BarAction>>) -> Self {
		self.trailing.extend(items.into_iter().map(Into::into));
		self
	}

	/// Shows `fab` after the toolbar's row or column, at its end or under it, and its items only
	/// while it is expanded. The toolbar sizes the FAB and gives it its colors: the theme's primary
	/// container color, or its tertiary container color when the toolbar is vibrant, whatever
	/// size the FAB was made.
	pub fn fab(mut self, fab: FloatingActionButton) -> Self {
		self.fab = Some(fab);
		self
	}

	/// Puts the toolbar's [FAB](Self::fab) before its row or column, at its start or above it.
	pub fn fab_at_start(mut self) -> Self {
		self.fab_at_start = true;
		self
	}

	/// Gives the toolbar the theme's primary container color, its items' icons the theme's on
	/// primary container color, and its FAB the theme's tertiary container color.
	pub fn vibrant(mut self) -> Self {
		self.vibrant = true;
		self
	}

	/// Moves the toolbar toward `direction` by as many dp as `value`, out of the window.
	///
	/// The value is one that the content under the toolbar moves as it scrolls, as a
	/// [`scroll_movement`](DrivenValue::scroll_movement) or a
	/// [`list_movement`](DrivenValue::list_movement) moves, from 0 up to how far the toolbar has to
	/// go to leave the window: its size, 64 dp across its axis or 80 dp with a FAB, and its
	/// distance from that edge, with the safe area there.
	/// The toolbar then leaves as the content scrolls up, and comes back as it scrolls down, as
	/// upstream's `exitAlwaysScrollBehavior` has it. While a touch exploration service, such as
	/// a screen reader, is on, the toolbar stays where the app lays it out, whatever the value.
	pub fn exit_always(
		mut self, value: &Entity<DrivenValue>, direction: FloatingToolbarExitDirection,
	) -> Self {
		self.exit = Some((value.clone(), direction));
		self
	}
}

impl Styled for FloatingToolbar {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for FloatingToolbar {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for FloatingToolbar {}

impl RenderOnce for FloatingToolbar {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let colors = Colors::of(&theme.colors.scheme(window), self.vibrant);
		let timing = theme.motion.fast_spatial;
		let shapes = theme.shapes;
		let touch_exploration = window.is_touch_exploration_enabled();
		let expanded = self.expanded || touch_exploration;
		let expansion =
			window.use_keyed_state(self.id.clone(), cx, |_, cx| Expansion::new(expanded, cx));
		let lengths = window.use_keyed_state(self.id.clone(), cx, |_, _| Lengths::default());
		let measured = *lengths.read(cx);
		let laid_out = if self.fab.is_some() {
			measured.row.is_some()
		} else {
			(self.leading.is_empty() || measured.leading.is_some())
				&& (self.trailing.is_empty() || measured.trailing.is_some())
		};
		// The toolbar moves by how long its parts are laid out, and goes where it is going at once
		// while the host has not laid them out.
		expansion.update(cx, |expansion, cx| {
			if laid_out {
				expansion.go_to(expanded, [timing], cx);
			} else {
				expansion.jump_to(expanded, cx);
			}
		});
		let expansion = expansion.read(cx);
		let shown = Shown::of(expansion);
		let exit = self
			.exit
			.as_ref()
			.filter(|_| !touch_exploration)
			.map(|(value, direction)| (value.clone(), direction.bound()));
		let axis = self.axis;
		if let Some(fab) = self.fab {
			let fab = fab.in_toolbar(
				Raised {
					container: colors.fab_container,
					content: colors.fab_content,
					elevation: FAB_ELEVATION,
				},
				&shapes,
			);
			let items = self
				.leading
				.into_iter()
				.chain(self.items)
				.chain(self.trailing);
			let toolbar = WithFab {
				id: self.id,
				axis,
				at_start: self.fab_at_start,
				row_length: measured.row,
				shown,
				expanded: expansion.expanded(),
				timing,
			}
			.drawn(colors, colors.items(items), fab, &lengths);
			placed(toolbar, &self.style, self.interactivity, exit).into_any_element()
		} else {
			let leading = (!self.leading.is_empty()).then(|| {
				let items = colors.items(self.leading);
				Part::Leading.drawn(axis, shown.clone(), measured.leading, &lengths, items)
			});
			let trailing = (!self.trailing.is_empty()).then(|| {
				let items = colors.items(self.trailing);
				Part::Trailing.drawn(axis, shown, measured.trailing, &lengths, items)
			});
			let toolbar = div()
				.id(self.id)
				.occlude()
				.flex()
				.map(|toolbar| match axis {
					Axis::Horizontal => toolbar.flex_row().min_h(px(CONTAINER_SIZE)),
					Axis::Vertical => toolbar.flex_col().min_w(px(CONTAINER_SIZE)),
				})
				.items_center()
				.justify_center()
				.p(px(CONTENT_PADDING))
				.rounded_full()
				.overflow_hidden()
				.bg(colors.container)
				.children(leading)
				.child(along(div().flex().items_center(), axis).children(colors.items(self.items)))
				.children(trailing);
			placed(toolbar, &self.style, self.interactivity, exit).into_any_element()
		}
	}
}

/// `toolbar` with the style and the interactivity that the app gives it, moved by its exit value if
/// it has one.
fn placed<E: Styled + InteractiveElement>(
	mut toolbar: E, style: &StyleRefinement, app: Interactivity,
	exit: Option<(Entity<DrivenValue>, Bound)>,
) -> E {
	toolbar.style().refine(style);
	toolbar.interactivity().merge(app);
	match exit {
		Some((value, bound)) => toolbar.bind(&value, bound),
		None => toolbar,
	}
}

impl FloatingToolbarExitDirection {
	/// How a toolbar that exits this way follows its value: one dp for each the value moves.
	fn bound(self) -> Bound {
		let toward = [(0., px(0.)), (FARTHEST_EXIT, px(FARTHEST_EXIT))];
		let away = [(0., px(0.)), (FARTHEST_EXIT, px(-FARTHEST_EXIT))];
		match self {
			Self::Bottom => Bound::translate_y(toward),
			Self::Top => Bound::translate_y(away),
			Self::Start => Bound::translate_x(away),
			Self::End => Bound::translate_x(toward),
		}
	}
}

fn along(element: Div, axis: Axis) -> Div {
	match axis {
		Axis::Horizontal => element.flex_row(),
		Axis::Vertical => element.flex_col(),
	}
}

/// How long `element` is along `axis`, as `stops` say for the toolbar's value.
fn length_bound(axis: Axis, stops: [(f32, Pixels); 2]) -> Bound {
	match axis {
		Axis::Horizontal => Bound::width(stops),
		Axis::Vertical => Bound::height(stops),
	}
}

/// The stops of a length that goes from nothing, while a toolbar is collapsed, to `length` dp,
/// while it is expanded, and on past it as far as a spring carries the toolbar's value.
fn grown(length: f32) -> [(f32, Pixels); 2] {
	[(0., px(0.)), (2., px(2. * length))]
}

#[derive(Clone)]
enum Shown {
	Expanded,
	Collapsed,
	Moving {
		value: Entity<DrivenValue>,
		expanding: bool,
	},
}

impl Shown {
	fn of(expansion: &Expansion) -> Self {
		match (expansion.moving(), expansion.expanded()) {
			(true, expanding) => Self::Moving {
				value: expansion.value().clone(),
				expanding,
			},
			(false, true) => Self::Expanded,
			(false, false) => Self::Collapsed,
		}
	}
}

/// The items of a toolbar without a FAB that show only while it is expanded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
	Leading,
	Trailing,
}

impl Part {
	/// The part of a toolbar along `axis`, shown as `shown` says, that holds `items`: a box that
	/// is as long as they are while the toolbar is expanded, no length while it is collapsed, and
	/// `length` dp long as the toolbar's value grows it from nothing while it moves. The items keep
	/// their length and the side of the box that upstream's transitions grow and shrink them from:
	/// in a row, a leading part grows from its start and shrinks toward its end, and a trailing one
	/// the other way, and in a column, a leading part grows from and shrinks toward its bottom, and
	/// a trailing one its top.
	fn drawn(
		self, axis: Axis, shown: Shown, length: Option<f32>, lengths: &Entity<Lengths>,
		items: impl IntoIterator<Item = AnyElement>,
	) -> Div {
		let items = along(div().flex().flex_none().items_center(), axis)
			.on_layout(keep(lengths.clone(), axis, self.into()))
			.children(items);
		let part = along(div().flex().flex_none().overflow_hidden(), axis);
		match (shown, length) {
			(Shown::Expanded, _) => part.child(items),
			(Shown::Moving { value, expanding }, Some(length)) => {
				let at_start = match axis {
					Axis::Horizontal => (self == Self::Leading) == expanding,
					Axis::Vertical => self == Self::Trailing,
				};
				part.bind(&value, length_bound(axis, grown(length)))
					.map(|part| {
						if at_start {
							part.justify_start()
						} else {
							part.justify_end()
						}
					})
					.child(items)
			}
			(Shown::Collapsed | Shown::Moving { .. }, _) => {
				let part = match axis {
					Axis::Horizontal => part.w(px(0.)),
					Axis::Vertical => part.h(px(0.)),
				};
				part.child(items.invisible())
			}
		}
	}
}

/// A toolbar with a FAB, beside its row or column of items.
struct WithFab {
	id: ElementId,
	axis: Axis,
	at_start: bool,
	/// How long the row or column is laid out, once the host has.
	row_length: Option<f32>,
	shown: Shown,
	expanded: bool,
	timing: Timing,
}

impl WithFab {
	/// The toolbar and its FAB in the middle of a box around them. They are in a box as long as
	/// the row or column of `items` and the gap and FAB beside it expanded, and as thick as the
	/// FAB is collapsed, as upstream's layout is. In that box the toolbar is in the middle across
	/// its axis, with its end toward the FAB fixed and its other end where it grows to, and the
	/// FAB is at its end or start.
	fn drawn(
		self, colors: Colors, items: impl IntoIterator<Item = AnyElement>, fab: Stateful<Div>,
		lengths: &Entity<Lengths>,
	) -> Div {
		let Self {
			id,
			axis,
			at_start,
			row_length,
			shown,
			expanded,
			timing,
		} = self;
		let row = along(div().flex().flex_none().items_center(), axis)
			.p(px(CONTENT_PADDING))
			.on_layout(keep(lengths.clone(), axis, Measured::Row))
			.children(items);
		let beside = TOOLBAR_TO_FAB_GAP + FAB_EXPANDED_SIZE;
		let toolbar = along(div().flex().flex_none(), axis)
			.id(id)
			.occlude()
			.map(|toolbar| match axis {
				Axis::Horizontal => toolbar.min_h(px(CONTAINER_SIZE)),
				Axis::Vertical => toolbar.min_w(px(CONTAINER_SIZE)),
			})
			.overflow_hidden()
			.rounded_full()
			.bg(colors.container)
			.elevation(px(if expanded {
				EXPANDED_ELEVATION_WITH_FAB
			} else {
				0.
			}))
			.transition(Animated::Elevation, timing);
		let toolbar = match (&shown, row_length) {
			(Shown::Expanded, _) => toolbar.child(row),
			(Shown::Moving { value, .. }, Some(length)) => toolbar
				.bind(value, length_bound(axis, grown(length)))
				.child(row),
			// The box takes its length from the toolbar until the host lays the row out, so a
			// collapsed toolbar keeps the row's length until then, hidden.
			(Shown::Collapsed | Shown::Moving { .. }, None) => toolbar.invisible().child(row),
			(Shown::Collapsed, Some(_)) => {
				let toolbar = match axis {
					Axis::Horizontal => toolbar.w(px(0.)),
					Axis::Vertical => toolbar.h(px(0.)),
				};
				toolbar.child(row.invisible())
			}
		};
		let fab = match &shown {
			Shown::Expanded => fab.size(px(FAB_EXPANDED_SIZE)),
			Shown::Collapsed => fab.size(px(FAB_COLLAPSED_SIZE)),
			Shown::Moving { value, .. } => {
				let stops = lerped(FAB_COLLAPSED_SIZE, FAB_EXPANDED_SIZE);
				fab.bind(value, Bound::width(stops))
					.bind(value, Bound::height(stops))
			}
		};
		let fab = div()
			.absolute()
			.flex()
			.items_center()
			.justify_center()
			.map(|holder| match (axis, at_start) {
				(Axis::Horizontal, false) => holder.top_0().right_0().h(px(FAB_COLLAPSED_SIZE)),
				(Axis::Horizontal, true) => holder.top_0().left_0().h(px(FAB_COLLAPSED_SIZE)),
				(Axis::Vertical, false) => holder.left_0().bottom_0().w(px(FAB_COLLAPSED_SIZE)),
				(Axis::Vertical, true) => holder.left_0().top_0().w(px(FAB_COLLAPSED_SIZE)),
			})
			.child(fab);
		// The host tells the app how long the row is only once it lays the row out, after the
		// first render, so until then the box takes its length from what is in it.
		let length = row_length.map(|row| px(row + beside));
		let held = along(div().relative().flex().flex_none().items_center(), axis)
			.map(|holder| match axis {
				Axis::Horizontal => holder.h(px(FAB_COLLAPSED_SIZE)).when_some(length, Div::w),
				Axis::Vertical => holder.w(px(FAB_COLLAPSED_SIZE)).when_some(length, Div::h),
			})
			.map(|holder| match (axis, at_start) {
				(Axis::Horizontal, false) => holder.justify_end().pr(px(beside)),
				(Axis::Horizontal, true) => holder.justify_start().pl(px(beside)),
				(Axis::Vertical, false) => holder.justify_end().pb(px(beside)),
				(Axis::Vertical, true) => holder.justify_start().pt(px(beside)),
			})
			.child(toolbar)
			.child(fab);
		// Compose centres upstream's layout in room longer than it, as when a column stretches a
		// row or the app sizes it, and the layout centres itself in room thicker than it. This box
		// takes that room, and the one in it keeps its length whether the host has measured the
		// row or not.
		along(
			div().flex().flex_none().justify_center().items_center(),
			axis,
		)
		.child(held)
	}
}

/// How long the host last laid out each part of a toolbar along its axis, once it has.
#[derive(Debug, Default, Clone, Copy)]
struct Lengths {
	leading: Option<f32>,
	trailing: Option<f32>,
	/// The row or column of a toolbar with a FAB.
	row: Option<f32>,
}

#[derive(Clone, Copy)]
enum Measured {
	Leading,
	Trailing,
	Row,
}

impl From<Part> for Measured {
	fn from(part: Part) -> Self {
		match part {
			Part::Leading => Self::Leading,
			Part::Trailing => Self::Trailing,
		}
	}
}

/// A listener of the frame of a toolbar's part that keeps how long it is along `axis` in
/// `lengths`, and renders the window again when that changes.
fn keep(
	lengths: Entity<Lengths>, axis: Axis, part: Measured,
) -> impl Fn(&Bounds<Pixels>, &mut Window, &mut App) + 'static {
	move |bounds, _, cx| {
		let laid_out = Some(f32::from(bounds.size.along(axis)));
		lengths.update(cx, |lengths, cx| {
			let length = match part {
				Measured::Leading => &mut lengths.leading,
				Measured::Trailing => &mut lengths.trailing,
				Measured::Row => &mut lengths.row,
			};
			if *length != laid_out {
				*length = laid_out;
				cx.notify();
			}
		});
	}
}
