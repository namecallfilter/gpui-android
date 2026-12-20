// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/internal/CircularWavyProgressModifiers.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/CircularProgressIndicatorTokens.kt`.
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

//! Material's wavy circular progress indicator.

use std::cell::OnceCell;
use std::f32::consts::PI;

use gpui::android::{
	AccessibleElement, CubicBezier, DrawingStops, DrivenElement, DrivenValue, StrokeTrim,
	driven_canvas2,
};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Canvas, ElementId, Entity, Hsla, Interactivity, LineCap, PathBuilder, PathStyle,
	Pixels, Point, ReadGlobal, Refineable, Rgba, SharedString, Size, StrokeOptions,
	StyleRefinement, Window, div, point, px, size,
};

use crate::interactive::MergedElement;
use crate::progress::{self, ChosenColors, Colors};
use crate::wave::{self, Wave};
use crate::{CornerRounding, Morph, RoundedPolygon, Theme, circular_progress_indicator};

const SIZE: f32 = 48.;
const STROKE: f32 = 4.;
const GAP: f32 = 4.;
const WAVELENGTH: f32 = 15.;
const LEAST_WAVES: f32 = 5.;
const INNER_RADIUS: f32 = 0.75;
const ROUNDING: CornerRounding = CornerRounding {
	radius: 0.35,
	smoothing: 0.4,
};
const INNER_ROUNDING: CornerRounding = CornerRounding {
	radius: 0.5,
	smoothing: 0.,
};

/// How many drawings a move of the waves by a wave is drawn in. The host moves each point straight
/// from one drawing to the next, where the waves turn it around the middle, which keeps it within
/// 0.1 dp of where Compose has it on an indicator 48 dp across.
const PHASE_STEPS: u16 = 4;

/// [Material Design wavy circular progress indicator](https://m3.material.io/components/progress-indicators/overview).
///
/// Progress indicators express an unspecified wait time or display the duration of a process.
///
/// A determinate indicator goes clockwise from the top of a circle for as much of the way around
/// as the process has come, over a track that goes the rest of the way. An indeterminate one turns
/// around the circle, growing and shrinking as it turns, over a track around it. The indicator is
/// a ring of waves, about 15 dp long each, that move back around it by a wave each second. A
/// determinate indicator's waves flatten out over the first tenth of the way and from 95 % on,
/// rising and falling over 500 ms as the progress crosses those.
///
/// The indicator is 48 dp across unless the app's style sizes it, and its strokes are 4 dp wide.
/// It takes no touches, so it has no box around it, and the style the app gives it is the
/// indicator's own.
///
/// An accessibility service is told it is a progress indicator and reads its label, and the
/// progress of a determinate one, from 0 to 1.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct CircularWavyProgressIndicator {
	id: ElementId,
	label: SharedString,
	progress: Option<f32>,
	colors: ChosenColors,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl CircularWavyProgressIndicator {
	/// A determinate indicator, which shows `progress`, from 0 to 1, and whose `label`
	/// accessibility services read.
	///
	/// A progress under 0 is shown as 0 and one over 1 as 1, and one that is not a number as 0.
	/// It keeps its waves with [`Window::use_keyed_state`] by its `id`, so they go on where they
	/// were in each render of its view.
	pub fn determinate(
		id: impl Into<ElementId>, label: impl Into<SharedString>, progress: f32,
	) -> Self {
		Self::new(id.into(), label.into(), Some(progress::shown(progress)))
	}

	/// An indeterminate indicator, which turns until it is no longer shown, and whose `label`
	/// accessibility services read.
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

impl Styled for CircularWavyProgressIndicator {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for CircularWavyProgressIndicator {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for CircularWavyProgressIndicator {}

impl RenderOnce for CircularWavyProgressIndicator {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let colors = self
			.colors
			.in_scheme(&Theme::global(cx).colors.scheme(window));
		let mut root = div().id(self.id.clone()).size(px(SIZE));
		root.style().refine(&self.style);
		let root = root
			.accessibility(|accessibility| progress::told(accessibility, self.label, self.progress))
			.merged(self.interactivity);
		let Some(progress) = self.progress else {
			let motion = window.use_keyed_state(self.id, cx, |_, cx| Motion {
				turning: cx.new(circular_progress_indicator::turning),
				phase: cx.new(wave::phase),
			});
			let Motion { turning, phase } = motion.read(cx);
			return root.child(
				div()
					.size_full()
					.bind(turning, circular_progress_indicator::turns())
					.child(indeterminate(turning, phase, colors).size_full()),
			);
		};
		let wave = Wave::kept(self.id, progress, window, cx);
		let Wave {
			phase, amplitude, ..
		} = wave.read(cx);
		root.child(determinate(phase, amplitude, progress, colors).size_full())
	}
}

/// The values that move an indeterminate indicator: the one that turns it and grows and shrinks
/// it, and the one that moves its waves around it.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Motion {
	turning: Entity<DrivenValue>,
	phase: Entity<DrivenValue>,
}

/// A canvas that strokes `progress` of the way around it, clockwise from its top, in
/// `colors.indicator` as waves that `phase` moves around and that are as tall as `amplitude` has
/// them, and the rest of the way in `colors.track`.
fn determinate(
	phase: &Entity<DrivenValue>, amplitude: &Entity<DrivenValue>, progress: f32, colors: Colors,
) -> Canvas<(f32, f32)> {
	let shapes = OnceCell::new();
	driven_canvas2(
		phase,
		amplitude,
		|_| (phase_stops(), wave::whole()),
		|_, phase, amplitude, _, _| (*phase.stop, *amplitude.stop),
		move |bounds, (phase, amplitude), window, _| {
			let shapes = shapes.get_or_init(|| Shapes::new(bounds.size));
			shapes.paint(bounds, progress, phase, amplitude, colors, window);
		},
	)
}

/// A canvas that strokes in `colors.indicator`, clockwise from its top, as much of the way around
/// it as `turning` has it grown, as waves that `phase` moves around, and the rest of the way in
/// `colors.track`.
fn indeterminate(
	turning: &Entity<DrivenValue>, phase: &Entity<DrivenValue>, colors: Colors,
) -> Canvas<(f32, f32)> {
	let shapes = OnceCell::new();
	driven_canvas2(
		turning,
		phase,
		|_| (circular_progress_indicator::sweeps(), phase_stops()),
		|_, sweep, phase, _, _| (*sweep.stop, *phase.stop),
		move |bounds, (sweep, phase), window, _| {
			let shapes = shapes.get_or_init(|| Shapes::new(bounds.size));
			shapes.paint(bounds, sweep, phase, 1., colors, window);
		},
	)
}

fn phase_stops() -> DrawingStops<f32> {
	let at = |step: u16| {
		let phase = f32::from(step) / f32::from(PHASE_STEPS);
		(phase, phase)
	};
	let first = DrawingStops::new(at(0), at(1), CubicBezier::LINEAR);
	(2..=PHASE_STEPS).fold(first, |stops, step| {
		stops.then(at(step), CubicBezier::LINEAR)
	})
}

/// The outlines that an indicator strokes, as Compose builds them for its size, each starting at
/// its top and going clockwise, in the square from (0, 0) to (1, 1).
struct Shapes {
	/// The track's: a circle of as many curves as there are waves.
	circle: RoundedPolygon,
	/// The indicator's: the circle at 0, which morphs into a star with a point for each wave at 1.
	morph: Morph,
	waves: f32,
}

impl Shapes {
	/// The outlines of an indicator `size` dp wide and tall: as many waves as are about
	/// `WAVELENGTH` long around the middle of its stroke, and at least `LEAST_WAVES`.
	fn new(size: Size<Pixels>) -> Self {
		let radius = f32::from(size.width.min(size.height)) / 2. - STROKE / 2.;
		let waves = (2. * PI * radius / WAVELENGTH).round().max(LEAST_WAVES);
		#[expect(
			clippy::cast_possible_truncation,
			clippy::cast_sign_loss,
			reason = "the count is a whole number of at least 5, and an indicator's size keeps it far \
			          inside usize"
		)]
		let count = waves as usize;
		let origin = point(0., 0.);
		let circle = top_first(&RoundedPolygon::circle(count, 1., origin));
		let star = RoundedPolygon::star(count, 1., INNER_RADIUS, origin, ROUNDING, INNER_ROUNDING);
		Self {
			morph: Morph::new(circle.clone(), top_first(&star)),
			circle,
			waves,
		}
	}

	/// Paints in `bounds` an indicator `progress` of the way around, clockwise from its top, as
	/// Compose does: the track, as much of the circle as is left after the progress and the gaps on
	/// either side of it, and over it the progress, as waves moved back around by `phase` of a wave
	/// and as tall as `amplitude` has them.
	///
	/// The waves are a stretch of the morph's outline drawn twice over, as far along it as the
	/// phase has them moved, turned back by as much, so that the stretch stays where it is as the
	/// waves move. The drawings at each phase and amplitude match, so the host moves each point
	/// between them.
	fn paint(
		&self, bounds: Bounds<Pixels>, progress: f32, phase: f32, amplitude: f32, colors: Colors,
		window: &mut Window,
	) {
		let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
		let cap = if height > width { 0. } else { STROKE / 2. };
		let ring = Bounds::centered_at(
			bounds.center(),
			size(px(width - STROKE), px(height - STROKE)),
		);
		// The track's length, which Compose also takes for the stretch that the progress covers.
		let length = ellipse_length(width - STROKE, height - STROKE);
		let covered = progress * length;
		let spacing = (2. * covered.min(cap) + covered.min(GAP)) / length;
		let mut track = stroke().trim(progress + spacing, 1. - spacing);
		self.circle.add_to(&mut track, ring);
		paint(track, colors.track, window);

		let moved = phase / self.waves;
		// Where a part of the outline is along the outline drawn twice over.
		let twice = |along: f32| along / 2.;
		let mut waves = stroke().trim(twice(moved), twice(progress + moved));
		let (sin, cos) = (-2. * PI * moved).sin_cos();
		let (center_x, center_y) = (
			f32::from(ring.size.width) / 2.,
			f32::from(ring.size.height) / 2.,
		);
		self.morph.add_twice_to(amplitude, &mut waves, |vertex| {
			let (x, y) = (
				(vertex.x - 0.5) * 2. * center_x,
				(vertex.y - 0.5) * 2. * center_y,
			);
			ring.center() + point(px(x * cos - y * sin), px(x * sin + y * cos))
		});
		paint(waves, colors.indicator, window);
	}
}

/// `polygon`, which is around (0, 0) with its first vertex on the x axis, turned back a quarter
/// turn so that its outline starts at its top, and fit into the square from (0, 0) to (1, 1) as
/// Compose's normalized polygons are, by the larger side of the box around its points.
fn top_first(polygon: &RoundedPolygon) -> RoundedPolygon {
	let points = polygon.control_bounds().size;
	let side = points.width.max(points.height);
	polygon.transformed(|vertex: Point<f32>| point(vertex.y / side + 0.5, -vertex.x / side + 0.5))
}

/// About how long the ellipse `width` wide and `height` tall is around: Ramanujan's
/// approximation, which is exact for a circle.
fn ellipse_length(width: f32, height: f32) -> f32 {
	let (a, b) = (width / 2., height / 2.);
	PI * (3. * (a + b) - ((3. * a + b) * (a + 3. * b)).sqrt())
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
