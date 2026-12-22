// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/TimePicker.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/TimePickerTokens.kt`.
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

//! Material's time picker: the hour and the minute over a clock dial that picks them.

use std::time::Duration;

use gpui::android::{
	Accessibility, AccessibleElement, Animated, Bound, ClickSource, CubicBezier, Drag, DragEnded,
	DrivenElement, DrivenValue, LayoutDirection, Settled, Timing, TransitionElement, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	App, Axis, ClickEvent, Context, Div, ElementId, Entity, Interactivity, Point, ReadGlobal,
	Refineable, Rgba, Stateful, StyleRefinement, Subscription, Task, Window, div, point, px,
};

use super::parts;
use super::state::{TimePickerSelectionMode, TimePickerState};
use crate::{Theme, TypeStyleExt};

const DIAL_SIZE: f32 = 256.;
const OUTER_RADIUS: f32 = 101.;
const INNER_RADIUS: f32 = 69.;
const INNER_REACH: f32 = 74.;
const NUMBER_SIZE: f32 = 48.;
const HANDLE_SIZE: f32 = 48.;
const CENTER_SIZE: f32 = 8.;
const TRACK_WIDTH: f32 = 2.;
const DISPLAY_HEIGHT: f32 = 80.;
const DISPLAY_MARGIN: f32 = 36.;
const DIAL_MARGIN: f32 = 24.;
const SWITCH_DELAY: Duration = Duration::from_millis(100);
const HOUR_ANGLE: f32 = 30.;
const MINUTE_ANGLE: f32 = 6.;
/// Bound range for continuous hand rotation (±1000 turns).
const HAND_TURNS: f32 = 360_000.;

/// [Material Design time picker](https://m3.material.io/components/time-pickers/overview).
///
/// Time pickers help users select and set a specific time.
///
/// Shows a picker that allows the user to select time. Subscribe to updates through
/// [`TimePickerState`].
///
/// The picker shows the hour and the minute of its state in boxes, which have its clock dial pick
/// the one that is clicked, and AM and PM buttons beside them on the 12-hour clock. Under them is
/// a dial 256 dp wide with the hours, and an inner ring of the hours after noon on the 24-hour
/// clock, or the minutes in fives. A tap on the dial picks the number nearest it, and a drag the
/// hour or the minute that the finger points at, with the hand following the finger. Once an hour
/// is picked, the dial moves on to the minutes, unless touch exploration is on. The picker lays
/// these out in a column, centered, and keeps where its hand is with
/// [`Window::use_keyed_state`] by its id.
///
/// Accessibility services read the boxes as radio buttons that pick the hour and the minute,
/// with what they show, the AM and PM buttons as checkboxes and each number on the dial as one
/// that can be picked, in the user's language. The time shows from left to right in a window laid
/// out from right to left too, as do the numbers on the dial.
#[derive(IntoElement)]
#[must_use]
pub struct TimePicker {
	id: ElementId,
	state: Entity<TimePickerState>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl TimePicker {
	/// A time picker of `state`, whose `id` keeps where its hand is.
	pub fn new(id: impl Into<ElementId>, state: &Entity<TimePickerState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl Styled for TimePicker {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TimePicker {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TimePicker {}

impl RenderOnce for TimePicker {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let direction = window.layout_direction();
		let auto_switch = !window.is_touch_exploration_enabled();
		let dial = window.use_keyed_state(self.id.clone(), cx, |_, cx| Dial::new(&self.state, cx));
		dial.update(cx, |dial, cx| {
			dial.follow(&self.state, auto_switch, direction, cx);
		});
		let picker = self.state.read(cx);
		let hour = parts::time_selector(
			TimePickerSelectionMode::Hour,
			picker.hour_for_display(),
			true,
			DISPLAY_HEIGHT,
			&self.state,
			window,
			cx,
		);
		let minute = parts::time_selector(
			TimePickerSelectionMode::Minute,
			picker.minute(),
			true,
			DISPLAY_HEIGHT,
			&self.state,
			window,
			cx,
		);
		let display = parts::clock_display(
			hour,
			minute,
			DISPLAY_HEIGHT,
			Theme::global(cx).typography.display_large,
			&self.state,
			window,
			cx,
		);
		let face = face(&dial, picker, direction, window, cx)
			.mt(px(DISPLAY_MARGIN))
			.mb(px(DIAL_MARGIN));
		let mut root = div();
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		root.id(self.id)
			.flex()
			.flex_col()
			.items_center()
			.child(display)
			.child(face)
	}
}

fn face(
	dial: &Entity<Dial>, picker: &TimePickerState, direction: LayoutDirection, window: &Window,
	cx: &App,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let strings = window.host_strings();
	let selection = picker.selection();
	let is_24_hour = picker.is_24_hour();
	let radius = hand_radius(picker);
	let rest = on_dial(Pointed::of(picker).angle(), radius);
	let screen = |color: Rgba| {
		div()
			.id(match selection {
				TimePickerSelectionMode::Hour => "hours",
				TimePickerSelectionMode::Minute => "minutes",
			})
			.absolute()
			.top_0()
			.left_0()
			.size(px(DIAL_SIZE))
			.text_color(color)
			.transition(Animated::Opacity, theme.motion.default_effects)
			.entrance(|style| style.opacity(0.))
			.exit(|style| style.opacity(0.))
	};
	let pickable = numbers(selection, is_24_hour).map(|number| {
		let at = on_dial(number.angle, number.radius);
		let selected =
			(rest.x - at.x).abs() < NUMBER_SIZE / 2. && (rest.y - at.y).abs() < NUMBER_SIZE / 2.;
		let label = parts::number_label(selection, is_24_hour, number.value, strings);
		let dial = dial.clone();
		number_box(number, direction)
			.id(("number", usize::from(number.value)))
			.accessibility(|a| a.label(label).selected(selected))
			.on_click(move |event: &ClickEvent, _, cx| {
				let auto_switch = match event.source() {
					ClickSource::Touch | ClickSource::Mouse => return,
					ClickSource::Keyboard => false,
					ClickSource::Accessibility => dial.read(cx).auto_switch,
				};
				let finger = Finger {
					angle: number.angle,
					distance: number.radius,
				};
				dial.update(cx, |dial, cx| dial.pick(finger, None, auto_switch, cx));
			})
	});
	let under_handle = numbers(selection, is_24_hour).map(|number| number_box(number, direction));
	let dial = dial.read(cx);
	let hand = hand(
		dial,
		radius,
		screen(scheme.on_primary).children(under_handle),
		scheme.primary,
	);
	let drag = Drag::position(Axis::Horizontal, &dial.x)
		.presses(&dial.press)
		.across(Drag::position(Axis::Vertical, &dial.y));
	div()
		.id("dial")
		.relative()
		.flex_none()
		.size(px(DIAL_SIZE))
		.rounded_full()
		.bg(scheme.surface_container_highest)
		.type_style(theme.typography.body_large)
		.drag(drag)
		.child(
			screen(scheme.on_surface)
				.accessibility(Accessibility::selectable_group)
				.children(pickable),
		)
		.child(hand)
}

/// The hand of `dial`, which reaches `radius` from the middle of the dial, in `color`. Its handle
/// shows `under_handle`, the numbers of the dial as they are drawn under it, where they are.
fn hand(dial: &Dial, radius: f32, under_handle: impl IntoElement, color: Rgba) -> Div {
	let handle_left = (DIAL_SIZE - HANDLE_SIZE) / 2.;
	let handle_top = DIAL_SIZE / 2. - radius - HANDLE_SIZE / 2.;
	let handle = div()
		.absolute()
		.left(px(handle_left))
		.top(px(handle_top))
		.size(px(HANDLE_SIZE))
		.rounded_full()
		.overflow_hidden()
		.bg(color)
		.child(
			div()
				.absolute()
				.left(px(-handle_left))
				.top(px(-handle_top))
				.size(px(DIAL_SIZE))
				.bind(
					&dial.hand,
					Bound::rotate([(-HAND_TURNS, HAND_TURNS), (HAND_TURNS, -HAND_TURNS)]),
				)
				.child(under_handle),
		);
	let track = div()
		.absolute()
		.left(px((DIAL_SIZE - TRACK_WIDTH) / 2.))
		.top(px(handle_top + HANDLE_SIZE))
		.w(px(TRACK_WIDTH))
		.h(px(radius - HANDLE_SIZE / 2.))
		.bg(color);
	let center = div()
		.absolute()
		.left(px((DIAL_SIZE - CENTER_SIZE) / 2.))
		.top(px((DIAL_SIZE - CENTER_SIZE) / 2.))
		.size(px(CENTER_SIZE))
		.rounded_full()
		.bg(color);
	div()
		.absolute()
		.top_0()
		.left_0()
		.size(px(DIAL_SIZE))
		.bind(
			&dial.hand,
			Bound::rotate([(-HAND_TURNS, -HAND_TURNS), (HAND_TURNS, HAND_TURNS)]),
		)
		.accessibility(Accessibility::hidden)
		.child(track)
		.child(handle)
		.child(center)
}

fn number_box(number: Number, direction: LayoutDirection) -> Div {
	let at = on_dial(number.angle, number.radius);
	let x = match direction {
		LayoutDirection::LeftToRight => at.x,
		LayoutDirection::RightToLeft => DIAL_SIZE - at.x,
	};
	div()
		.absolute()
		.left(px(x - NUMBER_SIZE / 2.))
		.top(px(at.y - NUMBER_SIZE / 2.))
		.size(px(NUMBER_SIZE))
		.flex()
		.items_center()
		.justify_center()
		.child(number.value.to_string())
}

/// A number on the dial.
#[derive(Clone, Copy)]
struct Number {
	value: u8,
	/// Where it is around the dial, in degrees clockwise from the top.
	angle: f32,
	/// How far it is from the middle of the dial.
	radius: f32,
}

fn numbers(selection: TimePickerSelectionMode, is_24_hour: bool) -> impl Iterator<Item = Number> {
	let rings = if is_24_hour && selection == TimePickerSelectionMode::Hour {
		24
	} else {
		12
	};
	(0..rings).map(move |index| {
		let position = index % 12;
		let value = match selection {
			TimePickerSelectionMode::Minute => position * 5,
			TimePickerSelectionMode::Hour if is_24_hour => index,
			TimePickerSelectionMode::Hour if position == 0 => 12,
			TimePickerSelectionMode::Hour => position,
		};
		Number {
			value,
			angle: f32::from(position) * HOUR_ANGLE,
			radius: if index < 12 {
				OUTER_RADIUS
			} else {
				INNER_RADIUS
			},
		}
	})
}

/// How far from the middle of the dial the hand of `picker` reaches: to the inner ring for an hour
/// after noon on the 24-hour clock, and to the numbers otherwise.
fn hand_radius(picker: &TimePickerState) -> f32 {
	let inner = picker.is_24_hour()
		&& picker.is_pm()
		&& picker.selection() == TimePickerSelectionMode::Hour;
	if inner { INNER_RADIUS } else { OUTER_RADIUS }
}

/// The point of the dial `radius` from its middle at `angle` degrees clockwise from the top, from
/// its left and its top.
fn on_dial(angle: f32, radius: f32) -> Point<f32> {
	let (sin, cos) = angle.to_radians().sin_cos();
	point(DIAL_SIZE / 2. + radius * sin, DIAL_SIZE / 2. - radius * cos)
}

/// Where a finger is on the dial.
#[derive(Clone, Copy)]
struct Finger {
	/// In degrees clockwise from the top, from 0 to 360.
	angle: f32,
	/// From the middle of the dial.
	distance: f32,
}

/// What the hand of a dial points at: the hour of the 12-hour clock or the minute that it picks.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Pointed {
	selection: TimePickerSelectionMode,
	at: u8,
}

impl Pointed {
	fn of(picker: &TimePickerState) -> Self {
		let selection = picker.selection();
		let at = match selection {
			TimePickerSelectionMode::Hour => picker.hour() % 12,
			TimePickerSelectionMode::Minute => picker.minute(),
		};
		Self { selection, at }
	}

	/// In degrees clockwise from the top.
	fn angle(self) -> f32 {
		let step = match self.selection {
			TimePickerSelectionMode::Hour => HOUR_ANGLE,
			TimePickerSelectionMode::Minute => MINUTE_ANGLE,
		};
		f32::from(self.at) * step
	}
}

/// What a time picker keeps between renders: where a finger is on its dial, which the host moves,
/// and where its hand points.
///
/// A tap sets both values of the finger, and each emits [`DragEnded`]. So does a drag, which
/// presses `press` while it runs, and moves the values with the finger, and the hand with them.
struct Dial {
	state: Entity<TimePickerState>,
	/// How far across the dial the finger is, from its left, or its right in a window laid out
	/// from right to left, and how far down, as fractions of its size.
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
	press: Entity<DrivenValue>,
	/// How far the hand is turned, in degrees clockwise from the top.
	hand: Entity<DrivenValue>,
	/// The angle that the hand was last sent to, which it is at or moves to, after as many turns
	/// as it has made.
	turned: f32,
	/// What the hand points at, or moves to, unless a finger moves it.
	shown: Pointed,
	/// Whether a finger moves the hand in a drag that has not ended.
	dragging: bool,
	/// The axis of the value of the two whose drag has ended while the other's has not.
	ended: Option<Axis>,
	auto_switch: bool,
	direction: LayoutDirection,
	/// The move on to the minutes after an hour is picked, which a later pick or drag stops.
	switch: Option<Task<()>>,
	_subscriptions: [Subscription; 5],
}

impl Dial {
	fn new(state: &Entity<TimePickerState>, cx: &mut Context<Self>) -> Self {
		let x = cx.new(|cx| DrivenValue::free(0.5, cx));
		let y = cx.new(|cx| DrivenValue::free(0.5, cx));
		let at_once = Timing::tween(Duration::ZERO, CubicBezier::LINEAR);
		let press = cx.new(|cx| DrivenValue::pressed(at_once, at_once, cx));
		let shown = Pointed::of(state.read(cx));
		let hand = cx.new(|cx| DrivenValue::free(shown.angle(), cx));
		let subscriptions = [
			cx.observe(&x, |dial, _, cx| dial.moved(cx)),
			cx.observe(&y, |dial, _, cx| dial.moved(cx)),
			cx.observe(&press, |dial, press, cx| {
				if press.read(cx).number() > 0. {
					dial.dragging = true;
					dial.moved(cx);
				}
			}),
			cx.subscribe(&x, |dial, _, _: &DragEnded, cx| {
				dial.ended(Axis::Horizontal, cx);
			}),
			cx.subscribe(&y, |dial, _, _: &DragEnded, cx| {
				dial.ended(Axis::Vertical, cx);
			}),
		];
		Self {
			state: state.clone(),
			x,
			y,
			press,
			hand,
			turned: shown.angle(),
			shown,
			dragging: false,
			ended: None,
			auto_switch: true,
			direction: LayoutDirection::LeftToRight,
			switch: None,
			_subscriptions: subscriptions,
		}
	}

	/// Takes what the picker renders with, and points the hand at what `state` picks once it
	/// picks something else: with the theme's `default_spatial` motion once it picks the other
	/// of the hour and the minute, and at once otherwise, unless a finger moves the hand.
	fn follow(
		&mut self, state: &Entity<TimePickerState>, auto_switch: bool, direction: LayoutDirection,
		cx: &mut Context<Self>,
	) {
		if self.state != *state {
			self.state = state.clone();
		}
		self.auto_switch = auto_switch;
		self.direction = direction;
		let now = Pointed::of(self.state.read(cx));
		if self.dragging || now == self.shown {
			return;
		}
		let motion = (now.selection != self.shown.selection)
			.then(|| Theme::global(cx).motion.default_spatial);
		if let Some(settled) = self.turn(motion, cx) {
			settled.detach();
		}
	}

	/// Has the hand and the time follow the finger while it drags.
	fn moved(&mut self, cx: &mut Context<Self>) {
		if !self.dragging {
			return;
		}
		self.switch = None;
		let finger = self.finger(cx);
		self.state
			.update(cx, |state, cx| point_at(state, finger, 1, cx));
		self.shown = Pointed::of(self.state.read(cx));
		self.turned = nearest(self.turned, finger.angle);
		let turned = self.turned;
		self.hand.update(cx, |hand, cx| hand.set(turned, cx));
	}

	/// Takes the end of the drag of the value along `axis`, and once both have ended, the tap or
	/// the drag that they ended.
	fn ended(&mut self, axis: Axis, cx: &mut Context<Self>) {
		match self.ended {
			Some(ended) if ended != axis => self.ended = None,
			_ => {
				self.ended = Some(axis);
				return;
			}
		}
		if self.dragging {
			self.dragging = false;
			if self.auto_switch {
				self.state.update(cx, |state, cx| {
					state.set_selection(TimePickerSelectionMode::Minute, cx);
				});
			}
			let motion = Theme::global(cx).motion.default_spatial;
			if let Some(settled) = self.turn(Some(motion), cx) {
				settled.detach();
			}
		} else {
			let finger = self.finger(cx);
			let motion = Theme::global(cx).motion.default_spatial;
			self.pick(finger, Some(motion), self.auto_switch, cx);
		}
	}

	/// Picks the number nearest `finger`, and turns the hand to it with `motion`, or at once
	/// without one. Once the hand is there, a picked hour has the dial move on to the minutes
	/// 100 ms later if `auto_switch`.
	fn pick(
		&mut self, finger: Finger, motion: Option<Timing>, auto_switch: bool,
		cx: &mut Context<Self>,
	) {
		let selection = self.state.read(cx).selection();
		self.state
			.update(cx, |state, cx| point_at(state, finger, 5, cx));
		let settled = self.turn(motion, cx);
		self.switch = (auto_switch && selection == TimePickerSelectionMode::Hour).then(|| {
			let state = self.state.clone();
			cx.spawn(async move |_, cx| {
				if let Some(settled) = settled {
					settled.await;
				}
				cx.background_executor().timer(SWITCH_DELAY).await;
				state.update(cx, |state, cx| {
					state.set_selection(TimePickerSelectionMode::Minute, cx);
				});
			})
		});
	}

	/// Turns the hand to what the state picks, the shorter way, with `motion`, or at once without
	/// one, and returns how the motion settles.
	fn turn(&mut self, motion: Option<Timing>, cx: &mut Context<Self>) -> Option<Task<Settled>> {
		self.shown = Pointed::of(self.state.read(cx));
		self.turned = nearest(self.turned, self.shown.angle());
		let turned = self.turned;
		self.hand.update(cx, |hand, cx| {
			if let Some(motion) = motion {
				Some(hand.animate_to(turned, motion, cx))
			} else {
				hand.set(turned, cx);
				None
			}
		})
	}

	/// Where the finger is, as its values last said.
	fn finger(&self, cx: &App) -> Finger {
		let x = self.x.read(cx).number();
		let x = match self.direction {
			LayoutDirection::LeftToRight => x,
			LayoutDirection::RightToLeft => 1. - x,
		};
		let dx = (x - 0.5) * DIAL_SIZE;
		let dy = (self.y.read(cx).number() - 0.5) * DIAL_SIZE;
		Finger {
			angle: dx.atan2(-dy).to_degrees().rem_euclid(360.),
			distance: dx.hypot(dy),
		}
	}
}

/// Sets the hour or the minute that `state` picks to the one nearest `finger`, of the minutes in
/// steps of `minutes`, and an hour to the inner ring's, after noon, where the finger is near the
/// middle of a dial of the 24-hour clock.
fn point_at(
	state: &mut TimePickerState, finger: Finger, minutes: u8, cx: &mut Context<TimePickerState>,
) {
	match state.selection() {
		TimePickerSelectionMode::Hour => {
			let pm = if state.is_24_hour() {
				finger.distance < INNER_REACH
			} else {
				state.is_pm()
			};
			let hour = steps(finger.angle, HOUR_ANGLE, 12) + if pm { 12 } else { 0 };
			if hour != state.hour() {
				state.set_hour(hour, cx);
			}
		}
		TimePickerSelectionMode::Minute => {
			let step = f32::from(minutes) * MINUTE_ANGLE;
			let minute = steps(finger.angle, step, 60 / minutes) * minutes;
			if minute != state.minute() {
				state.set_minute(minute, cx);
			}
		}
	}
}

/// Which of `count` steps of `step` degrees around the dial `angle` is nearest.
#[expect(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "the angle is from 0 to 360 degrees, so the steps to it are from 0 to 360 / step"
)]
fn steps(angle: f32, step: f32, count: u8) -> u8 {
	(angle / step).round() as u8 % count
}

/// The angle nearest `from` that points where `angle` does, in degrees.
fn nearest(from: f32, angle: f32) -> f32 {
	let ahead = (angle - from).rem_euclid(360.);
	if ahead > 180. {
		from + ahead - 360.
	} else {
		from + ahead
	}
}
