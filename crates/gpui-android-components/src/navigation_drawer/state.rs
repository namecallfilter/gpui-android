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

//! The state of a navigation drawer.

use std::fmt;
use std::time::Duration;

use futures_channel::oneshot;
use gpui::android::{Drag, DragEnded, DrivenValue, Settled, Timing};
use gpui::prelude::*;
use gpui::{App, Axis, Entity, Pixels, ReadGlobal, Size, Subscription, Task, px};

use crate::Theme;
use crate::bottom_sheet::{BACK_SETTLE_DAMPING_RATIO, BACK_SETTLE_STIFFNESS};
use crate::interactive::ConfirmChange;
use crate::motion::FAST_OUT_SLOW_IN;
use crate::side_back::{BackDistances, BackScale, Edge};

/// Where a sheet that a [`DrawerState`] moves is: at an edge of the window, and as wide as a width,
/// in dp, unless its parent is narrower.
#[derive(Clone, Copy)]
pub(crate) struct Anchor {
	pub(crate) edge: Edge,
	pub(crate) width: f32,
}

/// A navigation drawer's sheet: at the left edge, 360 dp wide, `NavigationDrawerTokens.ContainerWidth`.
pub(super) const DRAWER: Anchor = Anchor {
	edge: Edge::Left,
	width: 360.,
};

const VELOCITY_THRESHOLD: f32 = 400.;
/// `AnchoredDraggableDefaultAnimationSpec` duration (with `FastOutSlowInEasing`).
const SETTLE_DURATION: Duration = Duration::from_millis(256);

/// How much a back gesture scales a drawer's sheet: 12 dp wider from the drawer's edge,
/// `PredictiveBackDrawerMaxScaleXDistanceGrow`, 24 dp narrower from the other,
/// `PredictiveBackDrawerMaxScaleXDistanceShrink`, and 48 dp shorter,
/// `PredictiveBackDrawerMaxScaleYDistance`.
const BACK_DISTANCES: BackDistances = BackDistances {
	grow: 12.,
	shrink: 24.,
	height: 48.,
};

/// Possible values of [`DrawerState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawerValue {
	/// The state of the drawer when it is closed.
	Closed,
	/// The state of the drawer when it is open.
	Open,
}

/// State of the [`ModalNavigationDrawer`](super::ModalNavigationDrawer),
/// [`DismissibleNavigationDrawer`](super::DismissibleNavigationDrawer),
/// [`ModalSideSheet`](crate::ModalSideSheet) and [`StandardSideSheet`](crate::StandardSideSheet).
///
/// The app keeps the state in an entity, which it gives to the drawer it renders, and moves the
/// drawer with [`open`](Self::open) and [`close`](Self::close), whose tasks it need not wait for:
/// the state hears where each motion ends either way. The drawer also closes itself, and a finger
/// opens and closes it, and the state hears where it settles.
pub struct DrawerState {
	confirm: Option<ConfirmChange<DrawerValue>>,
	value: Entity<DrivenValue>,
	back: Entity<DrivenValue>,
	current: DrawerValue,
	target: DrawerValue,
	size: Option<Size<Pixels>>,
	/// Generation counter so superseded motion completions are ignored.
	motions: u32,
	_drags: Subscription,
}

impl fmt::Debug for DrawerState {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("DrawerState")
			.field("current", &self.current)
			.field("target", &self.target)
			.finish_non_exhaustive()
	}
}

impl DrawerState {
	/// The state of a drawer that is `initial` at first.
	pub fn new(initial: DrawerValue, cx: &mut Context<Self>) -> Self {
		let value = cx.new(|cx| DrivenValue::free(number(initial), cx));
		let settle = Timing::spring(BACK_SETTLE_STIFFNESS, BACK_SETTLE_DAMPING_RATIO);
		let back = cx.new(|cx| DrivenValue::back(settle, cx));
		let drags = cx.subscribe(&value, |state, _, ended: &DragEnded, cx| {
			state.dragged(*ended, cx);
		});
		Self {
			confirm: None,
			value,
			back,
			current: initial,
			target: initial,
			size: None,
			motions: 0,
			_drags: drags,
		}
	}

	/// Has the state ask `confirm` whether the user may move the drawer to a value other than its
	/// [current value](Self::current_value), as Compose's `confirmStateChange` does: a drag
	/// settles only on a value that it allows, and a touch on the scrim, back and an accessibility
	/// service's dismiss close the drawer only if it allows that, so that the drawer stays where it
	/// is otherwise. The drawer's own commands, such as [`close`](Self::close), are not asked
	/// about. A drag asks when the drawer renders, so `confirm` reads what the app renders the
	/// drawer from.
	#[must_use]
	pub fn confirm_value_change(
		mut self, confirm: impl Fn(DrawerValue, &App) -> bool + 'static,
	) -> Self {
		self.confirm = Some(Box::new(confirm));
		self
	}

	/// How far the drawer is open, from 0 while it is closed to 1 while it is open, which the host
	/// keeps as the drawer moves, whether or not the app thread is free. An element can
	/// [`bind`](gpui::android::DrivenElement::bind) a prop to it, as one that moves aside as the
	/// drawer opens does.
	#[must_use]
	pub fn offset(&self) -> &Entity<DrivenValue> {
		&self.value
	}

	/// How far the drawer is open, as [`offset`](Self::offset) has it, as the host last told the
	/// app.
	#[must_use]
	pub fn progress(&self, cx: &App) -> f32 {
		self.value.read(cx).number()
	}

	/// Whether the drawer is open.
	#[must_use]
	pub fn is_open(&self) -> bool {
		self.current == DrawerValue::Open
	}

	/// Whether the drawer is closed.
	#[must_use]
	pub fn is_closed(&self) -> bool {
		self.current == DrawerValue::Closed
	}

	/// The current value of the state.
	///
	/// If no swipe or animation is in progress, this corresponds to the value the drawer is
	/// currently in. If a swipe or an animation is in progress, this corresponds to the value the
	/// drawer was in before the swipe or animation started.
	#[must_use]
	pub fn current_value(&self) -> DrawerValue {
		self.current
	}

	/// The target value of the drawer state.
	///
	/// If an animation is running, this is the target value of that animation. Otherwise, it is
	/// the same as the [current value](Self::current_value), during a swipe too.
	#[must_use]
	pub fn target_value(&self) -> DrawerValue {
		self.target
	}

	/// Opens the drawer with the theme's `default_spatial` motion. The returned task finishes once
	/// the drawer is fully opened or the animation has been interrupted, and the state has the
	/// value it moved to then.
	pub fn open(&mut self, cx: &mut Context<Self>) -> Task<()> {
		self.back.update(cx, |back, cx| back.set(0., cx));
		let motion = Theme::global(cx).motion.default_spatial;
		self.animate(DrawerValue::Open, motion, cx)
	}

	/// Closes the drawer with the theme's `fast_effects` motion. The returned task finishes as
	/// [`open`](Self::open)'s does.
	pub fn close(&mut self, cx: &mut Context<Self>) -> Task<()> {
		let motion = Theme::global(cx).motion.fast_effects;
		self.animate(DrawerValue::Closed, motion, cx)
	}

	pub(super) fn back(&self) -> &Entity<DrivenValue> {
		&self.back
	}

	/// The width of the drawer's sheet: as the host last laid it out, or `widest` before the host
	/// has.
	pub(super) fn width(&self, widest: f32) -> Pixels {
		self.size
			.map(|size| size.width)
			.filter(|width| *width > Pixels::ZERO)
			.unwrap_or(px(widest))
	}

	/// Whether the user may move the drawer to `value`: its current value, or one that the app
	/// allows.
	fn allows(&self, value: DrawerValue, cx: &App) -> bool {
		value == self.current
			|| self
				.confirm
				.as_ref()
				.is_none_or(|confirm| confirm(value, cx))
	}

	/// The drag that opens and closes the drawer along the width of its sheet, at `anchor`, and
	/// settles it on the values that the user may move it to.
	pub(crate) fn drag(&self, anchor: Anchor, cx: &App) -> Drag {
		let snap_points = [DrawerValue::Closed, DrawerValue::Open]
			.into_iter()
			.filter(|value| self.allows(*value, cx))
			.map(number);
		Drag::new(Axis::Horizontal, &self.value)
			.travel(self.width(anchor.width) * anchor.edge.sign())
			.snap_points(snap_points)
			.settle(Timing::tween(SETTLE_DURATION, FAST_OUT_SLOW_IN))
			.velocity_threshold(VELOCITY_THRESHOLD)
	}

	/// How a back gesture scales the drawer's sheet at `edge`, once the host has laid it out.
	pub(super) fn back_scale(&self, edge: Edge) -> Option<BackScale> {
		self.size
			.and_then(|size| BackScale::new(size, edge, BACK_DISTANCES))
	}

	pub(super) fn laid_out(&mut self, size: Size<Pixels>, cx: &mut Context<Self>) {
		if self.size != Some(size) {
			self.size = Some(size);
			cx.notify();
		}
	}

	/// Handles back for a sheet at `edge`: closes the drawer, where the app allows it, and, if a
	/// gesture from that edge widened the sheet, narrows it back, as upstream does so that none of
	/// it is left in sight as it closes. A gesture that does not close the drawer leaves it as it
	/// was.
	pub(super) fn backed(&mut self, edge: Edge, cx: &mut Context<Self>) {
		let closes = self.allows(DrawerValue::Closed, cx);
		if !closes || self.back.read(cx).number() * edge.sign() > 0. {
			let settle = Timing::spring(BACK_SETTLE_STIFFNESS, BACK_SETTLE_DAMPING_RATIO);
			self.back
				.update(cx, |back, cx| back.animate_to(0., settle, cx))
				.detach();
		}
		if closes {
			self.close(cx).detach();
		}
	}

	/// Closes the drawer as a touch on its scrim or an accessibility service's dismiss asks, where
	/// the app allows it.
	pub(crate) fn dismissed(&mut self, cx: &mut Context<Self>) {
		if self.allows(DrawerValue::Closed, cx) {
			self.close(cx).detach();
		}
	}

	/// Moves the drawer to `value` with `timing`, and returns a task that finishes once the motion
	/// ends, after the state has heard where it ended.
	fn animate(&mut self, value: DrawerValue, timing: Timing, cx: &mut Context<Self>) -> Task<()> {
		self.target = value;
		self.motions = self
			.motions
			.checked_add(1)
			.expect("an app sends a drawer to fewer than 2^32 values");
		cx.notify();
		let motion = self.motions;
		let moved = self
			.value
			.update(cx, |shown, cx| shown.animate_to(number(value), timing, cx));
		let (arrived, waiting) = oneshot::channel();
		// The state hears where the motion ended whether or not the app waits for it.
		cx.spawn(async move |state, cx| {
			let settled = moved.await;
			// A dropped state has no drawer to tell.
			let _ = state.update(cx, |state, cx| state.arrived(motion, value, settled, cx));
			let _ = arrived.send(());
		})
		.detach();
		cx.foreground_executor().spawn(async move {
			// The motion ends here too if the app quits before it does.
			let _ = waiting.await;
		})
	}

	/// Records where the motion `motion` to `value` ended, unless a later command took over: at
	/// `value` if it got there, and else at the value before, as a finger that takes the drawer
	/// leaves it until the drag ends.
	fn arrived(
		&mut self, motion: u32, value: DrawerValue, settled: Settled, cx: &mut Context<Self>,
	) {
		if motion != self.motions {
			return;
		}
		if let Settled::Completed(_) = settled {
			self.rest_at(value, cx);
		} else {
			self.target = self.current;
		}
		cx.notify();
	}

	fn dragged(&mut self, ended: DragEnded, cx: &mut Context<Self>) {
		let DragEnded::Settled { number, .. } = ended else {
			// A command took the drawer from the finger, and its motion's end tells where it is.
			return;
		};
		let value = if number > 0. {
			DrawerValue::Open
		} else {
			DrawerValue::Closed
		};
		self.rest_at(value, cx);
		cx.notify();
	}

	/// Records that the drawer rests at `value`, where a closed one shows no back gesture.
	fn rest_at(&mut self, value: DrawerValue, cx: &mut Context<Self>) {
		self.current = value;
		self.target = value;
		if value == DrawerValue::Closed {
			self.back.update(cx, |back, cx| back.set(0., cx));
		}
	}
}

fn number(value: DrawerValue) -> f32 {
	match value {
		DrawerValue::Closed => 0.,
		DrawerValue::Open => 1.,
	}
}
