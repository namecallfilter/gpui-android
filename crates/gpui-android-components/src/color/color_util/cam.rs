// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/internal/colorUtil/Cam.android.kt`.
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

//! A color's hue and chroma in CAM16.

use std::f32::consts::PI;

use super::cam_utils::{XYZ_TO_CAM16RGB, xyz_from_int};
use super::frame::Frame;
use super::kotlin_math::{atan2, cos, pow, sign, sqrt};

/// The hue and the chroma of a color in CAM16, which is all of upstream's `Cam` that
/// `setLuminance` reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::color) struct Cam {
	/// In degrees, from 0 to 360.
	pub(in crate::color) hue: f32,
	pub(in crate::color) chroma: f32,
}

impl Cam {
	/// The hue and the chroma of `argb`, seen in the default viewing conditions.
	#[expect(
		clippy::many_single_char_names,
		reason = "upstream's names for the quantities of CAM16"
	)]
	pub(in crate::color) fn from_int(argb: u32) -> Self {
		let frame = Frame::default();
		let xyz = xyz_from_int(argb);

		let matrix = XYZ_TO_CAM16RGB;
		let r_t = (xyz[0] * matrix[0][0]) + (xyz[1] * matrix[0][1]) + (xyz[2] * matrix[0][2]);
		let g_t = (xyz[0] * matrix[1][0]) + (xyz[1] * matrix[1][1]) + (xyz[2] * matrix[1][2]);
		let b_t = (xyz[0] * matrix[2][0]) + (xyz[1] * matrix[2][1]) + (xyz[2] * matrix[2][2]);

		let r_d = frame.rgb_d[0] * r_t;
		let g_d = frame.rgb_d[1] * g_t;
		let b_d = frame.rgb_d[2] * b_t;

		let r_af = pow(frame.fl * r_d.abs() / 100., 0.42);
		let g_af = pow(frame.fl * g_d.abs() / 100., 0.42);
		let b_af = pow(frame.fl * b_d.abs() / 100., 0.42);
		let r_a = sign(r_d) * 400.0 * r_af / (r_af + 27.13);
		let g_a = sign(g_d) * 400.0 * g_af / (g_af + 27.13);
		let b_a = sign(b_d) * 400.0 * b_af / (b_af + 27.13);

		let a = (11. * r_a + -12. * g_a + b_a) / 11.0;
		let b = (r_a + g_a - 2. * b_a) / 9.0;

		let u = (20.0 * r_a + 20.0 * g_a + 21.0 * b_a) / 20.0;
		let p2 = (40.0 * r_a + 20.0 * g_a + b_a) / 20.0;

		let atan2 = atan2(b, a);
		let atan_degrees = atan2 * 180.0 / PI;
		let hue = if atan_degrees < 0. {
			atan_degrees + 360.0
		} else if atan_degrees >= 360. {
			atan_degrees - 360.0
		} else {
			atan_degrees
		};

		let ac = p2 * frame.nbb;

		let j = 100.0 * pow(ac / frame.aw, frame.c * frame.z);

		let hue_prime = if f64::from(hue) < 20.14 {
			hue + 360.
		} else {
			hue
		};
		let e_hue = 0.25 * (cos(hue_prime * PI / 180. + 2.) + 3.8);
		let p1 = 50000.0 / 13.0 * e_hue * frame.nc * frame.ncb;
		let t = p1 * sqrt(a * a + b * b) / (u + 0.305);
		let alpha = pow(t, 0.9) * pow(1.64 - pow(0.29, frame.n), 0.73);
		let chroma = alpha * sqrt(j / 100.);

		Self { hue, chroma }
	}
}
