// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/LoadingIndicator.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/LoadingIndicatorTokens.kt`.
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

//! Material's loading indicator.

use std::f32::consts::PI;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, Bound, CubicBezier, DrawingStops, DrivenElement, DrivenValue, Repeat,
	StyledExt, driven_canvas,
};
use gpui::prelude::*;
use gpui::{
	App, Bounds, Div, ElementId, Entity, Hsla, Interactivity, PathBuilder, Pixels, ReadGlobal,
	Refineable, Rgba, SharedString, Stateful, StyleRefinement, Window, canvas, div, point, px,
	size,
};

use crate::interactive::MergedElement;
use crate::{MaterialShape, Morph, RoundedPolygon, Theme, progress};

const CONTAINER_SIZE: f32 = 48.;
const ACTIVE_SCALE: f32 = 38. / CONTAINER_SIZE;
const INDETERMINATE_SHAPES: [MaterialShape; 7] = [
	MaterialShape::SoftBurst,
	MaterialShape::Cookie9Sided,
	MaterialShape::Pentagon,
	MaterialShape::Pill,
	MaterialShape::Sunny,
	MaterialShape::Cookie4Sided,
	MaterialShape::Oval,
];

/// How far a determinate indicator is turned at a progress of 1, in degrees clockwise.
const TURNED_BACK: f32 = -180.;

/// How long each step of an indeterminate indicator takes: its spring morphs it into its next
/// shape and turns it a quarter turn, and it waits for the next step.
const STEP: Duration = Duration::from_millis(650);

/// The steps in which an indeterminate indicator's quarter turns take it all the way around.
const QUARTER_TURNS: u8 = 4;

/// How long an indeterminate indicator takes to turn all the way around besides its quarter turns.
const TURN: Duration = Duration::from_millis(4666);

/// The cubic Bézier, of those that start and end at rest, closest to the spring as it rises to its
/// peak, to within 1% of the rise, which moves an indeterminate indicator's drawing there.
const RISING: CubicBezier = CubicBezier::new(0.24, 0., 0.41, 1.);

/// How many stops each quarter turn of an indeterminate indicator has, at even times through its
/// spring, between which it turns at a steady speed.
const TURN_STOPS: u16 = 16;

/// Material Design loading indicator.
///
/// A determinate indicator morphs from a circle into a soft burst as its progress goes from 0 to
/// 1, and turns half a turn back as it does. Its progress is a number the app renders, or a
/// [`DrivenValue`] that the host moves it with, as a pull to refresh does. An indeterminate one morphs through seven of
/// Material's shapes, into the next every 650 ms, and turns as it does, for as long as it is shown.
///
/// The indicator is 48 dp square unless the app's style sizes it, and draws its shapes in the
/// largest square in the middle of it. It takes no touches, so it has no box around it, and the
/// style the app gives it is the indicator's own.
///
/// An accessibility service is told it is a progress indicator and reads its label, and the
/// progress of a determinate one that the app renders, from 0 to 1.
#[derive(Debug, IntoElement)]
#[must_use]
pub struct LoadingIndicator {
	id: ElementId,
	label: SharedString,
	progress: Progress,
	contained: bool,
	color: Option<Hsla>,
	container_color: Option<Hsla>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl LoadingIndicator {
	/// A determinate indicator, which shows `progress`, from 0 to 1, and whose `label`
	/// accessibility services read.
	///
	/// A progress under 0 is shown as 0 and one over 1 as 1, and one that is not a number as 0.
	pub fn determinate(
		id: impl Into<ElementId>, label: impl Into<SharedString>, progress: f32,
	) -> Self {
		Self::new(
			id.into(),
			label.into(),
			Progress::Rendered(progress::shown(progress)),
		)
	}

	/// A determinate indicator whose progress, from 0 to 1, follows `progress` on the frame the
	/// value changes, whether or not the app thread is free, and whose `label` accessibility
	/// services read.
	///
	/// The host morphs and turns the indicator as [`determinate`](Self::determinate)'s progress
	/// does, with no render of the app's views, so a gesture that moves the value, such as a pull
	/// to refresh moving a [`scroll_movement`](DrivenValue::scroll_movement) or a finger dragging a
	/// [free](DrivenValue::free) value, morphs it as the finger moves. A number under 0 is shown as
	/// 0 and one over 1 as 1.
	///
	/// Accessibility services are told it is a progress indicator, as they are of an indeterminate
	/// one, but not its progress, which moves on the host without the app.
	pub fn driven(
		id: impl Into<ElementId>, label: impl Into<SharedString>, progress: &Entity<DrivenValue>,
	) -> Self {
		Self::new(id.into(), label.into(), Progress::Driven(progress.clone()))
	}

	/// An indeterminate indicator, which morphs and turns until it is no longer shown, and whose
	/// `label` accessibility services read.
	///
	/// It keeps its motion with [`Window::use_keyed_state`] by its `id`, so it goes on where it was
	/// in each render of its view.
	pub fn indeterminate(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self::new(id.into(), label.into(), Progress::Indeterminate)
	}

	/// The indicator drawn on a circle in the theme's primary container color, in the color of
	/// content on that container, as Compose's `ContainedLoadingIndicator` is.
	pub fn contained(mut self) -> Self {
		self.contained = true;
		self
	}

	/// Draws this indicator's shapes in `color` in place of the theme's.
	pub fn color(mut self, color: impl Into<Hsla>) -> Self {
		self.color = Some(color.into());
		self
	}

	/// The indicator drawn on a circle in `color`, as [`contained`](Self::contained) draws it on
	/// one in the theme's primary container color.
	pub fn container_color(mut self, color: impl Into<Hsla>) -> Self {
		self.contained = true;
		self.container_color = Some(color.into());
		self
	}

	fn new(id: ElementId, label: SharedString, progress: Progress) -> Self {
		Self {
			id,
			label,
			progress,
			contained: false,
			color: None,
			container_color: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

/// What progress a [`LoadingIndicator`] shows.
#[derive(Debug)]
enum Progress {
	/// A number from 0 to 1, as the app last rendered it.
	Rendered(f32),
	/// The number of a value on the host, which moves the indicator without the app.
	Driven(Entity<DrivenValue>),
	Indeterminate,
}

impl Styled for LoadingIndicator {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for LoadingIndicator {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for LoadingIndicator {}

impl RenderOnce for LoadingIndicator {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let mut root = div().id(self.id.clone()).size(px(CONTAINER_SIZE));
		let color = if self.contained {
			let container = self
				.container_color
				.unwrap_or_else(|| scheme.primary_container.into());
			root = root.bg(container).rounded_full();
			scheme.on_primary_container
		} else {
			scheme.primary
		};
		let color = self.color.map_or(color, Rgba::from);
		root.style().refine(&self.style);
		let told = match self.progress {
			Progress::Rendered(progress) => Some(progress),
			Progress::Driven(_) | Progress::Indeterminate => None,
		};
		let root = root
			.accessibility(|accessibility| progress::told(accessibility, self.label, told))
			.merged(self.interactivity);
		match self.progress {
			Progress::Rendered(progress) => determinate(root, progress, color),
			Progress::Driven(progress) => driven(root, &progress, color),
			Progress::Indeterminate => {
				let motion = window.use_keyed_state(self.id, cx, |_, cx| Motion::new(cx));
				indeterminate(root, motion.read(cx), color)
			}
		}
	}
}

/// `root` with a canvas that fills in `color` the morph from a circle into a soft burst at
/// `progress`, turned back half a turn at 1.
fn determinate(root: Stateful<Div>, progress: f32, color: Rgba) -> Stateful<Div> {
	let (morph, scale) = determinate_morph();
	root.child(
		canvas(
			|_, _, _| (),
			move |bounds, (), window, _| paint(&morph, progress, scale, bounds, color, window),
		)
		.size_full()
		.rotate(TURNED_BACK * progress),
	)
}

/// `root` with a canvas that the host fills in `color` with the morph from a circle into a soft
/// burst at the number of `progress`, in a view that it turns back half a turn at 1.
fn driven(root: Stateful<Div>, progress: &Entity<DrivenValue>, color: Rgba) -> Stateful<Div> {
	let (morph, scale) = determinate_morph();
	// A morph moves each point of its outline in a straight line as its progress goes, so the host
	// draws it at every progress by moving between its outlines at 0 and 1.
	let shape = driven_canvas(
		progress,
		|_| DrawingStops::new((0., 0.), (1., 1.), CubicBezier::LINEAR),
		|_, end, _, _| *end.stop,
		move |bounds, progress, window, _| paint(&morph, progress, scale, bounds, color, window),
	);
	root.child(
		div()
			.size_full()
			.bind(progress, Bound::rotate([(0., 0.), (1., TURNED_BACK)]))
			.child(shape.size_full()),
	)
}

/// The morph of a determinate indicator, from a circle into a soft burst, and how much of the
/// indicator's square it is drawn on.
fn determinate_morph() -> (Morph, f32) {
	// The circle is turned as the soft burst is, a twentieth of a turn, so that one morphs smoothly
	// into the other.
	let (sin, cos) = (PI / 10.).sin_cos();
	let circle = MaterialShape::Circle.polygon().transformed(|vertex| {
		point(
			vertex.x * cos - vertex.y * sin,
			vertex.x * sin + vertex.y * cos,
		)
	});
	let soft_burst = MaterialShape::SoftBurst.polygon();
	let scale = scale([&circle, &soft_burst]);
	(Morph::new(circle.normalized(), soft_burst), scale)
}

/// What keeps an indeterminate indicator moving: its morphs, how large it draws them, and the
/// values that move it.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
struct Motion {
	/// The morph from each shape into the next.
	morphs: Rc<[Morph]>,
	scale: f32,
	/// Goes through the morphs, a step each.
	morphing: Entity<DrivenValue>,
	/// Goes through the quarter turns, a step each.
	stepping: Entity<DrivenValue>,
	/// Turns the indicator all the way around in `TURN`.
	turning: Entity<DrivenValue>,
}

impl Motion {
	fn new(cx: &mut Context<Self>) -> Self {
		let polygons = INDETERMINATE_SHAPES.map(MaterialShape::polygon);
		let nexts = polygons.iter().cycle().skip(1);
		let morphs = polygons
			.iter()
			.zip(nexts)
			.map(|(shape, next)| Morph::new(shape.clone(), next.clone()))
			.collect();
		let steps = u32::try_from(polygons.len()).expect("an indicator has few shapes");
		// The host runs a looping value on the frames that show a node bound to it, and the nodes
		// bound to these are added and shown together, so each quarter turn goes with its morph.
		Self {
			morphs,
			scale: scale(&polygons),
			morphing: cx.new(|cx| DrivenValue::looping(STEP * steps, Repeat::Restart, cx)),
			stepping: cx.new(|cx| {
				DrivenValue::looping(STEP * u32::from(QUARTER_TURNS), Repeat::Restart, cx)
			}),
			turning: cx.new(|cx| DrivenValue::looping(TURN, Repeat::Restart, cx)),
		}
	}
}

/// `root` with a canvas that fills in `color` the morphs that `motion` moves it through, in a view
/// that `motion` turns a quarter turn with each morph, in one that it turns steadily.
fn indeterminate(root: Stateful<Div>, motion: &Motion, color: Rgba) -> Stateful<Div> {
	let spring = Spring::new();
	let steps = u8::try_from(motion.morphs.len()).expect("an indicator has few shapes");
	let (morphs, scale) = (Rc::clone(&motion.morphs), motion.scale);
	let morph_stops = shape_stops(&spring, steps);
	let shapes = driven_canvas(
		&motion.morphing,
		|_| morph_stops,
		|_, end, _, _| {
			// An interval from one morph to the next is a wait, through which the indicator shows
			// the first at its end.
			if end.neighbor.0 < end.stop.0 {
				*end.neighbor
			} else {
				*end.stop
			}
		},
		move |bounds, (index, progress), window, _| {
			paint(&morphs[index], progress, scale, bounds, color, window);
		},
	);
	root.child(
		div()
			.size_full()
			.bind(&motion.turning, Bound::rotate([(0., 0.), (1., 360.)]))
			.child(
				div()
					.size_full()
					.bind(&motion.stepping, Bound::rotate(step_turns(&spring)))
					.child(shapes.size_full()),
			),
	)
}

/// The stops of an indeterminate indicator's drawing through its `steps` steps, each the index of
/// a morph and a progress of it: in each step, the step's morph rises along `RISING` to the
/// spring's peak, comes back to its end as Compose ends the spring, and waits there.
fn shape_stops(spring: &Spring, steps: u8) -> DrawingStops<(usize, f32)> {
	let (peak, end) = (spring.peak(), spring.end());
	let overshoot = spring.at(peak);
	let peak_of = |step: u8| (through(step, steps, peak), (usize::from(step), overshoot));
	let mut drawing = DrawingStops::new((0., (0, 0.)), peak_of(0), RISING);
	for step in 0..steps {
		if step > 0 {
			let start = (through(step, steps, 0.), (usize::from(step), 0.));
			drawing = drawing
				.then(start, CubicBezier::LINEAR)
				.then(peak_of(step), RISING);
		}
		let ended = (through(step, steps, end), (usize::from(step), 1.));
		drawing = drawing.then(ended, CubicBezier::LINEAR);
	}
	// Where the first morph starts again, which only the wait before it draws.
	drawing.then((1., (usize::from(steps), 0.)), CubicBezier::LINEAR)
}

/// How far an indeterminate indicator is turned with its morphs, in degrees clockwise, at stops
/// through its quarter turns: in each step, a quarter turn as the spring has it, from a quarter
/// turn on at first.
fn step_turns(spring: &Spring) -> Vec<(f32, f32)> {
	let end = spring.end();
	let mut turns = Vec::new();
	for step in 0..QUARTER_TURNS {
		let from = 90. * f32::from(step + 1);
		for stop in 0..TURN_STOPS {
			let seconds = end * f32::from(stop) / f32::from(TURN_STOPS);
			turns.push((
				through(step, QUARTER_TURNS, seconds),
				from + 90. * spring.at(seconds),
			));
		}
		turns.push((through(step, QUARTER_TURNS, end), from + 90.));
	}
	turns.push((1., 90. * f32::from(QUARTER_TURNS + 1)));
	turns
}

/// How far through `steps` steps, from 0 to 1, an indeterminate indicator is `seconds` into the
/// one at `step`.
fn through(step: u8, steps: u8, seconds: f32) -> f32 {
	(f32::from(step) + seconds / STEP.as_secs_f32()) / f32::from(steps)
}

/// The spring that morphs an indeterminate indicator into its next shape and turns it a quarter
/// turn as it does: Compose's, of a stiffness of 200 and a damping ratio of 0.6, which overshoots.
struct Spring {
	/// How quickly its swings die away, per second.
	decay: f32,
	/// How quickly it swings, in radians a second.
	swing: f32,
}

impl Spring {
	const DAMPING_RATIO: f32 = 0.6;
	const STIFFNESS: f32 = 200.;
	/// How near its end, of the 0 to 1 it moves, Compose has the spring stay before it ends it:
	/// its visibility threshold.
	const THRESHOLD: f32 = 0.1;

	fn new() -> Self {
		let natural = Self::STIFFNESS.sqrt();
		Self {
			decay: Self::DAMPING_RATIO * natural,
			swing: natural * (1. - Self::DAMPING_RATIO.powi(2)).sqrt(),
		}
	}

	/// How far it has moved, from 0 to 1, `seconds` after it starts at rest: past 1 while it
	/// overshoots.
	fn at(&self, seconds: f32) -> f32 {
		let angle = self.swing * seconds;
		let rest = angle.cos() + self.decay / self.swing * angle.sin();
		1. - (-self.decay * seconds).exp() * rest
	}

	/// When it overshoots the most, in seconds.
	fn peak(&self) -> f32 {
		PI / self.swing
	}

	/// When Compose ends it and puts it at its end, in seconds: when the bound of its swings falls
	/// within its threshold of the end, as Compose reckons it for a spring that starts at rest.
	fn end(&self) -> f32 {
		let bound = (self.decay / self.swing).hypot(1.);
		(bound / Self::THRESHOLD).ln() / self.decay
	}
}

/// How much of the side of the indicator's square its shapes are drawn on: as much as keeps each
/// of `polygons` in the square as it turns, and `ACTIVE_SCALE` of that.
fn scale<'a>(polygons: impl IntoIterator<Item = &'a RoundedPolygon>) -> f32 {
	let fits = polygons.into_iter().map(|polygon| {
		let (bounds, turning) = (polygon.control_bounds().size, polygon.max_bounds().size);
		// The larger keeps a shape much wider than tall, such as a pill, from shrinking them all.
		(bounds.width / turning.width).max(bounds.height / turning.height)
	});
	fits.fold(1., f32::min) * ACTIVE_SCALE
}

/// Fills `morph` at `progress` in `color`, on `scale` of the largest square in the middle of
/// `bounds`, in its middle.
fn paint(
	morph: &Morph, progress: f32, scale: f32, bounds: Bounds<Pixels>, color: Rgba,
	window: &mut Window,
) {
	let side = bounds.size.width.min(bounds.size.height) * scale;
	let mut builder = PathBuilder::fill();
	morph.add_to(
		progress,
		&mut builder,
		Bounds::centered_at(bounds.center(), size(side, side)),
	);
	let path = builder
		.build()
		.expect("Material's shapes have finite points");
	window.paint_path(path, color);
}
