// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/WavyProgressIndicator.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/MotionTokens.kt`.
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

//! What Material's wavy progress indicators share: their colors and the values that move their
//! waves.

use std::time::Duration;

use gpui::android::{CubicBezier, DrawingStops, DrivenValue, Repeat, Timing};
use gpui::prelude::*;
use gpui::{App, Context, ElementId, Entity, Rgba, Window};

/// How long a wave takes to move along by its wavelength: Compose's moves a wavelength a second.
const PERIOD: Duration = Duration::from_secs(1);

/// How long a determinate indicator's wave takes to rise or fall: `MotionTokens.DurationLong2`.
const RISE: Duration = Duration::from_millis(500);

/// How a determinate indicator's wave rises: `MotionTokens.EasingStandardCubicBezier`.
const RISING: CubicBezier = CubicBezier::new(0.2, 0., 0., 1.);

/// How a determinate indicator's wave falls: `MotionTokens.EasingEmphasizedAccelerateCubicBezier`.
const FALLING: CubicBezier = CubicBezier::new(0.3, 0., 0.8, 0.15);

#[derive(Clone, Copy)]
pub(crate) struct Colors {
	pub(crate) indicator: Rgba,
	pub(crate) track: Rgba,
}

/// A value that moves a wave along, from 0 to 1 of its wavelength, which the host runs over and
/// over.
pub(crate) fn phase(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::looping(PERIOD, Repeat::Restart, cx)
}

/// The stops of a value from 0 to 1, at which a wave is drawn at each end of its phase or its
/// amplitude: the host moves each point of the wave straight between them, as the wave moves.
pub(crate) fn whole() -> DrawingStops<f32> {
	DrawingStops::new((0., 0.), (1., 1.), CubicBezier::LINEAR)
}

/// The values that move a determinate indicator's wave: its phase, and its amplitude, from 0,
/// flat, to 1, which rises and falls as the progress has it.
///
/// It is kept in a state of its own, which never notifies: a state is observed, and while the app
/// observes a value the host tells it of each frame of the value.
pub(crate) struct Wave {
	pub(crate) phase: Entity<DrivenValue>,
	pub(crate) amplitude: Entity<DrivenValue>,
	/// Whether the amplitude is at 1 or on its way there, rather than at 0 or on its way there.
	waving: bool,
}

impl Wave {
	/// The wave of the determinate indicator `id`, kept with [`Window::use_keyed_state`] by its id,
	/// which rises or falls as `progress` has it from where it was in the last render, and starts
	/// where `progress` has it.
	pub(crate) fn kept(
		id: ElementId, progress: f32, window: &mut Window, cx: &mut App,
	) -> Entity<Self> {
		let waving = waving(progress);
		let wave = window.use_keyed_state(id, cx, |_, cx| Self {
			phase: cx.new(phase),
			amplitude: cx.new(|cx| DrivenValue::free(amplitude(waving), cx)),
			waving,
		});
		wave.update(cx, |wave, cx| wave.go_to(waving, cx));
		wave
	}

	/// Has the host move the amplitude to 1 if `waving` or else to 0, unless it is on its way there.
	fn go_to(&mut self, waving: bool, cx: &mut Context<Self>) {
		if waving == self.waving {
			return;
		}
		self.waving = waving;
		let easing = if waving { RISING } else { FALLING };
		self.amplitude
			.update(cx, |value, cx| {
				value.animate_to(amplitude(waving), Timing::tween(RISE, easing), cx)
			})
			.detach();
	}
}

/// Whether a determinate indicator at `progress` has a wave: not over the first tenth of the way
/// nor from 95 % on, as Compose's `indicatorAmplitude` has it.
fn waving(progress: f32) -> bool {
	progress > 0.1 && progress < 0.95
}

fn amplitude(waving: bool) -> f32 {
	if waving { 1. } else { 0. }
}
