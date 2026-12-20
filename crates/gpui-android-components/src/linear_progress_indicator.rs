// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ProgressIndicator.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/LinearProgressIndicatorTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ProgressIndicatorTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MotionTokens.kt`.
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

//! Material's linear progress indicator.

use std::iter;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, CubicBezier, DrawingStops, DrivenValue, Repeat, StyledExt, driven_canvas,
};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Context, Div, ElementId, Entity, Hsla, Interactivity, LineCap, PathBuilder,
	PathStyle, Pixels, ReadGlobal, Refineable, Rgba, SharedString, Stateful, StrokeOptions,
	StyleRefinement, Window, canvas, div, point, px,
};

use crate::Theme;
use crate::interactive::MergedElement;
use crate::progress::{self, ChosenColors};

const WIDTH: f32 = 240.;
const HEIGHT: f32 = 4.;
const GAP: f32 = 4.;
const STOP: f32 = 4.;
const STOP_SPACE: f32 = 6.;
const PERIOD: u16 = 1750;

/// When each end of an indeterminate indicator's lines starts to cross it and how long it takes,
/// in ms: the first line's head and tail, and then the second line's.
const ENDS: [(u16, u16); 4] = [(0, 1000), (250, 1000), (650, 850), (900, 850)];

/// How often an indeterminate indicator is drawn, in ms of its period. Between two drawings the
/// host moves each line straight, which stays within 4 dp of Compose's lines on an indicator 400
/// dp wide, and each of `ENDS` starts and stops on a drawing.
const DRAWN_EVERY: u16 = 50;

/// How each end of an indeterminate indicator's lines crosses it:
/// `MotionTokens.EasingEmphasizedAccelerateCubicBezier`.
const CROSSING: [f32; 4] = [0.3, 0., 0.8, 0.15];

/// [Material Design linear progress indicator](https://m3.material.io/components/progress-indicators/overview).
///
/// Progress indicators express an unspecified wait time or display the duration of a process.
///
/// A determinate indicator goes from the left for as much of the way as the process has come,
/// over a track that goes the rest of the way to a stop at its end. An indeterminate one has two
/// lines that cross it, one after the other, over a track around them.
///
/// The indicator is 240 dp wide and 4 dp tall unless the app's style sizes it, and its strokes are
/// as wide as it is tall. It takes no touches, so it has no box around it, and the style the app
/// gives it is the indicator's own.
///
/// An accessibility service is told it is a progress indicator and reads its label, and the
/// progress of a determinate one, from 0 to 1.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct LinearProgressIndicator {
	id: ElementId,
	label: SharedString,
	progress: Option<f32>,
	colors: ChosenColors,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl LinearProgressIndicator {
	/// A determinate indicator, which shows `progress`, from 0 to 1, and whose `label`
	/// accessibility services read.
	///
	/// A progress under 0 is shown as 0 and one over 1 as 1, and one that is not a number as 0.
	pub fn determinate(
		id: impl Into<ElementId>, label: impl Into<SharedString>, progress: f32,
	) -> Self {
		Self::new(id.into(), label.into(), Some(progress::shown(progress)))
	}

	/// An indeterminate indicator, whose lines cross it until it is no longer shown, and whose
	/// `label` accessibility services read.
	///
	/// It keeps its motion with [`Window::use_keyed_state`] by its `id`, so it goes on where it was
	/// in each render of its view.
	pub fn indeterminate(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id.into(), label.into(), None)
	}

	fn new(id: ElementId, label: SharedString, progress: Option<f32>) -> Self {
		Self {
			id,
			label,
			progress,
			colors: ChosenColors::default(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Draws this indicator in `color` in place of the theme's primary color.
	pub fn color(mut self, color: impl Into<Hsla>) -> Self {
		self.colors.indicator = Some(color.into());
		self
	}

	/// Draws this indicator's track in `color` in place of the theme's secondary container
	/// color.
	pub fn track_color(mut self, color: impl Into<Hsla>) -> Self {
		self.colors.track = Some(color.into());
		self
	}
}

impl Styled for LinearProgressIndicator {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for LinearProgressIndicator {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for LinearProgressIndicator {}

impl RenderOnce for LinearProgressIndicator {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let progress::Colors { indicator, track } = self.colors.in_scheme(&scheme);
		let mut root = div().id(self.id.clone()).w(px(WIDTH)).h(px(HEIGHT));
		root.style().refine(&self.style);
		let root = root
			.accessibility(|accessibility| progress::told(accessibility, self.label, self.progress))
			.merged(self.interactivity);
		let Some(progress) = self.progress else {
			let crossing = window.use_keyed_state(self.id, cx, |_, cx| Crossing(cx.new(crossing)));
			return indeterminate(root, &crossing.read(cx).0, indicator, track);
		};
		determinate(root, progress, indicator, track)
	}
}

/// The value that moves an indeterminate indicator's lines across it.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Crossing(Entity<DrivenValue>);

/// `root` with a canvas that strokes `progress` of the way along it in `indicator`, and the rest
/// of the way in `track`, with a stop in `indicator` at its end.
///
/// As in Compose, a stroke from a point to itself is left out.
fn determinate(root: Stateful<Div>, progress: f32, indicator: Rgba, track: Rgba) -> Stateful<Div> {
	root.child(
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				let start = progress + progress.min(gap(bounds));
				if start < 1. {
					bar(bounds, start, 1., track, window);
				}
				if progress > 0. {
					bar(bounds, 0., progress, indicator, window);
				}
				stop(bounds, indicator, window);
			},
		)
		.size_full()
		.auto_mirrored(),
	)
}

/// A value that moves an indeterminate indicator's lines across it, which the host runs over and
/// over.
pub(crate) fn crossing(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::looping(Duration::from_millis(PERIOD.into()), Repeat::Restart, cx)
}

/// Where along an indeterminate indicator, from 0 to 1, the ends of its lines are as
/// [`crossing`]'s value moves them: the first line's head and tail, and then the second line's, at
/// a stop for each drawing.
pub(crate) fn crossing_stops() -> DrawingStops<[f32; 4]> {
	let steps = PERIOD / DRAWN_EVERY;
	let at = |step: u16| (f32::from(step) / f32::from(steps), ends(step * DRAWN_EVERY));
	let first = DrawingStops::new(at(0), at(1), CubicBezier::LINEAR);
	(2..=steps).fold(first, |drawings, step| {
		drawings.then(at(step), CubicBezier::LINEAR)
	})
}

fn indeterminate(
	root: Stateful<Div>, crossing: &Entity<DrivenValue>, indicator: Rgba, track: Rgba,
) -> Stateful<Div> {
	let drawings = crossing_stops();
	root.child(
		driven_canvas(
			crossing,
			|_| drawings,
			|_, end, _, _| (*end.stop, *end.neighbor),
			move |bounds, (ends, neighbor), window, _| {
				lines(bounds, ends, neighbor, indicator, track, window);
			},
		)
		.size_full()
		.auto_mirrored(),
	)
}

/// How far along the indicator each of `ENDS` is `ms` into the period, from 0 to 1.
fn ends(ms: u16) -> [f32; 4] {
	ENDS.map(|(delay, duration)| {
		let moved = ms.saturating_sub(delay);
		if moved == 0 {
			0.
		} else if moved >= duration {
			1.
		} else {
			crossed(f32::from(moved) / f32::from(duration))
		}
	})
}

/// How far along the indicator an end is `moved` of the way through its crossing, which is more
/// than 0 and less than 1.
fn crossed(moved: f32) -> f32 {
	let [x1, y1, x2, y2] = CROSSING;
	let along = |first: f32, second: f32, t: f32| {
		let rest = 1. - t;
		3. * first * t * rest * rest + 3. * second * t * t * rest + t * t * t
	};
	let (mut low, mut high) = (0_f32, 1_f32);
	for _ in 0..32 {
		let middle = f32::midpoint(low, high);
		if along(x1, x2, middle) < moved {
			low = middle;
		} else {
			high = middle;
		}
	}
	along(y1, y2, f32::midpoint(low, high))
}

/// Strokes an indeterminate indicator's two lines in `indicator`, and its track in `track` around
/// them, as Compose does with the lines' ends at `ends`.
///
/// `ends` is one end of an interval of the indicator's drawings, and `neighbor` the other. A
/// stroke that Compose draws at only one of them is drawn at both, where Compose's sums put it, so
/// that the two drawings match and the host moves the stroke between them, where it would
/// otherwise switch from one drawing to the other halfway. The stroke is then shown for all of
/// the interval, where Compose's comes in or leaves partway through it. Where Compose leaves a
/// line out, its head and tail meet at an end of the indicator, so the line is drawn there as the
/// dot that Compose's is as it comes in or leaves.
fn lines(
	bounds: Bounds<Pixels>, ends: [f32; 4], neighbor: [f32; 4], indicator: Rgba, track: Rgba,
	window: &mut Window,
) {
	let gap = gap(bounds);
	let colors = [track, indicator, track, indicator, track];
	let pieces = iter::zip(pieces(ends, gap), pieces(neighbor, gap));
	for ((piece, other), color) in iter::zip(pieces, colors) {
		if piece.drawn || other.drawn {
			bar(bounds, piece.start, piece.end, color, window);
		}
	}
}

struct Piece {
	start: f32,
	end: f32,
	drawn: bool,
}

/// Compose's strokes of an indeterminate indicator whose lines' ends are at `ends`, the first
/// line's head and tail and then the second's, where `gap` is how much of the indicator a gap
/// between a line and the track is: the track before the first line, the first line, the track
/// between the lines, the second line, and the track after it.
fn pieces([first_head, first_tail, second_head, second_tail]: [f32; 4], gap: f32) -> [Piece; 5] {
	let after = |head: f32| if head > 0. { head + gap } else { 0. };
	let before = |tail: f32| if tail < 1. { tail - gap } else { 1. };
	[
		Piece {
			start: after(first_head),
			end: 1.,
			drawn: first_head < 1. - gap,
		},
		Piece {
			start: first_head,
			end: first_tail,
			drawn: first_head - first_tail > 0.,
		},
		Piece {
			start: after(second_head),
			end: before(first_tail),
			drawn: first_tail > gap,
		},
		Piece {
			start: second_head,
			end: second_tail,
			drawn: second_head - second_tail > 0.,
		},
		Piece {
			start: 0.,
			end: before(second_tail),
			drawn: second_tail > gap,
		},
	]
}

/// How much of the indicator in `bounds` the gap between the indicator and its track is, with the
/// half of the stroke's width that each round cap reaches past its end.
///
/// As in Compose, the caps are not counted where `bounds` are taller than wide, which leaves their
/// strokes square.
fn gap(bounds: Bounds<Pixels>) -> f32 {
	let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
	let gap = if height > width { GAP } else { GAP + height };
	gap / width
}

/// Strokes in `color`, as wide as `bounds` are tall and along their middle, from `start` to `end`
/// of the way along them, kept inside `bounds`.
///
/// As in Compose, the stroke has round caps where `bounds` are not taller than wide, and square
/// ones where they are. Compose keeps only round caps inside, and its indeterminate track can
/// reach past the ends of an indicator taller than wide.
fn bar(bounds: Bounds<Pixels>, start: f32, end: f32, color: Rgba, window: &mut Window) {
	let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
	let (cap, reach) = if height > width {
		(LineCap::Butt, 0.)
	} else {
		(LineCap::Round, height / 2.)
	};
	let inside = |fraction: f32| (fraction * width).clamp(reach, width - reach);
	let (from, to) = (inside(start), inside(end));
	let options = StrokeOptions {
		line_width: height,
		line_cap: cap,
		..StrokeOptions::default()
	};
	let mut builder = PathBuilder::default().with_style(PathStyle::Stroke(options));
	builder.move_to(bounds.origin + point(px(from), px(height / 2.)));
	builder.line_to(bounds.origin + point(px(to), px(height / 2.)));
	let path = builder
		.build()
		.expect("an indicator's bounds and progress are finite");
	window.paint_path(path, color);
}

/// Fills in `color` the round stop at the end of the track in `bounds`, as wide as the stroke if
/// that is narrower than `STOP`.
fn stop(bounds: Bounds<Pixels>, color: Rgba, window: &mut Window) {
	let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
	let size = STOP.min(height);
	let space = ((height - size) / 2.).min(STOP_SPACE);
	let radius = size / 2.;
	let (x, y) = (width - radius - space, height / 2.);
	let mut builder = PathBuilder::fill();
	let at = |dx: f32| bounds.origin + point(px(x + dx), px(y));
	builder.move_to(at(-radius));
	for to in [at(radius), at(-radius)] {
		builder.arc_to(point(px(radius), px(radius)), px(0.), false, true, to);
	}
	let path = builder.build().expect("an indicator's bounds are finite");
	window.paint_path(path, color);
}
