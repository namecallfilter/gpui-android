// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/internal/colorUtil/Frame.android.kt`.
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

//! The viewing conditions that CAM16 takes a color to be seen in.

use std::f64::consts::PI;

use super::cam_utils::{WHITE_POINT_D65, XYZ_TO_CAM16RGB, y_from_lstar};
use super::kotlin_math::{narrow, pow, sqrt};

/// The factors that CAM16 derives from its viewing conditions, of upstream's `Frame.Default` only,
/// which is all that `setLuminance` uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
	pub(super) n: f32,
	pub(super) aw: f32,
	pub(super) nbb: f32,
	pub(super) ncb: f32,
	pub(super) c: f32,
	pub(super) nc: f32,
	pub(super) rgb_d: [f32; 3],
	pub(super) fl: f32,
	pub(super) z: f32,
}

impl Default for Frame {
	/// Upstream's `Frame.Default`, the viewing conditions that sRGB assumes.
	#[expect(
		clippy::many_single_char_names,
		reason = "upstream's names for the quantities of CAM16"
	)]
	fn default() -> Self {
		// sRGB default viewing conditions (Stokes et al., 1996; Li et al., 2017): D65 white point,
		// 200 lux average ambient illuminance (rather than the sRGB spec's 64 lux), midgray
		// background (L* 50, Y ~18.4%), average surround (2.0), and no illuminant discounting.
		let whitepoint = WHITE_POINT_D65;
		let adapting_luminance = narrow(200.0 / PI * y_from_lstar(50.0) / 100.0);
		let background_lstar: f32 = 50.0;
		let surround: f32 = 2.0;

		let matrix = XYZ_TO_CAM16RGB;
		let r_w = (whitepoint[0] * matrix[0][0])
			+ (whitepoint[1] * matrix[0][1])
			+ (whitepoint[2] * matrix[0][2]);
		let g_w = (whitepoint[0] * matrix[1][0])
			+ (whitepoint[1] * matrix[1][1])
			+ (whitepoint[2] * matrix[1][2]);
		let b_w = (whitepoint[0] * matrix[2][0])
			+ (whitepoint[1] * matrix[2][1])
			+ (whitepoint[2] * matrix[2][2]);

		let f = 0.8 + (surround / 10.0);
		let c = if f64::from(f) >= 0.9 {
			lerp(0.59, 0.69, (f - 0.9) * 10.0)
		} else {
			lerp(0.525, 0.59, (f - 0.8) * 10.0)
		};
		let mut d = f
			* (1.0 - ((1.0 / 3.6) * narrow(f64::from((-adapting_luminance - 42.0) / 92.0).exp())));
		d = if f64::from(d) > 1.0 {
			1.0
		} else if f64::from(d) < 0.0 {
			0.0
		} else {
			d
		};
		let nc = f;

		// Use 100.0 rather than the reference white's Y per Fairchild (Color Appearance Models,
		// 3rd ed.), since later steps already scale by reference white luminance.
		let rgb_d = [
			d * (100.0 / r_w) + 1.0 - d,
			d * (100.0 / g_w) + 1.0 - d,
			d * (100.0 / b_w) + 1.0 - d,
		];
		let k = 1.0 / (5.0 * adapting_luminance + 1.0);
		let k4 = k * k * k * k;
		let k4_f = 1.0 - k4;
		let fl = (k4 * adapting_luminance)
			+ (0.1 * k4_f * k4_f * narrow((5.0 * f64::from(adapting_luminance)).cbrt()));

		let n = narrow(y_from_lstar(f64::from(background_lstar))) / whitepoint[1];

		// Schlomer (2018) prints 1.58 in error; the CAM16 base factor is 1.48.
		let z = 1.48 + sqrt(n);

		let nbb = 0.725 / pow(n, 0.2);

		let rgb_a_factors = [
			pow(fl * rgb_d[0] * r_w / 100.0, 0.42),
			pow(fl * rgb_d[1] * g_w / 100.0, 0.42),
			pow(fl * rgb_d[2] * b_w / 100.0, 0.42),
		];

		let rgb_a = rgb_a_factors.map(|factor| (400.0 * factor) / (factor + 27.13));

		let aw = ((2.0 * rgb_a[0]) + rgb_a[1] + (0.05 * rgb_a[2])) * nbb;

		Self {
			n,
			aw,
			nbb,
			ncb: nbb,
			c,
			nc,
			rgb_d,
			fl,
			z,
		}
	}
}

fn lerp(start: f32, stop: f32, amount: f32) -> f32 {
	(1.0 - amount) * start + amount * stop
}
