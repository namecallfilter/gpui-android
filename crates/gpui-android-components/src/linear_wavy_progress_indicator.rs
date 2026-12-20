// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/LinearWavyProgressModifiers.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/LinearProgressIndicatorTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MotionTokens.kt`.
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

//! Material's wavy linear progress indicator.

use std::array;

use gpui::android::{
	AccessibleElement, DrivenValue, LayoutDirection, StrokeTrim, StyledExt, WindowExt,
	driven_canvas2,
};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Canvas, ElementId, Entity, Hsla, Interactivity, LineCap, PathBuilder, PathStyle,
	Pixels, Point, ReadGlobal, Refineable, Rgba, SharedString, StrokeOptions, StyleRefinement,
	Window, div, point, px,
};

use crate::interactive::MergedElement;
use crate::progress::{self, ChosenColors, Colors};
use crate::wave::{self, Wave};
use crate::{Theme, linear_progress_indicator};

const WIDTH: f32 = 240.;
const HEIGHT: f32 = 10.;
const STROKE: f32 = 4.;
const GAP: f32 = 4.;
const STOP: f32 = 4.;
const DETERMINATE_WAVELENGTH: f32 = 40.;
const INDETERMINATE_WAVELENGTH: f32 = 20.;

/// [Material Design wavy linear progress indicator](https://m3.material.io/components/progress-indicators/overview).
///
/// Progress indicators express an unspecified wait time or display the duration of a process.
///
/// A determinate indicator goes from the start for as much of the way as the process has come,
/// over a track that goes the rest of the way to a stop at its end. An indeterminate one has two
/// lines that cross it, one after the other, over a track around them. The indicator is a wave
/// that moves back along it by its wavelength each second: 40 dp for a determinate one and 20 dp
/// for an indeterminate one. A determinate indicator's wave flattens out over the first tenth of
/// the way and from 95 % on, rising and falling over 500 ms as the progress crosses those.
///
/// The indicator is 240 dp wide and 10 dp tall unless the app's style sizes it, and its strokes
/// are 4 dp wide. In an app laid out from right to left it is turned half a turn, as Compose turns
/// it. It takes no touches, so it has no box around it, and the style the app gives it is the
/// indicator's own.
///
/// An accessibility service is told it is a progress indicator and reads its label, and the
/// progress of a determinate one, from 0 to 1.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct LinearWavyProgressIndicator {
	id: ElementId,
	label: SharedString,
	progress: Option<f32>,
	colors: ChosenColors,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl LinearWavyProgressIndicator {
	/// A determinate indicator, which shows `progress`, from 0 to 1, and whose `label`
	/// accessibility services read.
	///
	/// A progress under 0 is shown as 0 and one over 1 as 1, and one that is not a number as 0.
	/// It keeps its wave with [`Window::use_keyed_state`] by its `id`, so the wave goes on where
	/// it was in each render of its view.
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

impl Styled for LinearWavyProgressIndicator {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for LinearWavyProgressIndicator {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for LinearWavyProgressIndicator {}

impl RenderOnce for LinearWavyProgressIndicator {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let colors = self
			.colors
			.in_scheme(&Theme::global(cx).colors.scheme(window));
		let mut root = div().id(self.id.clone()).w(px(WIDTH)).h(px(HEIGHT));
		root.style().refine(&self.style);
		let root = root
			.accessibility(|accessibility| progress::told(accessibility, self.label, self.progress))
			.merged(self.interactivity);
		// As Compose does, an indicator laid out from right to left is turned half a turn.
		let turned = window.layout_direction() == LayoutDirection::RightToLeft;
		let Some(progress) = self.progress else {
			let motion = window.use_keyed_state(self.id, cx, |_, cx| Motion {
				crossing: cx.new(linear_progress_indicator::crossing),
				phase: cx.new(wave::phase),
			});
			let Motion { crossing, phase } = motion.read(cx);
			return root.child(placed(indeterminate(crossing, phase, colors), turned));
		};
		let wave = Wave::kept(self.id, progress, window, cx);
		let Wave {
			phase, amplitude, ..
		} = wave.read(cx);
		root.child(placed(
			determinate(phase, amplitude, progress, colors),
			turned,
		))
	}
}

fn placed<T: 'static>(canvas: Canvas<T>, turned: bool) -> Canvas<T> {
	canvas
		.size_full()
		.when(turned, |canvas| canvas.rotate(180.))
}

/// The values that move an indeterminate indicator: the one that moves its lines across it, and
/// the one that moves its wave along.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Motion {
	crossing: Entity<DrivenValue>,
	phase: Entity<DrivenValue>,
}

/// A canvas that strokes `progress` of the way along it in `colors.indicator` as a wave that
/// `phase` moves along and that is as tall as `amplitude` has it, and the rest of the way in
/// `colors.track`, with a stop in `colors.indicator` at its end.
///
/// As in Compose, a stroke from a point to itself is left out.
fn determinate(
	phase: &Entity<DrivenValue>, amplitude: &Entity<DrivenValue>, progress: f32, colors: Colors,
) -> Canvas<(f32, f32)> {
	driven_canvas2(
		phase,
		amplitude,
		|_| (wave::whole(), wave::whole()),
		|_, phase, amplitude, _, _| (*phase.stop, *amplitude.stop),
		move |bounds, (phase, amplitude), window, _| {
			let line = Line::new(bounds);
			let head = line.inside(progress * line.width);
			let spacing = line.spacing(progress * line.width);
			if line.end() > head + spacing {
				line.straight(
					(head + spacing).max(line.cap),
					line.end(),
					colors.track,
					window,
				);
			}
			if progress > 0. {
				let wave = WaveShape {
					wavelength: DETERMINATE_WAVELENGTH,
					phase,
					amplitude,
				};
				line.wave(&wave, line.cap, head, colors.indicator, window);
			}
			line.stop(progress, colors.indicator, window);
		},
	)
}

fn indeterminate(
	crossing: &Entity<DrivenValue>, phase: &Entity<DrivenValue>, colors: Colors,
) -> Canvas<Crossed> {
	driven_canvas2(
		crossing,
		phase,
		|_| (linear_progress_indicator::crossing_stops(), wave::whole()),
		|bounds, ends, phase, _, _| {
			let line = Line::new(bounds);
			let (track, neighbor) = (line.track(*ends.stop), line.track(*ends.neighbor));
			// A piece of the track that Compose draws at only the other end of the interval is drawn
			// here with no length, at the end of that piece nearer an end of the indicator, so that
			// the drawings match and the piece grows from or shrinks into that end.
			let pieces: [Option<(f32, f32)>; 3] = array::from_fn(|index| {
				track[index].or_else(|| neighbor[index].map(|piece| line.collapsed(piece)))
			});
			Crossed {
				ends: *ends.stop,
				track: pieces,
				phase: *phase.stop,
			}
		},
		move |bounds, Crossed { ends, track, phase }, window, _| {
			let line = Line::new(bounds);
			for (from, to) in track.into_iter().flatten() {
				line.trimmed(from, to, colors.track, window);
			}
			let [first_head, first_tail, second_head, second_tail] = ends;
			let wave = WaveShape {
				wavelength: INDETERMINATE_WAVELENGTH,
				phase,
				amplitude: 1.,
			};
			for (tail, head) in [(first_tail, first_head), (second_tail, second_head)] {
				let (tail, head) = (
					line.inside(tail * line.width),
					line.inside(head * line.width),
				);
				line.wave(&wave, tail, head, colors.indicator, window);
			}
		},
	)
}

/// An indeterminate indicator at an end of a cell of its drawings.
struct Crossed {
	/// Where along the indicator, from 0 to 1, the ends of its lines are: the first line's head
	/// and tail, and then the second line's.
	ends: [f32; 4],
	/// Where each piece of the track that is drawn at either end of the cell starts and ends along
	/// the canvas, in dp.
	track: [Option<(f32, f32)>; 3],
	/// The phase of the lines' waves.
	phase: f32,
}

struct WaveShape {
	wavelength: f32,
	phase: f32,
	amplitude: f32,
}

/// The middle of an indicator's canvas, along which it strokes.
#[derive(Clone, Copy)]
struct Line {
	bounds: Bounds<Pixels>,
	width: f32,
	/// How far each round cap reaches past the end of a stroke, which strokes are kept in from the
	/// ends of the canvas by. As in Compose, it is 0 where the canvas is taller than wide.
	cap: f32,
}

impl Line {
	fn new(bounds: Bounds<Pixels>) -> Self {
		let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
		Self {
			bounds,
			width,
			cap: if height > width { 0. } else { STROKE / 2. },
		}
	}

	fn end(self) -> f32 {
		self.width - self.cap
	}

	fn inside(self, x: f32) -> f32 {
		x.min(self.end()).max(self.cap)
	}

	/// How far the track keeps from a line whose head is `head` dp along the canvas: the gap, less
	/// where the head is near the start, with the caps on either side of it where the line shows.
	fn spacing(self, head: f32) -> f32 {
		if head < self.cap {
			0.
		} else {
			(head - self.cap).min(GAP) + 2. * self.cap
		}
	}

	/// The three pieces of an indeterminate indicator's track that Compose draws where the ends
	/// of its lines are at `ends`, each from where it starts to where it ends along the canvas:
	/// one beyond the first line, one between the lines, and one before the second, where an
	/// empty line leaves the track whole and Compose's track joins up the pieces around it.
	fn track(self, ends: [f32; 4]) -> [Option<(f32, f32)>; 3] {
		let [first_head, first_tail, second_head, second_tail] = ends.map(|end| end * self.width);
		let spacing = self.spacing(first_head);
		let mut pieces = [None; 3];
		let (mut pen, mut next_end) = (self.end(), self.end());
		for (index, (tail, head)) in [(first_tail, first_head), (second_tail, second_head)]
			.into_iter()
			.enumerate()
		{
			let stop = self.inside(head) + spacing;
			if next_end > stop {
				let to = stop.max(self.cap);
				pieces[index] = Some((to, pen));
				pen = to;
			}
			if head > tail {
				next_end = (self.inside(tail) - spacing).max(self.cap);
				pen = next_end;
			}
		}
		if next_end > self.cap {
			pieces[2] = Some((self.cap, pen));
		}
		pieces
	}

	/// `piece` with no length, at whichever of its ends is nearer an end of the canvas.
	fn collapsed(self, (from, to): (f32, f32)) -> (f32, f32) {
		let at = if from - self.cap <= self.end() - to {
			from
		} else {
			to
		};
		(at, at)
	}

	fn straight(self, from: f32, to: f32, color: Rgba, window: &mut Window) {
		let mut builder = stroke();
		builder.move_to(self.at(from, 0.));
		builder.line_to(self.at(to, 0.));
		paint(builder, color, window);
	}

	/// Strokes in `color` the part from `from` to `to` dp along a straight line across the middle
	/// of the canvas, which draws nothing where `to` is not past `from`.
	fn trimmed(self, from: f32, to: f32, color: Rgba, window: &mut Window) {
		let mut builder = stroke().trim(from / self.width, to / self.width);
		builder.move_to(self.at(0., 0.));
		builder.line_to(self.at(self.width, 0.));
		paint(builder, color, window);
	}

	/// Strokes in `color` the part of `wave` from `from` to `to` dp along the canvas, which draws
	/// nothing where `to` is not past `from`.
	///
	/// As Compose does, it builds the wave from the start of the canvas to two wavelengths past
	/// its end, of quadratic curves each half a wavelength long, and moves it back by the phase,
	/// and shows the part as far along its length as it is along the canvas, which keeps the part
	/// in the same place as the wave moves. The drawings at any phase and amplitude match, so the
	/// host moves the wave between them.
	fn wave(self, wave: &WaveShape, from: f32, to: f32, color: Rgba, window: &mut Window) {
		let height = f32::from(self.bounds.size.height);
		let half = wave.wavelength / 2.;
		let past = self.width + 2. * wave.wavelength;
		let mut length = half;
		while length + half <= past {
			length += half;
		}
		let shift = wave.phase * wave.wavelength;
		let mut builder = stroke().trim((from + shift) / length, (to + shift) / length);
		builder.move_to(self.at(-shift, 0.));
		let reach = wave.amplitude * (height - STROKE);
		let (mut anchor, mut side) = (half, 1.);
		while anchor <= past {
			builder.curve_to(
				self.at(anchor - shift, 0.),
				self.at(anchor - half / 2. - shift, side * reach),
			);
			anchor += half;
			side = -side;
		}
		paint(builder, color, window);
	}

	/// Fills in `color` the round stop at the end of the track of a determinate indicator at
	/// `progress`, which shrinks as the indicator reaches it.
	fn stop(self, progress: f32, color: Rgba, window: &mut Window) {
		let reached = progress * self.width + self.cap;
		let start = self.width - STOP;
		let (size, start) = if start <= reached {
			(STOP - (reached - start), reached)
		} else {
			(STOP, start)
		};
		if size <= 0. {
			return;
		}
		let radius = size / 2.;
		let mut builder = PathBuilder::fill();
		builder.move_to(self.at(start, 0.));
		for x in [start + size, start] {
			builder.arc_to(
				point(px(radius), px(radius)),
				px(0.),
				false,
				true,
				self.at(x, 0.),
			);
		}
		paint(builder, color, window);
	}

	fn at(self, x: f32, y: f32) -> Point<Pixels> {
		let middle = f32::from(self.bounds.size.height) / 2.;
		self.bounds.origin + point(px(x), px(middle + y))
	}
}

fn stroke() -> PathBuilder {
	let options = StrokeOptions {
		line_width: STROKE,
		line_cap: LineCap::Round,
		..StrokeOptions::default()
	};
	PathBuilder::default().with_style(PathStyle::Stroke(options))
}

fn paint(builder: PathBuilder, color: Rgba, window: &mut Window) {
	let path = builder
		.build()
		.expect("an indicator's bounds and progress are finite");
	window.paint_path(path, color);
}
