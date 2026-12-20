// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SwipeToDismissBox.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! A box that a swipe dismisses.

use std::fmt;
use std::rc::Rc;

use futures_channel::oneshot;
use gpui::android::{Bound, Drag, DragEnded, DrivenElement, DrivenValue, Settled, Timing};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, ElementId, Entity, EventEmitter, Interactivity, StyleRefinement,
	Subscription, Task, Window, div, px, relative,
};

use crate::interactive::{ConfirmChange, MergedElement};

const POSITIONAL_THRESHOLD: f32 = 56.;
const VELOCITY_THRESHOLD: f32 = 125.;
/// `AnchoredDraggableDefaults.SnapAnimationSpec`: `Spring.StiffnessMedium` and `DampingRatioNoBouncy`.
const SETTLE_STIFFNESS: f32 = 1500.;
const SETTLE_DAMPING_RATIO: f32 = 1.;

/// The directions in which a [`SwipeToDismissBox`] can be dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwipeToDismissBoxValue {
	/// Can be dismissed by swiping in the reading direction.
	StartToEnd,
	/// Can be dismissed by swiping in the reverse of the reading direction.
	EndToStart,
	/// Cannot currently be dismissed.
	Settled,
}

impl SwipeToDismissBoxValue {
	/// How far the content is moved at this value, as a fraction of the box's width toward its end.
	fn offset(self) -> f32 {
		match self {
			Self::StartToEnd => 1.,
			Self::EndToStart => -1.,
			Self::Settled => 0.,
		}
	}

	/// The value that the content rests at once a drag leaves it `offset` toward the box's end.
	fn at(offset: f32) -> Self {
		if offset > 0. {
			Self::StartToEnd
		} else if offset < 0. {
			Self::EndToStart
		} else {
			Self::Settled
		}
	}
}

/// State of the [`SwipeToDismissBox`].
///
/// The app keeps the state in an entity, which it gives to the box it renders, and moves the
/// content with [`reset`](Self::reset), [`dismiss`](Self::dismiss) and [`snap_to`](Self::snap_to).
/// A finger moves it too, and the state hears where it settles. The host moves the content as the
/// finger does, whether or not the app thread is free, and the state hears of it once the content
/// settles.
pub struct SwipeToDismissBoxState {
	confirm: Option<ConfirmChange<SwipeToDismissBoxValue>>,
	offset: Entity<DrivenValue>,
	settled: SwipeToDismissBoxValue,
	/// Generation counter so superseded motion completions are ignored.
	motions: u32,
	_drags: Subscription,
}

impl fmt::Debug for SwipeToDismissBoxState {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("SwipeToDismissBoxState")
			.field("settled", &self.settled)
			.finish_non_exhaustive()
	}
}

struct Dismissed(SwipeToDismissBoxValue);

impl EventEmitter<Dismissed> for SwipeToDismissBoxState {}

impl SwipeToDismissBoxState {
	/// The state of a box whose content is at `initial` at first.
	pub fn new(initial: SwipeToDismissBoxValue, cx: &mut Context<Self>) -> Self {
		let offset = cx.new(|cx| DrivenValue::free(initial.offset(), cx));
		let drags = cx.subscribe(&offset, |state, _, ended: &DragEnded, cx| {
			// A command that takes the content from the finger tells where it ends itself.
			if let DragEnded::Settled { number, .. } = *ended {
				state.settle(SwipeToDismissBoxValue::at(number), cx);
			}
		});
		Self {
			confirm: None,
			offset,
			settled: initial,
			motions: 0,
			_drags: drags,
		}
	}

	/// Has the state ask `confirm` whether a finger may dismiss the content in a direction, as
	/// Compose's `confirmValueChange` does: a swipe that it does not allow settles the content back
	/// in the box. The state's own commands, such as [`dismiss`](Self::dismiss), are not asked
	/// about. A swipe asks when the box renders, so `confirm` reads what the app renders the box
	/// from.
	#[must_use]
	pub fn confirm_value_change(
		mut self, confirm: impl Fn(SwipeToDismissBoxValue, &App) -> bool + 'static,
	) -> Self {
		self.confirm = Some(Box::new(confirm));
		self
	}

	/// How far the content is moved out of the box, from 0 while it is in it to 1 once it is
	/// dismissed either way, as the host last told the app. Its
	/// [`offset`](Self::offset) says which way.
	#[must_use]
	pub fn progress(&self, cx: &App) -> f32 {
		self.offset.read(cx).number().abs()
	}

	/// The value the content is settled at: [`Settled`](SwipeToDismissBoxValue::Settled) while it
	/// rests in the box, and the direction it was dismissed in once it rests out of it. A swipe or
	/// an animation leaves it as it was until the content settles.
	#[must_use]
	pub fn settled_value(&self) -> SwipeToDismissBoxValue {
		self.settled
	}

	/// How far the content is moved toward the box's end, from -1, dismissed from end to start, to
	/// 1, dismissed from start to end, as a fraction of the box's width, which the host keeps as
	/// the content moves. An element of the box's background content can
	/// [`bind`](DrivenElement::bind) a prop to it, as one that shows only while the content is
	/// moved one way does, to have different backgrounds on each side.
	#[must_use]
	pub fn offset(&self) -> &Entity<DrivenValue> {
		&self.offset
	}

	/// Moves the content back into the box, with an animation. The returned task finishes once the
	/// content is there or the animation has been interrupted, and the state has heard where it
	/// ended.
	pub fn reset(&mut self, cx: &mut Context<Self>) -> Task<()> {
		self.animate(SwipeToDismissBoxValue::Settled, cx)
	}

	/// Dismisses the content in `direction`, with an animation, as [`reset`](Self::reset) moves it
	/// back.
	pub fn dismiss(
		&mut self, direction: SwipeToDismissBoxValue, cx: &mut Context<Self>,
	) -> Task<()> {
		self.animate(direction, cx)
	}

	/// Puts the content at `value` at once, with no animation, as a list puts a row whose item is
	/// new back into its box.
	pub fn snap_to(&mut self, value: SwipeToDismissBoxValue, cx: &mut Context<Self>) {
		self.next_motion();
		self.offset
			.update(cx, |offset, cx| offset.set(value.offset(), cx));
		self.settle(value, cx);
	}

	/// Moves the content to `value`, and returns a task that finishes once the motion ends, after
	/// the state has heard where it ended.
	fn animate(&mut self, value: SwipeToDismissBoxValue, cx: &mut Context<Self>) -> Task<()> {
		let motion = self.next_motion();
		let moved = self.offset.update(cx, |offset, cx| {
			offset.animate_to(value.offset(), settle(), cx)
		});
		let (arrived, waiting) = oneshot::channel();
		// The state hears where the motion ended whether or not the app waits for it.
		cx.spawn(async move |state, cx| {
			if let Settled::Completed(_) = moved.await {
				// A dropped state has no box to tell.
				let _ = state.update(cx, |state, cx| {
					if state.motions == motion {
						state.settle(value, cx);
					}
				});
			}
			let _ = arrived.send(());
		})
		.detach();
		cx.foreground_executor().spawn(async move {
			// The motion ends here too if the app quits before it does.
			let _ = waiting.await;
		})
	}

	fn next_motion(&mut self) -> u32 {
		self.motions = self
			.motions
			.checked_add(1)
			.expect("an app moves a box's content fewer than 2^32 times");
		self.motions
	}

	/// Records that the content rests at `value`, and has the state emit it if it is dismissed
	/// there.
	fn settle(&mut self, value: SwipeToDismissBoxValue, cx: &mut Context<Self>) {
		if self.settled == value {
			return;
		}
		self.settled = value;
		if value != SwipeToDismissBoxValue::Settled {
			cx.emit(Dismissed(value));
		}
		cx.notify();
	}
}

fn settle() -> Timing {
	Timing::spring(SETTLE_STIFFNESS, SETTLE_DAMPING_RATIO)
}

type DismissHandler = Rc<dyn Fn(&SwipeToDismissBoxValue, &mut Window, &mut App)>;

/// A box that can be dismissed by swiping left or right: its children are its content, which a
/// finger moves across it, and its [background content](Self::background_content) is stacked
/// behind them and exposed as they move. When the finger lets go, the content settles back in the
/// box, or out of it, dismissed, at the box's start or end, if the finger moved it 56 dp toward
/// that side or flung it there at 125 dp a second or faster.
///
/// The box is as large as its content, which it lays out as a div does, and the background
/// content is laid out in a row the box's size. The host moves the content as the finger does,
/// whether or not the app thread is free. A box whose content is dismissed takes no swipe until
/// the content is back. In a window laid out from right to left, the start is the right.
///
/// The app keeps the box's [`SwipeToDismissBoxState`] in an entity. The style that it gives the
/// box is the box's own.
#[derive(IntoElement)]
#[must_use]
pub struct SwipeToDismissBox {
	id: ElementId,
	state: Entity<SwipeToDismissBoxState>,
	background: Option<AnyElement>,
	start_to_end: bool,
	end_to_start: bool,
	gestures_enabled: bool,
	on_dismiss: Option<DismissHandler>,
	children: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for SwipeToDismissBox {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("SwipeToDismissBox")
			.field("id", &self.id)
			.field("state", &self.state)
			.field("start_to_end", &self.start_to_end)
			.field("end_to_start", &self.end_to_start)
			.field("gestures_enabled", &self.gestures_enabled)
			.finish_non_exhaustive()
	}
}

impl SwipeToDismissBox {
	/// A box whose content `state` moves, which can be dismissed both ways.
	pub fn new(id: impl Into<ElementId>, state: &Entity<SwipeToDismissBoxState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			background: None,
			start_to_end: true,
			end_to_start: true,
			gestures_enabled: true,
			on_dismiss: None,
			children: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Stacks `background` behind the content, in a row as large as the box, exposed as the
	/// content moves. The state's [`offset`](SwipeToDismissBoxState::offset) has it differ on each
	/// side.
	pub fn background_content(mut self, background: impl IntoElement) -> Self {
		self.background = Some(background.into_any_element());
		self
	}

	/// Whether the box can be dismissed from start to end, as it can unless the app says otherwise.
	pub fn enable_dismiss_from_start_to_end(mut self, enabled: bool) -> Self {
		self.start_to_end = enabled;
		self
	}

	/// Whether the box can be dismissed from end to start, as it can unless the app says otherwise.
	pub fn enable_dismiss_from_end_to_start(mut self, enabled: bool) -> Self {
		self.end_to_start = enabled;
		self
	}

	/// Whether a finger can swipe the content, as it can unless the app says otherwise. The state
	/// moves it either way.
	pub fn gestures_enabled(mut self, enabled: bool) -> Self {
		self.gestures_enabled = enabled;
		self
	}

	/// Called with the direction the content was dismissed in once it settles dismissed, whether a
	/// finger or the state dismissed it.
	pub fn on_dismiss(
		mut self, handler: impl Fn(&SwipeToDismissBoxValue, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_dismiss = Some(Rc::new(handler));
		self
	}

	/// The drag that moves the content of `state`, along the axis it is swiped, as far as the box's
	/// width either way that it can be dismissed in, and settles it in the box or dismissed in a
	/// direction that the state allows.
	fn swipe(&self, state: &SwipeToDismissBoxState, cx: &App) -> Option<Drag> {
		let ends = [
			self.end_to_start
				.then_some(SwipeToDismissBoxValue::EndToStart),
			Some(SwipeToDismissBoxValue::Settled),
			self.start_to_end
				.then_some(SwipeToDismissBoxValue::StartToEnd),
		];
		let ends: Vec<SwipeToDismissBoxValue> = ends.into_iter().flatten().collect();
		let (min, max) = (ends.first()?.offset(), ends.last()?.offset());
		let snap_points: Vec<f32> = ends
			.into_iter()
			.filter(|value| {
				*value == SwipeToDismissBoxValue::Settled
					|| state
						.confirm
						.as_ref()
						.is_none_or(|confirm| confirm(*value, cx))
			})
			.map(SwipeToDismissBoxValue::offset)
			.collect();
		(min < max).then(|| {
			Drag::new(Axis::Horizontal, &state.offset)
				.bounds(min..=max)
				.travel(relative(max - min))
				.snap_points(snap_points)
				.settle(settle())
				.velocity_threshold(VELOCITY_THRESHOLD)
				.positional_threshold(px(POSITIONAL_THRESHOLD))
		})
	}
}

impl ParentElement for SwipeToDismissBox {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for SwipeToDismissBox {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for SwipeToDismissBox {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for SwipeToDismissBox {}

impl RenderOnce for SwipeToDismissBox {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let state = self.state.read(cx);
		let offset = state.offset.clone();
		let drag = (self.gestures_enabled && state.settled == SwipeToDismissBoxValue::Settled)
			.then(|| self.swipe(state, cx))
			.flatten();
		if let Some(on_dismiss) = self.on_dismiss {
			let state = &self.state;
			let key = ("swipe-to-dismiss-box", state.entity_id().as_u64());
			let presence = window.use_keyed_state(key, cx, |window, cx| {
				Presence::new(state, Rc::clone(&on_dismiss), window, cx)
			});
			presence.update(cx, |presence, _| presence.on_dismiss = on_dismiss);
		}
		let mut container = div().id(self.id).relative();
		container.style().refine(&self.style);
		container
			.merged(self.interactivity)
			.when_some(drag, DrivenElement::drag)
			.child(div().absolute().inset_0().flex().children(self.background))
			.child(
				div()
					.bind(
						&offset,
						Bound::translate_x([(-1., relative(-1.)), (1., relative(1.))]),
					)
					.children(self.children),
			)
	}
}

/// What a rendered box keeps between renders: the app's listener of the dismissals that its state
/// emits.
struct Presence {
	on_dismiss: DismissHandler,
	_dismissals: Subscription,
}

impl Presence {
	fn new(
		state: &Entity<SwipeToDismissBoxState>, on_dismiss: DismissHandler, window: &mut Window,
		cx: &mut Context<Self>,
	) -> Self {
		let dismissals = cx.subscribe_in(
			state,
			window,
			|presence, _, Dismissed(direction), window, cx| {
				(presence.on_dismiss)(direction, window, cx);
			},
		);
		Self {
			on_dismiss,
			_dismissals: dismissals,
		}
	}
}
