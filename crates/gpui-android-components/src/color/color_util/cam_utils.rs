// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/internal/colorUtil/CamUtils.android.kt`.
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

//! Conversions between sRGB colors, linear RGB, XYZ and L*, of the colors `0xAARRGGBB` that
//! Android's `Int` colors are.

#![expect(
	clippy::unreadable_literal,
	reason = "the constants are upstream's, digit for digit"
)]

use super::kotlin_math::{narrow, pow, round};

pub(super) const XYZ_TO_CAM16RGB: [[f32; 3]; 3] = [
	[0.401288, 0.650173, -0.051461],
	[-0.250268, 1.204414, 0.045854],
	[-0.002079, 0.048952, 0.953127],
];

/// The white point of sRGB, D65 (Stokes, Anderson, Chandrasekar, Motta - A Standard Default Color
/// Space for the Internet: sRGB, 1996).
pub(super) const WHITE_POINT_D65: [f32; 3] = [95.047, 100.0, 108.883];

/// A more precise sRGB to XYZ transformation matrix than traditionally used. It was derived using
/// Schlomer's technique of transforming the xyY primaries to XYZ, then applying a correction to
/// ensure mapping from sRGB 1, 1, 1 to the reference white point, D65.
const SRGB_TO_XYZ: [[f64; 3]; 3] = [
	[0.41233895, 0.35762064, 0.18051042],
	[0.2126, 0.7152, 0.0722],
	[0.01932141, 0.11916382, 0.95034478],
];

const XYZ_TO_SRGB: [[f64; 3]; 3] = [
	[
		3.2413774792388685,
		-1.5376652402851851,
		-0.49885366846268053,
	],
	[-0.9691452513005321, 1.8758853451067872, 0.04156585616912061],
	[
		0.05562093689691305,
		-0.20395524564742123,
		1.0571799111220335,
	],
];

pub(super) fn signum(num: f64) -> f64 {
	if num < 0. {
		-1.
	} else if num == 0. {
		0.
	} else {
		1.
	}
}

pub(in crate::color) fn argb_from_lstar(lstar: f64) -> u32 {
	let fy = (lstar + 16.0) / 116.0;
	let kappa = 24389.0 / 27.0;
	let epsilon = 216.0 / 24389.0;
	let l_exceeds_epsilon_kappa = lstar > 8.0;
	let y = if l_exceeds_epsilon_kappa {
		fy * fy * fy
	} else {
		lstar / kappa
	};
	let cube_exceed_epsilon = fy * fy * fy > epsilon;
	let x = if cube_exceed_epsilon {
		fy * fy * fy
	} else {
		lstar / kappa
	};
	let z = if cube_exceed_epsilon {
		fy * fy * fy
	} else {
		lstar / kappa
	};
	let white_point = WHITE_POINT_D65;
	argb_from_xyz(
		x * f64::from(white_point[0]),
		y * f64::from(white_point[1]),
		z * f64::from(white_point[2]),
	)
}

#[expect(
	clippy::many_single_char_names,
	reason = "upstream's names for the coordinates"
)]
fn argb_from_xyz(x: f64, y: f64, z: f64) -> u32 {
	let matrix = XYZ_TO_SRGB;
	let linear_r = matrix[0][0] * x + matrix[0][1] * y + matrix[0][2] * z;
	let linear_g = matrix[1][0] * x + matrix[1][1] * y + matrix[1][2] * z;
	let linear_b = matrix[2][0] * x + matrix[2][1] * y + matrix[2][2] * z;
	let r = delinearized(linear_r);
	let g = delinearized(linear_g);
	let b = delinearized(linear_b);
	argb_from_rgb(r, g, b)
}

/// The color of the linear RGB components `r`, `g` and `b`, each from 0 to 100.
pub(super) fn argb_from_linrgb_components(r: f64, g: f64, b: f64) -> u32 {
	argb_from_rgb(delinearized(r), delinearized(g), delinearized(b))
}

fn delinearized(rgb_component: f64) -> u32 {
	let normalized = rgb_component / 100.0;
	let delinearized = if normalized <= 0.0031308 {
		normalized * 12.92
	} else {
		1.055 * normalized.powf(1.0 / 2.4) - 0.055
	};
	let clamped = round(delinearized * 255.0).clamp(0, 255);
	u32::try_from(clamped).expect("a channel clamped to 0 to 255 is a u32")
}

fn argb_from_rgb(red: u32, green: u32, blue: u32) -> u32 {
	(255 << 24) | ((red & 255) << 16) | ((green & 255) << 8) | (blue & 255)
}

#[cfg(test)]
pub(super) fn lstar_from_int(argb: u32) -> f32 {
	lstar_from_y(y_from_int(argb))
}

#[cfg(test)]
fn lstar_from_y(y: f32) -> f32 {
	let mut y_prime = y;
	y_prime /= 100.0;
	let e = 216. / 24389.;
	if y_prime <= e {
		return (24389. / 27.) * y_prime;
	}
	let y_intermediate = narrow(f64::from(y_prime).cbrt());
	116. * y_intermediate - 16.
}

#[cfg(test)]
fn y_from_int(argb: u32) -> f32 {
	let r = f64::from(linearized(red(argb)));
	let g = f64::from(linearized(green(argb)));
	let b = f64::from(linearized(blue(argb)));
	let matrix = SRGB_TO_XYZ;
	let y = (r * matrix[1][0]) + (g * matrix[1][1]) + (b * matrix[1][2]);
	narrow(y)
}

#[expect(
	clippy::many_single_char_names,
	reason = "upstream's names for the coordinates"
)]
pub(super) fn xyz_from_int(argb: u32) -> [f32; 3] {
	let r = f64::from(linearized(red(argb)));
	let g = f64::from(linearized(green(argb)));
	let b = f64::from(linearized(blue(argb)));

	let matrix = SRGB_TO_XYZ;
	let x = (r * matrix[0][0]) + (g * matrix[0][1]) + (b * matrix[0][2]);
	let y = (r * matrix[1][0]) + (g * matrix[1][1]) + (b * matrix[1][2]);
	let z = (r * matrix[2][0]) + (g * matrix[2][1]) + (b * matrix[2][2]);
	[narrow(x), narrow(y), narrow(z)]
}

/// The relative luminance Y, from 0 to 100, of `lstar`.
pub(super) fn y_from_lstar(lstar: f64) -> f64 {
	let ke = 8.0;
	if lstar > ke {
		((lstar + 16.0) / 116.0).powf(3.0) * 100.0
	} else {
		lstar / (24389.0 / 27.0) * 100.0
	}
}

fn linearized(rgb_component: u8) -> f32 {
	let normalized = f32::from(rgb_component) / 255.0;

	if normalized <= 0.04045 {
		normalized / 12.92 * 100.0
	} else {
		pow((normalized + 0.055) / 1.055, 2.4) * 100.0
	}
}

fn red(argb: u32) -> u8 {
	argb.to_be_bytes()[1]
}

fn green(argb: u32) -> u8 {
	argb.to_be_bytes()[2]
}

fn blue(argb: u32) -> u8 {
	argb.to_be_bytes()[3]
}
