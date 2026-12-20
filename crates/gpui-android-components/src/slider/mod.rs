// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Slider.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SliderTokens.kt`.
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

use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;
use std::{fmt, iter};

use gpui::android::{
	AccessibleElement, Bound, CubicBezier, Drag, DragEnded, DrawingStops, DrivenElement,
	DrivenValue, IntervalEnd, RangeAction, Role, StyledExt, Timing, driven_canvas,
};
use gpui::prelude::*;
use gpui::{
	App, Axis, BorderStyle, Bounds, Canvas, Context, Corners, Div, ElementId, Entity, Hsla,
	Interactivity, PaintQuad, Pixels, Point, ReadGlobal, Refineable, Rgba, SharedString, Size,
	Stateful, StyleRefinement, Subscription, Window, div, point, px, quad, relative, size,
	transparent_black,
};

use crate::interactive::{ChangeHandler, MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};
use crate::{ColorScheme, Theme};

mod range;

pub use range::RangeSlider;

const TRACK_HEIGHT: f32 = 16.;
const TRACK_CORNER: f32 = TRACK_HEIGHT / 2.;
const TRACK_INSIDE_CORNER: f32 = 2.;
const THUMB_WIDTH: f32 = 4.;
const PRESSED_THUMB_WIDTH: f32 = 2.;
const THUMB_HEIGHT: f32 = 44.;
const TRACK_GAP: f32 = THUMB_WIDTH / 2. + 6.;
const STOP_SIZE: f32 = 4.;
const DISABLED_ACTIVE_OPACITY: f32 = 0.38;
const DISABLED_INACTIVE_OPACITY: f32 = 0.12;
/// Accessibility increment/decrement step fraction for continuous sliders, matching Android's `SeekBar`.
const ACCESSIBILITY_PARTS: f32 = 20.;

/// [Material Design slider](https://m3.material.io/components/sliders).
///
/// Sliders allow users to make selections from a range of values.
///
/// A slider is as wide as its parent and 48 dp tall, unless the app's style sizes it, as [the
/// crate's docs](crate) say of a component's box. Its track, 16 dp tall, runs along its middle from
/// 2 dp in from each end: from the start to the thumb in the primary color, and from the thumb to
/// the end in the secondary container color, with a dot at the end. The thumb is a bar 4 dp wide and 44 dp tall, with 6 dp of the track left
/// out on either side of it, and it narrows to 2 dp while the slider is pressed. A slider with
/// [stops](Self::steps) has a dot on each, in the color of the other part of the track.
///
/// A finger that drags along a slider, or that taps it, moves its thumb to where the finger is, or
/// to the stop nearest to it, and the slider calls [`Slider::on_change`] with each value it
/// moves to. The thumb follows the finger while it drags, whatever value the app keeps, and goes
/// to the app's value when the finger lifts.
///
/// An accessibility service is told that a slider with [`Slider::on_change`] is a slider, and its
/// label, its range, its value, which it reads as the value to two decimals unless
/// [`Slider::value_label`] says otherwise, and whether it is disabled. The service can set the
/// value, or move it a stop, or a twentieth of the range where there are no stops.
#[derive(IntoElement)]
#[must_use]
pub struct Slider {
	id: ElementId,
	label: SharedString,
	value: f32,
	range: RangeInclusive<f32>,
	steps: u16,
	on_change: Option<ChangeHandler<f32>>,
	on_change_finished: Option<FinishedHandler>,
	value_label: Option<ValueLabel>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for Slider {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Slider")
			.field("id", &self.id)
			.field("label", &self.label)
			.field("value", &self.value)
			.field("range", &self.range)
			.field("steps", &self.steps)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl Slider {
	/// A slider at `value`, in the range from 0 to 1 unless [`Slider::range`] gives another, which
	/// accessibility services read as `label` once it is given [`Slider::on_change`]. It keeps
	/// where its thumb is, and whether it is pressed, with [`Window::use_keyed_state`] by its `id`.
	///
	/// The slider takes a value outside its range as the end it is past, and one between the stops
	/// of a slider with [stops](Self::steps) as the nearest stop, the lower of two as near.
	///
	/// # Panics
	///
	/// Panics if `value` is not a finite number.
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, value: f32) -> Self {
		assert!(
			value.is_finite(),
			"a slider's value is a finite number, not {value}"
		);
		Self {
			id: id.into(),
			label: label.into(),
			value,
			range: 0.0..=1.,
			steps: 0,
			on_change: None,
			on_change_finished: None,
			value_label: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The range of values that the slider takes: `range.start()` with the thumb at its left end,
	/// and `range.end()` at its right end.
	///
	/// # Panics
	///
	/// Panics if the range's start is not below its end, or the two are not finite numbers a
	/// finite distance apart.
	pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
		assert!(
			range.start() < range.end() && (range.end() - range.start()).is_finite(),
			"a slider's range goes up from a finite number to one a finite distance above it, not \
			 {range:?}"
		);
		self.range = range;
		self
	}

	/// If more than 0, the number of stops evenly spaced between the ends of the range, which are
	/// the only values the slider takes besides its ends. With 4, a slider from 0 to 10 takes 0,
	/// 2, 4, 6, 8 and 10. With 0, which is the default, it takes any value in the range.
	///
	/// # Panics
	///
	/// A slider with [`Slider::on_change`] that is not disabled panics when it renders if two of
	/// its stops are the same `f32`, in a range too narrow for them.
	pub fn steps(mut self, steps: u16) -> Self {
		self.steps = steps;
		self
	}

	/// Called with the value that the slider is to have, as a finger moves it or an accessibility
	/// service sets it. Without it, the slider is only drawn: it takes no touches and tells
	/// accessibility services nothing.
	pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}

	/// Called once the user has finished changing the slider's value, as Compose's
	/// `onValueChangeFinished` is: when a drag or a tap of a finger ends, and after an
	/// accessibility service sets the value. It is called after [`Slider::on_change`] has been
	/// called with the last value, and not for a value that the app gives the slider.
	pub fn on_change_finished(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
		self.on_change_finished = Some(Rc::new(handler));
		self
	}

	/// Has accessibility services read the slider's value as `label` gives it, such as "40%" or
	/// "3 stars", in place of the value to two decimals.
	pub fn value_label(mut self, label: impl Fn(f32) -> SharedString + 'static) -> Self {
		self.value_label = Some(Rc::new(label));
		self
	}

	/// Whether the slider is disabled: it takes no touches, looks so and is told so to
	/// accessibility services.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}
}

impl Styled for Slider {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for Slider {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for Slider {}

impl RenderOnce for Slider {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let track = Track {
			start: *self.range.start(),
			end: *self.range.end(),
			steps: self.steps,
			colors: colors(&scheme, self.disabled),
		};
		let value = track.snapped(self.value);
		let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
			Position::new(value, window, cx)
		});
		let listens = self.on_change.is_some();
		let on_change = self.on_change.filter(|_| !self.disabled);
		let enabled = on_change.is_some();
		let finished = self.on_change_finished.filter(|_| enabled);
		let moved = state.update(cx, |position, cx| {
			position.follow(value, on_change, finished, cx)
		});
		let description = state_description(value, self.value_label.as_ref());
		let mut style = StyleRefinement::default();
		style.size.width = Some(relative(1.).into());
		style.refine(&self.style);
		let slider = div().relative().w_full().h(px(MINIMUM_INTERACTIVE_SIZE));
		let slider = if enabled {
			let press = state.read(cx).press.clone();
			let drag = if track.steps == 0 {
				Drag::position(Axis::Horizontal, &moved)
			} else {
				Drag::steps(Axis::Horizontal, &moved, track.values())
			};
			let wide = div()
				.absolute()
				.size_full()
				.bind(&press, Bound::hidden_at(1.))
				.child(drawing(&moved, track, THUMB_WIDTH));
			let narrow = div()
				.absolute()
				.size_full()
				.bind(&press, Bound::hidden_at(0.))
				.child(drawing(&moved, track, PRESSED_THUMB_WIDTH));
			let touch = touch(
				self.id,
				self.label,
				value,
				description,
				track,
				self.disabled,
			)
			.presses(&press)
			.drag(drag.bounds(track.start..=track.end).presses(&press))
			.on_range_action(move |action, window, cx| {
				if let Some(asked) = track.asked(value, *action, track.start..=track.end) {
					state.update(cx, |position, cx| {
						position.set_by_service(asked, window, cx);
					});
				}
			})
			.merged(self.interactivity);
			slider
				.child(wide)
				.child(narrow)
				.children(dots(&moved, track))
				.child(touch)
		} else {
			let slider = slider
				.child(drawing(&moved, track, THUMB_WIDTH))
				.children(dots(&moved, track));
			if listens {
				slider.child(
					touch(
						self.id,
						self.label,
						value,
						description,
						track,
						self.disabled,
					)
					.merged(self.interactivity),
				)
			} else {
				slider.merged(self.interactivity)
			}
		};
		interactive_box(&style, THUMB_WIDTH, window).child(slider)
	}
}

/// The element that takes a slider's touches and tells accessibility services of it, over its
/// track from end to end.
fn touch(
	id: ElementId, label: SharedString, value: f32, description: SharedString, track: Track,
	disabled: bool,
) -> Stateful<Div> {
	div()
		.id(id)
		.absolute()
		.top_0()
		.bottom_0()
		.left(px(THUMB_WIDTH / 2.))
		.right(px(THUMB_WIDTH / 2.))
		.accessibility(|a| {
			a.role(Role::Slider)
				.label(label)
				.range(track.start..=track.end, value)
				.state_description(description)
				.disabled(disabled)
		})
}

/// What accessibility services read as a slider's value.
type ValueLabel = Rc<dyn Fn(f32) -> SharedString>;

/// What is called once the user has finished changing a slider's value.
type FinishedHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What accessibility services read as the state of a slider at `value`: what the app's `label`
/// gives, or else the value as Compose's `formatForSemantics` writes it: in hundredths, rounded
/// half up and with no negative zero as Kotlin's `roundToInt` gives them, as Kotlin writes a
/// `Float`, which always has a decimal point, as Rust's `Debug` does.
fn state_description(value: f32, label: Option<&ValueLabel>) -> SharedString {
	if let Some(label) = label {
		return label(value);
	}
	let hundredths = value * 100.;
	let floor = hundredths.floor();
	let rounded = if hundredths - floor < 0.5 {
		floor
	} else {
		floor + 1.
	};
	// Adding 0 turns a negative zero into 0.
	format!("{:?}", (rounded + 0.) / 100.).into()
}

/// The fractions of a slider's range at its start, at its `steps` stops and at its end.
fn fractions(steps: u16) -> impl DoubleEndedIterator<Item = f32> {
	let parts = f32::from(steps) + 1.;
	(0..=steps)
		.map(move |step| f32::from(step) / parts)
		.chain(iter::once(1.))
}

/// Where a slider's thumb is, on a value that a finger moves on the host, whether the slider is
/// pressed, and the app's listeners of its changes.
///
/// The thumb is at the app's value, but from when a finger touches the slider until it lifts and
/// a drag it made ends, when it follows the finger. The host has the app's command of the value
/// take it over from a finger's drag, so a command waits for the finger.
struct Position {
	value: Entity<DrivenValue>,
	press: Entity<DrivenValue>,
	/// The number that the app was last told of, or that the thumb was last put at.
	told: f32,
	/// Whether a finger has moved the thumb in a drag that has not ended.
	dragging: bool,
	/// Whether a finger is on the slider, as the host last told.
	pressed: bool,
	on_change: Option<ChangeHandler<f32>>,
	on_change_finished: Option<FinishedHandler>,
	_moves: Subscription,
	_ends: Subscription,
	_presses: Subscription,
}

impl Position {
	fn new(value: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
		let driven = cx.new(|cx| DrivenValue::free(value, cx));
		let moves = cx.observe_in(&driven, window, |position, driven, window, cx| {
			let number = driven.read(cx).number();
			if !position.is_told(number) {
				position.told = number;
				position.dragging = true;
				position.tell(number, window, cx);
			}
		});
		let ends = cx.subscribe_in(&driven, window, |position, _, _: &DragEnded, window, cx| {
			position.dragging = false;
			position.finish(window, cx);
			cx.notify();
		});
		// Narrowed at once, as upstream's thumb takes its pressed width.
		let at_once = Timing::tween(Duration::ZERO, CubicBezier::LINEAR);
		let press = cx.new(|cx| DrivenValue::pressed(at_once, at_once, cx));
		let presses = cx.observe_in(&press, window, |position, press, _, cx| {
			position.pressed = press.read(cx).number() > 0.;
			cx.notify();
		});
		Self {
			value: driven,
			press,
			told: value,
			dragging: false,
			pressed: false,
			on_change: None,
			on_change_finished: None,
			_moves: moves,
			_ends: ends,
			_presses: presses,
		}
	}

	/// Takes the app's `value` and listeners, and returns the value that the thumb follows, which
	/// is put at the app's value unless a finger is moving it.
	fn follow(
		&mut self, value: f32, on_change: Option<ChangeHandler<f32>>,
		on_change_finished: Option<FinishedHandler>, cx: &mut Context<Self>,
	) -> Entity<DrivenValue> {
		self.on_change = on_change;
		self.on_change_finished = on_change_finished;
		if !self.dragging && !self.pressed && !self.is_told(value) {
			self.told = value;
			self.value.update(cx, |moved, cx| moved.set(value, cx));
		}
		self.value.clone()
	}

	fn tell(&self, value: f32, window: &mut Window, cx: &mut App) {
		if let Some(on_change) = &self.on_change {
			on_change(&value, window, cx);
		}
	}

	fn finish(&self, window: &mut Window, cx: &mut App) {
		if let Some(on_change_finished) = &self.on_change_finished {
			on_change_finished(window, cx);
		}
	}

	/// Tells the app of `value` that an accessibility service set, which finishes the change.
	fn set_by_service(&self, value: f32, window: &mut Window, cx: &mut App) {
		self.tell(value, window, cx);
		self.finish(window, cx);
	}

	#[expect(
		clippy::float_cmp,
		reason = "the number is one that the app gave or the host told, which is another only once it moves"
	)]
	fn is_told(&self, number: f32) -> bool {
		number == self.told
	}
}

fn colors(scheme: &ColorScheme, disabled: bool) -> Colors {
	if disabled {
		let on_surface = |opacity: f32| Rgba {
			a: opacity,
			..scheme.on_surface
		};
		Colors {
			thumb: scheme
				.surface
				.blend(on_surface(DISABLED_ACTIVE_OPACITY))
				.into(),
			active: on_surface(DISABLED_ACTIVE_OPACITY).into(),
			inactive: on_surface(DISABLED_INACTIVE_OPACITY).into(),
			active_stop: on_surface(DISABLED_INACTIVE_OPACITY).into(),
			inactive_stop: on_surface(DISABLED_ACTIVE_OPACITY).into(),
		}
	} else {
		Colors {
			thumb: scheme.primary.into(),
			active: scheme.primary.into(),
			inactive: scheme.secondary_container.into(),
			active_stop: scheme.secondary_container.into(),
			inactive_stop: scheme.primary.into(),
		}
	}
}

#[derive(Clone, Copy)]
struct Colors {
	thumb: Hsla,
	active: Hsla,
	inactive: Hsla,
	active_stop: Hsla,
	inactive_stop: Hsla,
}

#[derive(Clone, Copy)]
struct Track {
	start: f32,
	end: f32,
	steps: u16,
	colors: Colors,
}

/// A stop of a slider's drawing: a fraction of its range, and how far the middle of the thumb is
/// from the track's start there, in px.
#[derive(Clone, Copy)]
struct Place {
	fraction: f32,
	thumb: f32,
}

fn nearest(values: impl Iterator<Item = f32>, value: f32) -> f32 {
	values
		.min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
		.expect("a slider has values at the ends of its range")
}

/// A canvas of a slider's track and thumb that follows `value`, with a thumb `thumb_width` dp
/// wide.
fn drawing(value: &Entity<DrivenValue>, track: Track, thumb_width: f32) -> impl IntoElement {
	over_track(driven_canvas(
		value,
		move |canvas: Size<Pixels>| track.stops(Layout::new(canvas.width, track.steps)),
		|_, end: IntervalEnd<'_, Place>, _, _| {
			(
				*end.stop,
				f32::midpoint(end.stop.fraction, end.neighbor.fraction),
			)
		},
		move |bounds, (place, middle), window, _| {
			track.paint(bounds, place, middle, thumb_width, window);
		},
	))
}

/// A canvas for the dot of each of a slider's stops that follows `value`, each with stops of its
/// own where the thumb comes within 8 dp of its dot and leaves it, so that the work of drawing
/// them grows with the number of stops, where one drawing of them all would have a stop for each
/// dot and draw every dot at each.
fn dots(value: &Entity<DrivenValue>, track: Track) -> impl Iterator<Item = impl IntoElement> {
	track.dots().map(move |fraction| {
		over_track(driven_canvas(
			value,
			move |canvas: Size<Pixels>| {
				let layout = Layout::new(canvas.width, track.steps);
				let tick = layout.tick(fraction);
				let breaks = [tick - TRACK_GAP, tick + TRACK_GAP]
					.into_iter()
					.filter_map(|thumb| layout.fraction(thumb));
				let ends = [(track.start, 0.), (track.end, 1.)];
				let breaks = breaks.map(|at| (track.value(at), at));
				drawing_stops(ends.into_iter().chain(breaks))
			},
			|_, end: IntervalEnd<'_, f32>, _, _| f32::midpoint(*end.stop, *end.neighbor),
			move |bounds, middle, window, _| track.paint_dot(bounds, fraction, middle, window),
		))
	})
}

/// `canvas` over a slider's track, as tall as the thumb and as wide as the slider, which runs the way
/// the window is laid out.
fn over_track<T: 'static>(canvas: Canvas<T>) -> Canvas<T> {
	canvas
		.absolute()
		.left_0()
		.top(px((MINIMUM_INTERACTIVE_SIZE - THUMB_HEIGHT) / 2.))
		.w_full()
		.h(px(THUMB_HEIGHT))
		.auto_mirrored()
}

/// Drawing stops at `stops`, numbers of a slider's value each with what is drawn there, in order
/// and with each number once, and with the drawing moved straight between them.
fn drawing_stops<S>(stops: impl Iterator<Item = (f32, S)>) -> DrawingStops<S> {
	let mut stops: Vec<(f32, S)> = stops.collect();
	stops.sort_by(|(a, _), (b, _)| a.total_cmp(b));
	stops.dedup_by(|(later, _), (earlier, _)| later <= earlier);
	let mut stops = stops.into_iter();
	let mut next = || {
		stops
			.next()
			.expect("a slider's drawing has a stop at each end of its range")
	};
	let first = DrawingStops::new(next(), next(), CubicBezier::LINEAR);
	stops.fold(first, |drawing, stop| {
		drawing.then(stop, CubicBezier::LINEAR)
	})
}

impl Track {
	fn values(self) -> impl DoubleEndedIterator<Item = f32> {
		let parts = f32::from(self.steps) + 1.;
		(0..=self.steps)
			.map(move |step| self.start + (self.end - self.start) * f32::from(step) / parts)
			.chain(iter::once(self.end))
	}

	/// The fractions of the range at which there are dots: at its start and at each stop between
	/// its ends. Compose leaves out the one at the end, where the track's own dot is.
	fn dots(self) -> impl Iterator<Item = f32> {
		let dots = if self.steps == 0 {
			0
		} else {
			usize::from(self.steps) + 1
		};
		fractions(self.steps).take(dots)
	}

	fn value(self, fraction: f32) -> f32 {
		self.start + (self.end - self.start) * fraction
	}

	/// The value that the slider takes for the app's `value`, as Compose's `SliderState` takes
	/// it: in the range, and on the nearest stop, the lower of two as near.
	fn snapped(self, value: f32) -> f32 {
		let value = value.clamp(self.start, self.end);
		if self.steps == 0 {
			value
		} else {
			nearest(self.values(), value)
		}
	}

	/// The value that an accessibility service asks for with `action` of a thumb at `value` that
	/// moves within `bounds`, on the stop nearest to it, or `None` if the thumb is there already.
	/// A thumb without stops moves a twentieth of its bounds.
	fn asked(self, value: f32, action: RangeAction, bounds: RangeInclusive<f32>) -> Option<f32> {
		let (least, most) = bounds.into_inner();
		let part = if self.steps == 0 {
			(most - least) / ACCESSIBILITY_PARTS
		} else {
			(self.end - self.start) / (f32::from(self.steps) + 1.)
		};
		let asked = match action {
			RangeAction::Set(asked) => asked,
			RangeAction::Increment => value + part,
			RangeAction::Decrement => value - part,
			_ => return None,
		};
		let asked = asked.clamp(least, most);
		// Compose's `setProgress` takes the higher of two stops as near as each other.
		let asked = if self.steps == 0 {
			asked
		} else {
			let within = self
				.values()
				.rev()
				.filter(|stop| (least..=most).contains(stop));
			nearest(within, asked)
		};
		#[expect(
			clippy::float_cmp,
			reason = "Compose sets a value that is not bit for bit the one the slider has"
		)]
		let moved = asked != value;
		moved.then_some(asked)
	}

	/// The stops of the drawing of the track and thumb in `layout`: at the ends of the range and
	/// at its stops, and wherever a part of the track comes or goes, so that what is drawn at the
	/// two ends of each interval is the same shapes, which the host moves between them.
	fn stops(self, layout: Layout) -> DrawingStops<Place> {
		let breaks = layout
			.breaks()
			.into_iter()
			.filter_map(|thumb| layout.fraction(thumb));
		let stops = iter::zip(self.values(), fractions(self.steps))
			.chain(breaks.map(|fraction| (self.value(fraction), fraction)))
			.map(|(value, fraction)| {
				let thumb = layout.thumb(fraction);
				(value, Place { fraction, thumb })
			});
		drawing_stops(stops)
	}

	/// Paints the slider's track in `bounds`, with a thumb `thumb_width` dp wide where `place` has
	/// it, and the parts of the track that Compose draws with the thumb at `middle`, the fraction
	/// of the range in the middle of the interval that `place` ends.
	fn paint(
		self, bounds: Bounds<Pixels>, place: Place, middle: f32, thumb_width: f32,
		window: &mut Window,
	) {
		let layout = Layout::new(bounds.size.width, self.steps);
		let colors = self.colors;
		let shown = layout.thumb(middle);
		let thumb_at = place.thumb;
		let end = layout.length;
		if end - (shown + TRACK_GAP) > TRACK_CORNER {
			let inactive = bar(
				bounds,
				thumb_at + TRACK_GAP,
				end,
				[TRACK_INSIDE_CORNER, TRACK_CORNER],
				colors.inactive,
			);
			window.paint_quad(inactive);
			window.paint_quad(dot(bounds, end - TRACK_CORNER, colors.active));
		}
		if shown - TRACK_GAP > TRACK_CORNER {
			let active = bar(
				bounds,
				0.,
				thumb_at - TRACK_GAP,
				[TRACK_CORNER, TRACK_INSIDE_CORNER],
				colors.active,
			);
			window.paint_quad(active);
		}
		window.paint_quad(thumb(bounds, thumb_at, thumb_width, colors.thumb));
	}

	/// Paints in `bounds` the dot at `fraction` of the range as Compose draws it with the thumb at
	/// `middle`, the fraction of the range in the middle of the interval being drawn: in the
	/// color of the other part of the track, or not at all within 8 dp of the thumb.
	fn paint_dot(self, bounds: Bounds<Pixels>, fraction: f32, middle: f32, window: &mut Window) {
		let layout = Layout::new(bounds.size.width, self.steps);
		let tick = layout.tick(fraction);
		let shown = layout.thumb(middle);
		if (tick - shown).abs() > TRACK_GAP {
			let color = if tick <= shown - TRACK_GAP {
				self.colors.active_stop
			} else {
				self.colors.inactive_stop
			};
			window.paint_quad(dot(bounds, tick, color));
		}
	}
}

/// The point in `bounds` `x` px along a slider's track from its start and `y` px down from the top
/// of its thumb.
fn at(bounds: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
	bounds.origin + point(px(THUMB_WIDTH / 2. + x), px(y))
}

fn fill(bounds: Bounds<Pixels>, corners: Corners<Pixels>, color: Hsla) -> PaintQuad {
	quad(
		bounds,
		corners,
		color,
		px(0.),
		transparent_black(),
		BorderStyle::default(),
	)
}

/// A part of a slider's track in `bounds` from `from` to `to` px along it, with the corners at its
/// start and at its end `corners` dp round.
fn bar(bounds: Bounds<Pixels>, from: f32, to: f32, corners: [f32; 2], color: Hsla) -> PaintQuad {
	let [start, end] = corners.map(px);
	let corners = Corners {
		top_left: start,
		top_right: end,
		bottom_right: end,
		bottom_left: start,
	};
	let top = (THUMB_HEIGHT - TRACK_HEIGHT) / 2.;
	let width = (to - from).max(0.);
	fill(
		Bounds::new(at(bounds, from, top), size(px(width), px(TRACK_HEIGHT))),
		corners,
		color,
	)
}

fn thumb(bounds: Bounds<Pixels>, x: f32, width: f32, color: Hsla) -> PaintQuad {
	let bounds = Bounds::new(
		at(bounds, x - width / 2., 0.),
		size(px(width), px(THUMB_HEIGHT)),
	);
	fill(bounds, Corners::all(px(width / 2.)), color)
}

fn dot(bounds: Bounds<Pixels>, x: f32, color: Hsla) -> PaintQuad {
	let origin = at(bounds, x - STOP_SIZE / 2., (THUMB_HEIGHT - STOP_SIZE) / 2.);
	let bounds = Bounds::new(origin, size(px(STOP_SIZE), px(STOP_SIZE)));
	fill(bounds, Corners::all(px(STOP_SIZE / 2.)), color)
}

/// Where the parts of a slider are along its track, in px from the track's start, which is half
/// the thumb's width in from the slider's left.
#[derive(Clone, Copy)]
struct Layout {
	/// The length of the track: the slider's width but for half the thumb's width at each end.
	length: f32,
	steps: u16,
}

impl Layout {
	fn new(width: Pixels, steps: u16) -> Self {
		Self {
			length: (f32::from(width) - THUMB_WIDTH).max(0.),
			steps,
		}
	}

	/// Where the middle of the thumb is at `fraction` of the range. Compose has the thumb of a
	/// slider with stops, but at the ends, as far in from the ends as the stops' dots are.
	fn thumb(self, fraction: f32) -> f32 {
		if self.steps == 0 || fraction <= 0. || fraction >= 1. {
			fraction * self.length
		} else {
			TRACK_CORNER + (self.length - 2. * TRACK_CORNER) * fraction
		}
	}

	/// The fraction of the range at which [`thumb`](Self::thumb) has the middle of the thumb at
	/// `thumb`, if it is between the ends.
	fn fraction(self, thumb: f32) -> Option<f32> {
		let fraction = if self.steps == 0 {
			thumb / self.length
		} else {
			(thumb - TRACK_CORNER) / (self.length - 2. * TRACK_CORNER)
		};
		(fraction > 0. && fraction < 1.).then_some(fraction)
	}

	/// Where the dot at `fraction` of the range is, one of [`Track::dots`].
	fn tick(self, fraction: f32) -> f32 {
		TRACK_CORNER + (self.length - 2. * TRACK_CORNER) * fraction
	}

	/// Where the middle of the thumb is when a part of the track comes or goes.
	fn breaks(self) -> [f32; 2] {
		[
			TRACK_GAP + TRACK_CORNER,
			self.length - TRACK_GAP - TRACK_CORNER,
		]
	}
}
