// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Slider.kt`.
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

//! Material's range slider, which selects a range of values with a thumb at each of its ends.

use std::ops::RangeInclusive;
use std::rc::Rc;
use std::{fmt, iter};

use gpui::android::{
	AccessibleElement, Bound, Drag, DrawingStops, DrivenElement, DrivenValue, IntervalEnd, Role,
	WindowExt, driven_canvas, driven_canvas2,
};
use gpui::prelude::*;
use gpui::{
	App, Axis, Div, ElementId, Entity, Interactivity, ReadGlobal, Refineable, SharedString,
	StyleRefinement, Window, div, px, relative,
};

use super::{
	FinishedHandler, Layout, Place, Position, THUMB_WIDTH, TRACK_CORNER, TRACK_GAP,
	TRACK_INSIDE_CORNER, Track, ValueLabel, bar, colors, dot, drawing_stops, fractions, over_track,
	state_description, thumb,
};
use crate::Theme;
use crate::interactive::{ChangeHandler, MINIMUM_INTERACTIVE_SIZE, MergedElement, interactive_box};

/// How far from an end's value the drawings of a range slider have stops besides the one at it, as
/// a part of its range: near enough that the drawing between them is the drawing at the value.
const NEAR: f32 = 1e-4;

/// [Material Design range slider](https://m3.material.io/components/sliders/overview).
///
/// Range Sliders expand upon [`Slider`](super::Slider) using the same concepts but allow the user
/// to select 2 values.
///
/// A range slider is as wide as its parent and 48 dp tall, unless the app's style sizes it, as [the
/// crate's docs](crate) say of a component's box, and it is drawn as a [`Slider`](super::Slider)
/// is, but with a thumb at each end of its value. Its track runs in the primary color between the
/// thumbs, and in the secondary container color from the start of the range to the first thumb
/// and from the second to the end, with a dot at each end of the track. The track is left out
/// for 6 dp on either side of each thumb, and the part between the thumbs is left out once it is
/// 2 dp long or less. A range slider with [stops](Self::steps) has a dot on each, in the color of
/// the other part of the track.
///
/// A finger that drags along a range slider, or that taps it, moves the thumb nearer to where it
/// came down, or the one on that side of two thumbs together, to where the finger is, or to the
/// stop nearest to it, as far as the other thumb, and the slider calls [`RangeSlider::on_change`]
/// with each range it moves to. A thumb follows the finger while it drags, whatever value the app
/// keeps, and goes to the app's value when the finger lifts.
///
/// Accessibility services are told that each thumb of a range slider with
/// [`RangeSlider::on_change`] is a slider, labelled "Range start" and "Range end" in the user's
/// language unless [`RangeSlider::labels`] says otherwise, whose range is from the end of the
/// slider's range to the other thumb, with its value, which they read as the value to two decimals
/// unless [`RangeSlider::value_label`] says otherwise, and whether it is disabled. A service can
/// set a thumb's value, or move it a stop, or a twentieth of its range where there are no stops.
#[derive(IntoElement)]
#[must_use]
pub struct RangeSlider {
	id: ElementId,
	value: RangeInclusive<f32>,
	range: RangeInclusive<f32>,
	steps: u16,
	on_change: Option<ChangeHandler<RangeInclusive<f32>>>,
	on_change_finished: Option<FinishedHandler>,
	labels: Option<[SharedString; 2]>,
	value_label: Option<ValueLabel>,
	disabled: bool,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for RangeSlider {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("RangeSlider")
			.field("id", &self.id)
			.field("value", &self.value)
			.field("range", &self.range)
			.field("steps", &self.steps)
			.field("disabled", &self.disabled)
			.finish_non_exhaustive()
	}
}

impl RangeSlider {
	/// A range slider with its thumbs at the start and the end of `value`, in the range from 0 to 1
	/// unless [`RangeSlider::range`] gives another. It keeps where its thumbs are, and whether
	/// each is pressed, with [`Window::use_keyed_state`] by its `id`.
	///
	/// The slider takes a value outside its range as the end it is past, one between the stops of
	/// a slider with [stops](Self::steps) as the nearest stop, the lower of two as near, and a
	/// start above the end as the end.
	///
	/// # Panics
	///
	/// Panics if the start or the end of `value` is not a finite number.
	pub fn new(id: impl Into<ElementId>, value: RangeInclusive<f32>) -> Self {
		assert!(
			value.start().is_finite() && value.end().is_finite(),
			"a range slider's value runs between finite numbers, not {value:?}"
		);
		Self {
			id: id.into(),
			value,
			range: 0.0..=1.,
			steps: 0,
			on_change: None,
			on_change_finished: None,
			labels: None,
			value_label: None,
			disabled: false,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// The range of values that the slider takes: `range.start()` at its left end, and
	/// `range.end()` at its right end.
	///
	/// # Panics
	///
	/// Panics if the range's start is not below its end, or the two are not finite numbers a
	/// finite distance apart.
	pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
		assert!(
			range.start() < range.end() && (range.end() - range.start()).is_finite(),
			"a range slider's range goes up from a finite number to one a finite distance above \
			 it, not {range:?}"
		);
		self.range = range;
		self
	}

	/// If more than 0, the number of stops evenly spaced between the ends of the range, which are
	/// the only values the thumbs take besides its ends, as [`Slider::steps`](super::Slider::steps)
	/// has them.
	///
	/// # Panics
	///
	/// A range slider with [`RangeSlider::on_change`] that is not disabled panics when it renders
	/// if two of its stops are the same `f32`, in a range too narrow for them.
	pub fn steps(mut self, steps: u16) -> Self {
		self.steps = steps;
		self
	}

	/// Called with the range that the slider is to have, as a finger moves a thumb or an
	/// accessibility service sets one. Without it, the slider is only drawn: it takes no touches
	/// and tells accessibility services nothing.
	pub fn on_change(
		mut self, handler: impl Fn(&RangeInclusive<f32>, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_change = Some(Box::new(handler));
		self
	}

	/// Called once the user has finished changing the slider's range, as
	/// [`Slider::on_change_finished`](super::Slider::on_change_finished) is called for a slider.
	pub fn on_change_finished(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
		self.on_change_finished = Some(Rc::new(handler));
		self
	}

	/// What accessibility services read the start thumb and the end thumb as, in place of "Range
	/// start" and "Range end" in the user's language, such as "Lowest price" and "Highest price".
	pub fn labels(mut self, start: impl Into<SharedString>, end: impl Into<SharedString>) -> Self {
		self.labels = Some([start.into(), end.into()]);
		self
	}

	/// Has accessibility services read each thumb's value as `label` gives it, as
	/// [`Slider::value_label`](super::Slider::value_label) has them read a slider's.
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

impl Styled for RangeSlider {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for RangeSlider {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for RangeSlider {}

#[derive(Clone, Copy)]
enum Thumb {
	Start,
	End,
}

impl Thumb {
	/// The number of this thumb's driven value with the thumb at `value` of `track`, and the
	/// thumb's value at the number `value`: the value itself for the start thumb, and how far the
	/// value is below the range's end for the end thumb, whose drag runs from the track's end so
	/// that the start thumb can bound it. The end of the range is 0 for the end thumb exactly,
	/// which a value mirrored about the middle of the range is not in `f32`.
	fn number(self, track: Track, value: f32) -> f32 {
		match self {
			Self::Start => value,
			Self::End => track.end - value,
		}
	}
}

/// Where a range slider's thumbs are, each as a slider's thumb is, on a number that
/// [`Thumb::number`] gives.
struct Thumbs {
	start: Entity<Position>,
	end: Entity<Position>,
}

impl RenderOnce for RangeSlider {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let track = Track {
			start: *self.range.start(),
			end: *self.range.end(),
			steps: self.steps,
			colors: colors(&scheme, self.disabled),
		};
		let end = track.snapped(*self.value.end());
		let start = track.snapped(*self.value.start()).min(end);
		let thumbs = window.use_keyed_state(self.id.clone(), cx, |window, cx| Thumbs {
			start: cx.new(|cx| Position::new(start, window, cx)),
			end: cx.new(|cx| Position::new(Thumb::End.number(track, end), window, cx)),
		});
		let (start_thumb, end_thumb) = {
			let thumbs = thumbs.read(cx);
			(thumbs.start.clone(), thumbs.end.clone())
		};
		let listens = self.on_change.is_some();
		// Each thumb tells the app of the range with the other thumb where the app has it.
		let on_change = self.on_change.filter(|_| !self.disabled).map(Rc::new);
		let enabled = on_change.is_some();
		let finished = self.on_change_finished.filter(|_| enabled);
		let start_change = on_change.as_ref().map(|on_change| {
			let on_change = Rc::clone(on_change);
			Box::new(move |moved: &f32, window: &mut Window, cx: &mut App| {
				on_change(&(*moved..=end), window, cx);
			}) as ChangeHandler<f32>
		});
		let end_change = on_change.map(|on_change| {
			Box::new(move |moved: &f32, window: &mut Window, cx: &mut App| {
				let moved = track.snapped(Thumb::End.number(track, *moved));
				on_change(&(start..=moved), window, cx);
			}) as ChangeHandler<f32>
		});
		let start_finished = finished.clone();
		let start_value = start_thumb.update(cx, |position, cx| {
			position.follow(start, start_change, start_finished, cx)
		});
		let end_value = end_thumb.update(cx, |position, cx| {
			position.follow(Thumb::End.number(track, end), end_change, finished, cx)
		});
		let mut style = StyleRefinement::default();
		style.size.width = Some(relative(1.).into());
		style.refine(&self.style);
		let services = listens.then(|| {
			let thumbs = enabled.then(|| [start_thumb.clone(), end_thumb.clone()]);
			let labels = self.labels.unwrap_or_else(|| {
				let strings = window.host_strings();
				[strings.range_start.clone(), strings.range_end.clone()]
			});
			let told = Told {
				labels,
				value_label: self.value_label,
				disabled: self.disabled,
			};
			services(track, start..=end, told, thumbs)
		});
		let slider = div()
			.relative()
			.w_full()
			.h(px(MINIMUM_INTERACTIVE_SIZE))
			.child(track_drawing(&start_value, &end_value, track, start..=end))
			.children(dots(&start_value, &end_value, track));
		let slider = if enabled {
			let start_press = start_thumb.read(cx).press.clone();
			let end_press = end_thumb.read(cx).press.clone();
			slider
				.children(thumb_drawings(
					&start_value,
					&start_press,
					track,
					Thumb::Start,
				))
				.children(thumb_drawings(&end_value, &end_press, track, Thumb::End))
				.children(services)
				.child(touches(track, start..=end, [&start_value, &end_value], [
					&start_press,
					&end_press,
				]))
		} else {
			slider
				.child(thumb_drawing(
					&start_value,
					track,
					Thumb::Start,
					THUMB_WIDTH,
				))
				.child(thumb_drawing(&end_value, track, Thumb::End, THUMB_WIDTH))
				.children(services)
		};
		interactive_box(&style, THUMB_WIDTH, window)
			.id(self.id)
			.merged(self.interactivity)
			.child(slider)
	}
}

/// What accessibility services are told of a range slider's thumbs besides their values.
struct Told {
	labels: [SharedString; 2],
	value_label: Option<ValueLabel>,
	disabled: bool,
}

/// The elements that tell accessibility services of a range slider's thumbs, at the ends of `at`,
/// each centered on its thumb, and that move `thumbs` as the services ask, if it is given.
fn services(
	track: Track, at: RangeInclusive<f32>, told: Told, thumbs: Option<[Entity<Position>; 2]>,
) -> Div {
	let (start, end) = at.into_inner();
	let Told {
		labels: [start_label, end_label],
		value_label,
		disabled,
	} = told;
	let service =
		|id: &'static str, label: SharedString, value: f32, range: RangeInclusive<f32>| {
			let description = state_description(value, value_label.as_ref());
			div()
				.id(id)
				.absolute()
				.top_0()
				.bottom_0()
				.left(relative((value - track.start) / (track.end - track.start)))
				.w(px(MINIMUM_INTERACTIVE_SIZE))
				.ml(px(-MINIMUM_INTERACTIVE_SIZE / 2.))
				.accessibility(move |a| {
					a.role(Role::Slider)
						.label(label)
						.range(range, value)
						.state_description(description)
						.disabled(disabled)
				})
		};
	let start_service = service("range-start", start_label, start, track.start..=end);
	let end_service = service("range-end", end_label, end, start..=track.end);
	let (start_service, end_service) = if let Some([start_thumb, end_thumb]) = thumbs {
		(
			start_service.on_range_action(move |action, window, cx| {
				if let Some(asked) = track.asked(start, *action, track.start..=end) {
					start_thumb.update(cx, |position, cx| {
						position.set_by_service(asked, window, cx);
					});
				}
			}),
			end_service.on_range_action(move |action, window, cx| {
				if let Some(asked) = track.asked(end, *action, start..=track.end) {
					let number = Thumb::End.number(track, asked);
					end_thumb.update(cx, |position, cx| {
						position.set_by_service(number, window, cx);
					});
				}
			}),
		)
	} else {
		(start_service, end_service)
	};
	over_whole_track().child(start_service).child(end_service)
}

/// The elements that take the touches of a range slider's thumbs, at the ends of `at`, and move
/// their `values`, pressing their `presses`: the start thumb's from the start of the track to the
/// middle between the thumbs, and the end thumb's from there to the end.
///
/// A position drag puts its value at the start of its bounds at its element's start, so the end
/// thumb's runs on its number from the track's end, bounded by the start thumb, and each drag's
/// travel is the length of the track that its bounds take up.
fn touches(
	track: Track, at: RangeInclusive<f32>, values: [&Entity<DrivenValue>; 2],
	presses: [&Entity<DrivenValue>; 2],
) -> Div {
	let (start, end) = at.into_inner();
	let fraction = |value: f32| (value - track.start) / (track.end - track.start);
	let (from, to) = (fraction(start), fraction(end));
	let middle = f32::midpoint(from, to);
	let [start_value, end_value] = values;
	let [start_press, end_press] = presses;
	let start_touch = div()
		.id("range-start-touch")
		.absolute()
		.top_0()
		.bottom_0()
		.left_0()
		.w(relative(middle))
		.presses(start_press)
		.when(middle > 0., |touch| {
			let steps = track.values().filter(|value| *value <= end);
			let drag = thumb_drag(start_value, track, steps)
				.bounds(track.start..=end)
				.travel(relative(to / middle))
				.presses(start_press);
			touch.drag(drag)
		});
	let end_touch = div()
		.id("range-end-touch")
		.absolute()
		.top_0()
		.bottom_0()
		.right_0()
		.w(relative(1. - middle))
		.presses(end_press)
		.when(middle < 1., |touch| {
			let farthest = Thumb::End.number(track, start);
			let steps = track
				.values()
				.rev()
				.map(|value| Thumb::End.number(track, value))
				.filter(|number| *number <= farthest);
			let drag = thumb_drag(end_value, track, steps)
				.bounds(0.0..=farthest)
				.travel(relative(-(1. - from) / (1. - middle)))
				.presses(end_press);
			touch.drag(drag)
		});
	over_whole_track().child(start_touch).child(end_touch)
}

fn over_whole_track() -> Div {
	div()
		.absolute()
		.top_0()
		.bottom_0()
		.left(px(THUMB_WIDTH / 2.))
		.right(px(THUMB_WIDTH / 2.))
}

/// The drag that puts `value` where a finger is, or on the nearest of `steps` of a slider with
/// stops.
fn thumb_drag(
	value: &Entity<DrivenValue>, track: Track, steps: impl IntoIterator<Item = f32>,
) -> Drag {
	if track.steps == 0 {
		Drag::position(Axis::Horizontal, value)
	} else {
		Drag::steps(Axis::Horizontal, value, steps)
	}
}

/// The stops of the drawings that follow `thumb`: at the ends of the range and the stops next to
/// them, between which the thumb moves straight, and at `values`.
fn thumb_stops(
	track: Track, layout: Layout, thumb: Thumb, values: impl Iterator<Item = f32>,
) -> DrawingStops<Place> {
	let next_to_ends = (track.steps > 0)
		.then(|| [track.values().nth(1), track.values().rev().nth(1)])
		.into_iter()
		.flatten()
		.flatten();
	let span = track.end - track.start;
	let stops = [track.start, track.end]
		.into_iter()
		.chain(next_to_ends)
		.chain(values.filter(|value| (track.start..=track.end).contains(value)))
		.map(|value| {
			let fraction = (value - track.start) / span;
			let place = Place {
				fraction,
				thumb: layout.thumb(fraction),
			};
			(thumb.number(track, value), place)
		});
	drawing_stops(stops)
}

fn near(track: Track, value: f32) -> [f32; 3] {
	let near = (track.end - track.start) * NEAR;
	[value - near, value, value + near]
}

/// A canvas of a range slider's track that follows the values of its thumbs, `start` and `end`,
/// which the app has at the ends of `at`.
///
/// Where the track's parts are is drawn at each corner of the grid of the two values' stops, and
/// which parts there are is decided in the middle of each cell, so that the four corners of a
/// cell draw the same shapes, which the host moves between. A finger moves one thumb with the
/// other at the app's value, so the stops near each app value keep the cells either side of it
/// thin, and the stops where a part comes or goes against the other thumb's app value keep it
/// right along that line.
fn track_drawing(
	start: &Entity<DrivenValue>, end: &Entity<DrivenValue>, track: Track, at: RangeInclusive<f32>,
) -> impl IntoElement {
	let (at_start, at_end) = at.into_inner();
	over_track(driven_canvas2(
		start,
		end,
		move |canvas| {
			let layout = Layout::new(canvas.width, track.steps);
			let span = track.end - track.start;
			let thumb_at = |value: f32| layout.thumb((value - track.start) / span);
			let [first_break, last_break] = layout.breaks();
			let apart = 2. * TRACK_GAP + TRACK_INSIDE_CORNER;
			let value_at =
				|thumb: f32| layout.fraction(thumb).map(|fraction| track.value(fraction));
			let start_breaks = [first_break, thumb_at(at_end) - apart].map(value_at);
			let end_breaks = [last_break, thumb_at(at_start) + apart].map(value_at);
			(
				thumb_stops(
					track,
					layout,
					Thumb::Start,
					start_breaks
						.into_iter()
						.flatten()
						.chain(near(track, at_start)),
				),
				thumb_stops(
					track,
					layout,
					Thumb::End,
					end_breaks.into_iter().flatten().chain(near(track, at_end)),
				),
			)
		},
		|_, start: IntervalEnd<'_, Place>, end: IntervalEnd<'_, Place>, _, _| {
			let middle = |end: IntervalEnd<'_, Place>| {
				f32::midpoint(end.stop.fraction, end.neighbor.fraction)
			};
			([*start.stop, *end.stop], [middle(start), middle(end)])
		},
		move |bounds, ([start, end], [start_middle, end_middle]), window, _| {
			let layout = Layout::new(bounds.size.width, track.steps);
			let colors = track.colors;
			let (start_shown, end_shown) = (layout.thumb(start_middle), layout.thumb(end_middle));
			let length = layout.length;
			if start_shown - TRACK_GAP > TRACK_CORNER {
				let inactive = bar(
					bounds,
					0.,
					start.thumb - TRACK_GAP,
					[TRACK_CORNER, TRACK_INSIDE_CORNER],
					colors.inactive,
				);
				window.paint_quad(inactive);
				window.paint_quad(dot(bounds, TRACK_CORNER, colors.active));
			}
			if (end_shown - TRACK_GAP) - (start_shown + TRACK_GAP) > TRACK_INSIDE_CORNER {
				let active = bar(
					bounds,
					start.thumb + TRACK_GAP,
					end.thumb - TRACK_GAP,
					[TRACK_INSIDE_CORNER, TRACK_INSIDE_CORNER],
					colors.active,
				);
				window.paint_quad(active);
			}
			if length - (end_shown + TRACK_GAP) > TRACK_CORNER {
				let inactive = bar(
					bounds,
					end.thumb + TRACK_GAP,
					length,
					[TRACK_INSIDE_CORNER, TRACK_CORNER],
					colors.inactive,
				);
				window.paint_quad(inactive);
				window.paint_quad(dot(bounds, length - TRACK_CORNER, colors.active));
			}
		},
	))
}

/// A canvas for the dot of each of a range slider's stops between the ends of its range that
/// follows the values of its thumbs, `start` and `end`, each with stops of its own where either
/// thumb comes within 8 dp of its dot and leaves it.
fn dots(
	start: &Entity<DrivenValue>, end: &Entity<DrivenValue>, track: Track,
) -> impl Iterator<Item = impl IntoElement> {
	let (start, end) = (start.clone(), end.clone());
	fractions(track.steps)
		.skip(1)
		.take(usize::from(track.steps))
		.map(move |fraction| {
			over_track(driven_canvas2(
				&start,
				&end,
				move |canvas| {
					let layout = Layout::new(canvas.width, track.steps);
					let tick = layout.tick(fraction);
					let stops = |thumb: Thumb| {
						let breaks = [tick - TRACK_GAP, tick + TRACK_GAP]
							.into_iter()
							.filter_map(|at| layout.fraction(at));
						let stops = [0., 1.]
							.into_iter()
							.chain(breaks)
							.map(|at| (thumb.number(track, track.value(at)), at));
						drawing_stops(stops)
					};
					(stops(Thumb::Start), stops(Thumb::End))
				},
				|_, start: IntervalEnd<'_, f32>, end: IntervalEnd<'_, f32>, _, _| {
					[
						f32::midpoint(*start.stop, *start.neighbor),
						f32::midpoint(*end.stop, *end.neighbor),
					]
				},
				move |bounds, [start, end], window, _| {
					let layout = Layout::new(bounds.size.width, track.steps);
					let tick = layout.tick(fraction);
					let (start, end) = (layout.thumb(start), layout.thumb(end));
					if (tick - start).abs() > TRACK_GAP && (tick - end).abs() > TRACK_GAP {
						let color = if start + TRACK_GAP <= tick && tick <= end - TRACK_GAP {
							track.colors.active_stop
						} else {
							track.colors.inactive_stop
						};
						window.paint_quad(dot(bounds, tick, color));
					}
				},
			))
		})
}

fn thumb_drawing(
	value: &Entity<DrivenValue>, track: Track, thumb_of: Thumb, width: f32,
) -> impl IntoElement {
	over_track(driven_canvas(
		value,
		move |canvas| {
			let layout = Layout::new(canvas.width, track.steps);
			thumb_stops(track, layout, thumb_of, iter::empty())
		},
		|_, end: IntervalEnd<'_, Place>, _, _| *end.stop,
		move |bounds, place, window, _| {
			window.paint_quad(thumb(bounds, place.thumb, width, track.colors.thumb));
		},
	))
}

/// The drawings of `thumb`, which follow its `value`: 4 dp wide, and 2 dp wide while `press` is.
fn thumb_drawings(
	value: &Entity<DrivenValue>, press: &Entity<DrivenValue>, track: Track, thumb_of: Thumb,
) -> [impl IntoElement; 2] {
	[(THUMB_WIDTH, 1.), (super::PRESSED_THUMB_WIDTH, 0.)].map(|(width, hidden_at)| {
		div()
			.absolute()
			.size_full()
			.bind(press, Bound::hidden_at(hidden_at))
			.child(thumb_drawing(value, track, thumb_of, width))
	})
}
