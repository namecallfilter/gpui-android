// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ProgressIndicator.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/CircularProgressIndicatorTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ProgressIndicatorTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MotionTokens.kt`.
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

//! Material's circular progress indicator.

use std::f32::consts::PI;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, Bound, CubicBezier, DrawingStops, DrivenElement, DrivenValue, Repeat,
	StrokeTrim, driven_canvas,
};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Context, Div, ElementId, Entity, Hsla, Interactivity, LineCap, Path, PathBuilder,
	PathStyle, Pixels, ReadGlobal, Refineable, Rgba, SharedString, Stateful, StrokeOptions,
	StyleRefinement, Window, canvas, div, point, px,
};

use crate::Theme;
use crate::interactive::MergedElement;
use crate::progress::{self, ChosenColors};

const DIAMETER: f32 = 40.;
const STROKE_WIDTH: f32 = 4.;
const GAP: f32 = 4.;
const PERIOD: Duration = Duration::from_millis(6000);
const LEAST_SWEEP: f32 = 0.1;
const MOST_SWEEP: f32 = 0.87;
/// `MotionTokens.EasingStandardCubicBezier`.
const SHRINKING: CubicBezier = CubicBezier::new(0.2, 0., 0., 1.);

/// How far Compose turns its indeterminate indicator, in degrees clockwise, at each stop of its
/// period: three whole turns over the period, and a quarter turn more in the first 300 ms of each
/// 1500 ms.
const TURNS: [(f32, f32); 9] = [
	(0., 0.),
	(0.05, 144.),
	(0.25, 360.),
	(0.3, 504.),
	(0.5, 720.),
	(0.55, 864.),
	(0.75, 1080.),
	(0.8, 1224.),
	(1., 1440.),
];

/// [Material Design circular progress indicator](https://m3.material.io/components/progress-indicators/overview).
///
/// Progress indicators express an unspecified wait time or display the duration of a process.
///
/// A determinate indicator goes clockwise from the top of a circle for as much of the way around
/// as the process has come, over a track that goes the rest of the way. An indeterminate one turns
/// around the circle, growing and shrinking as it turns, with no track.
///
/// The indicator is 40 dp across unless the app's style sizes it, and its strokes are 4 dp wide
/// unless the app gives them a width with [`stroke_width`](Self::stroke_width). It takes no touches, so it has no
/// box around it, and the style the app gives it is the indicator's own.
///
/// An accessibility service is told it is a progress indicator and reads its label, and the
/// progress of a determinate one, from 0 to 1.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct CircularProgressIndicator {
	id: ElementId,
	label: SharedString,
	progress: Option<f32>,
	colors: ChosenColors,
	stroke_width: Pixels,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl CircularProgressIndicator {
	/// A determinate indicator, which shows `progress`, from 0 to 1, and whose `label`
	/// accessibility services read.
	///
	/// A progress under 0 is shown as 0 and one over 1 as 1, and one that is not a number as 0.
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
			stroke_width: px(STROKE_WIDTH),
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
	/// color. An indeterminate indicator has no track.
	pub fn track_color(mut self, color: impl Into<Hsla>) -> Self {
		self.colors.track = Some(color.into());
		self
	}

	/// Strokes this indicator and its track `width` wide in place of 4 dp.
	pub fn stroke_width(mut self, width: Pixels) -> Self {
		self.stroke_width = width;
		self
	}
}

impl Styled for CircularProgressIndicator {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for CircularProgressIndicator {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for CircularProgressIndicator {}

impl RenderOnce for CircularProgressIndicator {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let progress::Colors { indicator, track } = self.colors.in_scheme(&scheme);
		let stroke = f32::from(self.stroke_width);
		let mut root = div().id(self.id.clone()).size(px(DIAMETER));
		root.style().refine(&self.style);
		let root = root
			.accessibility(|accessibility| progress::told(accessibility, self.label, self.progress))
			.merged(self.interactivity);
		let Some(progress) = self.progress else {
			let turning = window.use_keyed_state(self.id, cx, |_, cx| Turning(cx.new(turning)));
			return indeterminate(root, &turning.read(cx).0, stroke, indicator);
		};
		determinate(root, progress, stroke, indicator, track)
	}
}

/// The value that turns an indeterminate indicator and grows and shrinks it.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Turning(Entity<DrivenValue>);

fn determinate(
	root: Stateful<Div>, progress: f32, stroke: f32, indicator: Rgba, track: Rgba,
) -> Stateful<Div> {
	root.child(
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| {
				let gap = gap(bounds, stroke).min(progress);
				// Where less than two gaps are left, Compose's track has a negative sweep,
				// which Android draws back from its start: this track goes over the same part of
				// the circle.
				let (start, end) = (progress + gap, 1. - gap);
				window.paint_path(arc(bounds, stroke, start.min(end), start.max(end)), track);
				window.paint_path(arc(bounds, stroke, 0., progress), indicator);
			},
		)
		.size_full(),
	)
}

/// A value that turns an indeterminate indicator and grows and shrinks it, which the host runs
/// over and over.
pub(crate) fn turning(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::looping(PERIOD, Repeat::Restart, cx)
}

/// How much of the way around an indeterminate indicator goes as [`turning`]'s value grows and
/// shrinks it.
pub(crate) fn sweeps() -> DrawingStops<f32> {
	DrawingStops::new((0., LEAST_SWEEP), (0.5, MOST_SWEEP), CubicBezier::LINEAR)
		.then((1., LEAST_SWEEP), SHRINKING)
}

/// How [`turning`]'s value turns an indeterminate indicator that starts at its top. Compose's
/// starts at the right of the circle, a quarter turn on from the top.
pub(crate) fn turns() -> Bound {
	Bound::rotate(TURNS.map(|(at, degrees)| (at, degrees + 90.)))
}

fn indeterminate(
	root: Stateful<Div>, turning: &Entity<DrivenValue>, stroke: f32, indicator: Rgba,
) -> Stateful<Div> {
	let canvas = driven_canvas(
		turning,
		|_| sweeps(),
		|_, end, _, _| *end.stop,
		move |bounds, sweep, window, _| {
			window.paint_path(arc(bounds, stroke, 0., sweep), indicator);
		},
	);
	root.child(
		div()
			.size_full()
			.bind(turning, turns())
			.child(canvas.size_full()),
	)
}

/// How much of the way around the circle in `bounds` the gap between the indicator and its track
/// is, with the half of the `stroke`'s width that each round cap reaches past its end.
///
/// As in Compose, the way around is that of a circle as wide as `bounds`, and the caps are not
/// counted where `bounds` are taller than wide.
fn gap(bounds: Bounds<Pixels>, stroke: f32) -> f32 {
	let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
	let gap = if height > width { GAP } else { GAP + stroke };
	gap / (PI * width)
}

/// A stroke `stroke` wide with round caps of the circle as wide as `bounds`, at their top left,
/// from `start` to `end` of the way around it, clockwise from its top.
fn arc(bounds: Bounds<Pixels>, stroke: f32, start: f32, end: f32) -> Path {
	let options = StrokeOptions {
		line_width: stroke,
		line_cap: LineCap::Round,
		..StrokeOptions::default()
	};
	let mut builder = PathBuilder::default()
		.with_style(PathStyle::Stroke(options))
		.trim(start, end);
	let width = f32::from(bounds.size.width);
	let radius = (width - stroke) / 2.;
	let at = |x: f32, y: f32| {
		bounds.origin + point(px(width / 2. + x * radius), px(width / 2. + y * radius))
	};
	builder.move_to(at(0., -1.));
	for to in [at(1., 0.), at(0., 1.), at(-1., 0.), at(0., -1.)] {
		builder.arc_to(point(px(radius), px(radius)), px(0.), false, true, to);
	}
	builder
		.build()
		.expect("an indicator's bounds and progress are finite")
}
