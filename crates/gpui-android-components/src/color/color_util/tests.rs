// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidDeviceTest/kotlin/androidx/compose/material3/ColorUtilTest.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! Upstream's tests of the color math that is ported, with its expected values, but for those of
//! CAM16-UCS and color distance, which are not ported.

use gpui::Rgba;

use super::cam_utils::{lstar_from_int, y_from_lstar};
use super::frame::Frame;
use super::{Cam, solve_to_int};
use crate::ColorScheme;
use crate::color::dynamic::{argb, set_luminance};

const BLACK: u32 = 0xff00_0000;
const WHITE: u32 = 0xffff_ffff;
const MIDGRAY: u32 = 0xff77_7777;

const RED: u32 = 0xffff_0000;
const GREEN: u32 = 0xff00_ff00;
const BLUE: u32 = 0xff00_00ff;
const MAGENTA: u32 = 0xffff_00ff;
const CYAN: u32 = 0xff00_ffff;

/// Upstream's `Cam.getInt`, which in the default viewing conditions is `HctSolver.solveToInt`.
fn get_int(hue: f32, chroma: f32, lstar: f32) -> u32 {
	solve_to_int(f64::from(hue), f64::from(chroma), f64::from(lstar))
}

#[track_caller]
fn assert_near(expected: f32, actual: f32) {
	assert!(
		(expected - actual).abs() <= 0.001,
		"{actual} is not {expected}"
	);
}

#[test]
fn set_luminance_0_returns_black() {
	for color in [RED, BLUE, GREEN, MAGENTA, CYAN, WHITE, BLACK] {
		assert_eq!(set_luminance(color, 0.), BLACK);
	}
}

#[test]
fn set_luminance_100_returns_white() {
	for color in [RED, BLUE, GREEN, MAGENTA, CYAN, WHITE, BLACK] {
		assert_eq!(set_luminance(color, 100.), WHITE);
	}
}

/// Upstream's grays but for L* 99, which upstream expects to be white, where its code gives
/// `#FCFCFC`, the gray of L* 99.
#[test]
fn set_luminance_from_black() {
	let expected: [(f32, u32); 24] = [
		(0., 0xff00_0000),
		(0.25, 0xff01_0101),
		(0.5, 0xff02_0202),
		(0.75, 0xff03_0303),
		(1., 0xff04_0404),
		(2., 0xff07_0707),
		(3., 0xff0b_0b0b),
		(4., 0xff0e_0e0e),
		(5., 0xff11_1111),
		(6., 0xff13_1313),
		(7., 0xff15_1515),
		(8., 0xff18_1818),
		(9., 0xff19_1919),
		(10., 0xff1b_1b1b),
		(20., 0xff30_3030),
		(30., 0xff47_4747),
		(40., 0xff5e_5e5e),
		(50., 0xff77_7777),
		(60., 0xff91_9191),
		(70., 0xffab_abab),
		(80., 0xffc6_c6c6),
		(90., 0xffe2_e2e2),
		(98., 0xfff9_f9f9),
		(100., 0xffff_ffff),
	];
	let hex = |(lstar, argb): (f32, u32)| (lstar, format!("{argb:08x}"));
	let actual = expected.map(|(lstar, _)| hex((lstar, set_luminance(BLACK, lstar))));
	assert_eq!(actual, expected.map(hex));
}

/// The tones of blue that material-color-utilities expects of `TonalPalette.fromInt(0xff0000ff)` in
/// `typescript/palettes/palettes_test.ts` at commit fac5217ed82f8e9674d4b23e590afd33862fcd2b, whose
/// `HctSolver` is the one upstream ports. They stand for upstream's tables of red, green and blue,
/// which are not the colors its code gives: they have red at L* 0 a dark red, where upstream's
/// `setLuminance0_returnsBlack` has it black, and upstream's tolerance of 1 on channels of 0 to 1
/// lets them pass.
#[test]
fn set_luminance_gives_the_tones_of_material_color_utilities() {
	let expected: [(f32, u32); 12] = [
		(100., 0xffff_ffff),
		(95., 0xfff1_efff),
		(90., 0xffe0_e0ff),
		(80., 0xffbe_c2ff),
		(70., 0xff9d_a3ff),
		(60., 0xff7c_84ff),
		(50., 0xff5a_64ff),
		(40., 0xff34_3dff),
		(30., 0xff00_00ef),
		(20., 0xff00_01ac),
		(10., 0xff00_006e),
		(0., 0xff00_0000),
	];
	let hex = |(tone, argb): (f32, u32)| (tone, format!("{argb:08x}"));
	let actual = expected.map(|(tone, _)| hex((tone, set_luminance(BLUE, tone))));
	assert_eq!(actual, expected.map(hex));
}

#[test]
fn y_from_midgray() {
	assert!((y_from_lstar(50.0) - 18.418).abs() <= 0.001);
}

#[test]
fn y_from_black() {
	assert!(y_from_lstar(0.0).abs() <= 0.001);
}

#[test]
fn y_from_white() {
	assert!((y_from_lstar(100.0) - 100.0).abs() <= 0.001);
}

#[test]
fn cam_from_red() {
	let cam = Cam::from_int(RED);
	assert_near(113.357, cam.chroma);
	assert_near(27.408, cam.hue);
}

#[test]
fn cam_from_green() {
	let cam = Cam::from_int(GREEN);
	assert_near(108.410, cam.chroma);
	assert_near(142.139, cam.hue);
}

#[test]
fn cam_from_blue() {
	let cam = Cam::from_int(BLUE);
	assert_near(87.230, cam.chroma);
	assert_near(282.788, cam.hue);
}

#[test]
fn cam_from_black() {
	let cam = Cam::from_int(BLACK);
	assert_near(0.0, cam.chroma);
	assert_near(0.0, cam.hue);
}

#[test]
fn cam_from_white() {
	let cam = Cam::from_int(WHITE);
	assert_near(2.869, cam.chroma);
	assert_near(209.492, cam.hue);
}

#[track_caller]
fn assert_gamut_maps_to_itself(color: u32) {
	let cam = Cam::from_int(color);
	assert_eq!(
		format!(
			"{:08x}",
			get_int(cam.hue, cam.chroma, lstar_from_int(color))
		),
		format!("{color:08x}")
	);
}

#[test]
fn red_from_gamut_map() {
	assert_gamut_maps_to_itself(RED);
}

#[test]
fn green_from_gamut_map() {
	assert_gamut_maps_to_itself(GREEN);
}

#[test]
fn blue_from_gamut_map() {
	assert_gamut_maps_to_itself(BLUE);
}

#[test]
fn white_from_gamut_map() {
	assert_gamut_maps_to_itself(WHITE);
}

#[test]
fn black_from_gamut_map() {
	assert_gamut_maps_to_itself(BLACK);
}

#[test]
fn midgray_from_gamut_map() {
	assert_gamut_maps_to_itself(MIDGRAY);
}

#[test]
fn random_green_from_gamut_map() {
	assert_gamut_maps_to_itself(0xff00_9200);
}

#[test]
fn gamut_map_arbitrary_hcl() {
	let color = get_int(309.0, 40.0, 70.0);
	let cam = Cam::from_int(color);

	assert_near(308.759, cam.hue);
	assert_near(40.148, cam.chroma);
	assert_near(70.029, lstar_from_int(color));
}

#[test]
fn viewing_conditions_default() {
	let vc = Frame::default();

	assert_near(0.184, vc.n);
	assert_near(29.981, vc.aw);
	assert_near(1.016, vc.nbb);
	assert_near(1.021, vc.rgb_d[0]);
	assert_near(0.986, vc.rgb_d[1]);
	assert_near(0.933, vc.rgb_d[2]);
}

#[test]
fn hct_reflexivity() {
	let light = ColorScheme::light();
	let baseline: [Rgba; 19] = [
		light.surface,
		light.surface_container,
		light.on_surface,
		light.primary,
		light.on_primary,
		light.secondary,
		light.on_secondary,
		light.tertiary,
		light.on_tertiary,
		light.primary_container,
		light.on_primary_container,
		light.secondary_container,
		light.on_secondary_container,
		light.tertiary_container,
		light.on_tertiary_container,
		light.error,
		light.on_error,
		light.error_container,
		light.on_error_container,
	];
	for color in baseline {
		assert_gamut_maps_to_itself(argb(color));
	}
}
