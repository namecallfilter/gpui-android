// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/DynamicTonalPalette.android.kt`.
//
// Copyright 2021 The Android Open Source Project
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

//! The color roles of the system's palette, as Compose Material 3 derives them on Android 12 and 13,
//! and of a seed color's palettes.
//!
//! Compose derives them one of two ways. On Android 12 and 13 (`dynamicLightColorScheme31` and
//! `dynamicDarkColorScheme31`), it gives each role a tone of one of the system's tonal palettes, and
//! computes the tones that Android does not name from tone 40 of the same palette. From Android 14
//! on (`dynamicLightColorScheme34` and `dynamicDarkColorScheme34`), it reads the role colors that
//! Android has of its own, such as `system_primary_light`. The engine gives the app the tonal
//! palettes and not those role colors, so this crate takes the first way on every version, and on
//! Android 14 and later its roles can differ from Compose's: most visibly under a monochrome theme,
//! whose roles Android does not derive from tones.
//!
//! As in Compose's first way, the surfaces take their tones from the second neutral palette, the
//! neutral variant, whose chroma Compose finds less gray than the first neutral palette's on
//! Android 12 and 13, and the error roles are those of Material's baseline scheme.
//!
//! A seed color's roles are the same tones of the palettes that Material Color Utilities'
//! `CorePalette` derives from it, as Android 12 derives the system's palettes from the wallpaper's.

use gpui::Rgba;
use gpui::android::{SystemPalette, TonalPalette};

use super::ColorScheme;
use super::color_util::{Cam, argb_from_lstar, solve_to_int};

/// The light scheme whose roles are tones of the primary, secondary, tertiary and neutral variant
/// `palettes`, as Compose's `dynamicLightColorScheme31`.
pub(super) fn light(palettes: [impl Fn(u16) -> Rgba; 4]) -> ColorScheme {
	let [primary, secondary, tertiary, neutral_variant] = palettes;
	ColorScheme {
		primary: primary(40),
		on_primary: primary(100),
		primary_container: primary(90),
		on_primary_container: primary(10),
		inverse_primary: primary(80),
		secondary: secondary(40),
		on_secondary: secondary(100),
		secondary_container: secondary(90),
		on_secondary_container: secondary(10),
		tertiary: tertiary(40),
		on_tertiary: tertiary(100),
		tertiary_container: tertiary(90),
		on_tertiary_container: tertiary(10),
		background: neutral_variant(98),
		on_background: neutral_variant(10),
		surface: neutral_variant(98),
		on_surface: neutral_variant(10),
		surface_variant: neutral_variant(90),
		on_surface_variant: neutral_variant(30),
		inverse_surface: neutral_variant(20),
		inverse_on_surface: neutral_variant(95),
		outline: neutral_variant(50),
		outline_variant: neutral_variant(80),
		scrim: neutral_variant(0),
		surface_bright: neutral_variant(98),
		surface_dim: neutral_variant(87),
		surface_container: neutral_variant(94),
		surface_container_high: neutral_variant(92),
		surface_container_highest: neutral_variant(90),
		surface_container_low: neutral_variant(96),
		surface_container_lowest: neutral_variant(100),
		surface_tint: primary(40),
		primary_fixed: primary(90),
		primary_fixed_dim: primary(80),
		on_primary_fixed: primary(10),
		on_primary_fixed_variant: primary(30),
		secondary_fixed: secondary(90),
		secondary_fixed_dim: secondary(80),
		on_secondary_fixed: secondary(10),
		on_secondary_fixed_variant: secondary(30),
		tertiary_fixed: tertiary(90),
		tertiary_fixed_dim: tertiary(80),
		on_tertiary_fixed: tertiary(10),
		on_tertiary_fixed_variant: tertiary(30),
		..ColorScheme::light()
	}
}

/// The dark scheme whose roles are tones of the primary, secondary, tertiary and neutral variant
/// `palettes`, as Compose's `dynamicDarkColorScheme31`.
pub(super) fn dark(palettes: [impl Fn(u16) -> Rgba; 4]) -> ColorScheme {
	let [primary, secondary, tertiary, neutral_variant] = palettes;
	ColorScheme {
		primary: primary(80),
		on_primary: primary(20),
		primary_container: primary(30),
		on_primary_container: primary(90),
		inverse_primary: primary(40),
		secondary: secondary(80),
		on_secondary: secondary(20),
		secondary_container: secondary(30),
		on_secondary_container: secondary(90),
		tertiary: tertiary(80),
		on_tertiary: tertiary(20),
		tertiary_container: tertiary(30),
		on_tertiary_container: tertiary(90),
		background: neutral_variant(6),
		on_background: neutral_variant(90),
		surface: neutral_variant(6),
		on_surface: neutral_variant(90),
		surface_variant: neutral_variant(30),
		on_surface_variant: neutral_variant(80),
		inverse_surface: neutral_variant(90),
		inverse_on_surface: neutral_variant(20),
		outline: neutral_variant(60),
		outline_variant: neutral_variant(30),
		scrim: neutral_variant(0),
		surface_bright: neutral_variant(24),
		surface_dim: neutral_variant(6),
		surface_container: neutral_variant(12),
		surface_container_high: neutral_variant(17),
		surface_container_highest: neutral_variant(22),
		surface_container_low: neutral_variant(10),
		surface_container_lowest: neutral_variant(4),
		surface_tint: primary(80),
		primary_fixed: primary(90),
		primary_fixed_dim: primary(80),
		on_primary_fixed: primary(10),
		on_primary_fixed_variant: primary(30),
		secondary_fixed: secondary(90),
		secondary_fixed_dim: secondary(80),
		on_secondary_fixed: secondary(10),
		on_secondary_fixed_variant: secondary(30),
		tertiary_fixed: tertiary(90),
		tertiary_fixed_dim: tertiary(80),
		on_tertiary_fixed: tertiary(10),
		on_tertiary_fixed_variant: tertiary(30),
		..ColorScheme::dark()
	}
}

/// The tones of the primary, secondary, tertiary and neutral variant palettes of `palette`, which
/// are Android's first, second and third accent palettes and its second neutral palette.
pub(super) fn system_palettes(palette: &SystemPalette) -> [impl Fn(u16) -> Rgba; 4] {
	[
		palette.accent1,
		palette.accent2,
		palette.accent3,
		palette.neutral2,
	]
	.map(|tones| move |tone| tone_of(&tones, tone))
}

/// The color of `palette` at `tone`: the one Android names, or the one that Compose's
/// `dynamicTonalPalette` computes from tone 40 where Android names none.
fn tone_of(palette: &TonalPalette, tone: u16) -> Rgba {
	// Android names tone 99 shade 10, tone 95 shade 50, and every tone of ten shade 1000 less ten
	// times it.
	palette.shade((100 - tone) * 10).unwrap_or_else(|| {
		let tone_40 = palette.shade(600).expect("Android names shade 600");
		rgba(set_luminance(argb(tone_40), f32::from(tone)))
	})
}

/// The tones of the primary, secondary, tertiary and neutral variant palettes that Material Color
/// Utilities' `CorePalette.of` derives from `seed`: the seed's hue at a chroma of at least 48, at
/// 16, 60 degrees on at 24, and at 8.
pub(super) fn seed_palettes(seed: Rgba) -> [impl Fn(u16) -> Rgba; 4] {
	let cam = Cam::from_int(argb(seed));
	let (hue, chroma) = (f64::from(cam.hue), f64::from(cam.chroma));
	[
		(hue, chroma.max(48.)),
		(hue, 16.),
		(hue + 60., 24.),
		(hue, 8.),
	]
	.map(|(hue, chroma)| move |tone| rgba(solve_to_int(hue, chroma, f64::from(tone))))
}

/// Sets the luminance (tone) of `argb` to `new_luminance`, from 0 to 100. Its chroma may decrease,
/// because chroma has a different maximum for any given hue and luminance.
pub(super) fn set_luminance(argb: u32, new_luminance: f32) -> u32 {
	if f64::from(new_luminance) < 0.0001 || f64::from(new_luminance) > 99.9999 {
		return argb_from_lstar(f64::from(new_luminance));
	}

	let base_cam = Cam::from_int(argb);
	solve_to_int(
		f64::from(base_cam.hue),
		f64::from(base_cam.chroma),
		f64::from(new_luminance),
	)
}

/// `color` as Android's `0xAARRGGBB`.
pub(super) fn argb(color: Rgba) -> u32 {
	[color.a, color.r, color.g, color.b]
		.into_iter()
		.fold(0, |argb, channel| (argb << 8) | byte(channel))
}

/// The byte of a channel from 0 to 1, as `gpui::rgba` divides it by 255.
#[expect(
	clippy::cast_possible_truncation,
	clippy::cast_sign_loss,
	reason = "a channel of a `gpui::Rgba` is from 0 to 1, as `gpui::rgba` makes it, and so a byte when multiplied by 255"
)]
fn byte(channel: f32) -> u32 {
	(channel * 255.).round() as u32
}

/// The color of Android's `argb`.
fn rgba(argb: u32) -> Rgba {
	gpui::rgba(argb.rotate_left(8))
}

#[cfg(test)]
mod tests {
	use std::array;

	use gpui::android::{SystemPalette, TonalPalette};
	use gpui::{Rgba, WindowAppearance, rgb};

	use super::{argb, rgba, set_luminance};
	use crate::ColorScheme;

	fn palette() -> SystemPalette {
		let tonal = |palette: u32| TonalPalette {
			shades: array::from_fn(|shade| {
				let shade = u32::try_from(shade).expect("a palette has 13 shades");
				rgb(((palette * 0x28) << 16) | ((shade * 0x13) << 8) | 0x80)
			}),
		};
		SystemPalette {
			accent1: tonal(1),
			accent2: tonal(2),
			accent3: tonal(3),
			neutral1: tonal(4),
			neutral2: tonal(5),
			error: Some(tonal(6)),
		}
	}

	fn shade(palette: &TonalPalette, shade: u16) -> Rgba {
		palette
			.shade(shade)
			.expect("the shade is one Android names")
	}

	fn from_40(palette: &TonalPalette, tone: u8) -> Rgba {
		rgba(set_luminance(argb(shade(palette, 600)), f32::from(tone)))
	}

	#[track_caller]
	fn assert_roles(roles: &[(&str, Rgba, Rgba)]) {
		let actual: Vec<(&str, Rgba)> = roles
			.iter()
			.map(|&(name, actual, _)| (name, actual))
			.collect();
		let expected: Vec<(&str, Rgba)> = roles
			.iter()
			.map(|&(name, _, expected)| (name, expected))
			.collect();
		assert_eq!(actual, expected);
	}

	#[test]
	#[rustfmt::skip] // One role a row, as a table.
	fn each_light_role_is_the_tone_compose_gives_it_on_android_12() {
		let palette = palette();
		let [p, s, t, nv] = [
			&palette.accent1,
			&palette.accent2,
			&palette.accent3,
			&palette.neutral2,
		];
		let light = ColorScheme::dynamic_light(&palette);

		assert_roles(&[
			("primary", light.primary, shade(p, 600)),
			("on_primary", light.on_primary, shade(p, 0)),
			("primary_container", light.primary_container, shade(p, 100)),
			("on_primary_container", light.on_primary_container, shade(p, 900)),
			("inverse_primary", light.inverse_primary, shade(p, 200)),
			("secondary", light.secondary, shade(s, 600)),
			("on_secondary", light.on_secondary, shade(s, 0)),
			("secondary_container", light.secondary_container, shade(s, 100)),
			("on_secondary_container", light.on_secondary_container, shade(s, 900)),
			("tertiary", light.tertiary, shade(t, 600)),
			("on_tertiary", light.on_tertiary, shade(t, 0)),
			("tertiary_container", light.tertiary_container, shade(t, 100)),
			("on_tertiary_container", light.on_tertiary_container, shade(t, 900)),
			("background", light.background, from_40(nv, 98)),
			("on_background", light.on_background, shade(nv, 900)),
			("surface", light.surface, from_40(nv, 98)),
			("on_surface", light.on_surface, shade(nv, 900)),
			("surface_variant", light.surface_variant, shade(nv, 100)),
			("on_surface_variant", light.on_surface_variant, shade(nv, 700)),
			("inverse_surface", light.inverse_surface, shade(nv, 800)),
			("inverse_on_surface", light.inverse_on_surface, shade(nv, 50)),
			("outline", light.outline, shade(nv, 500)),
			("outline_variant", light.outline_variant, shade(nv, 200)),
			("scrim", light.scrim, shade(nv, 1000)),
			("surface_bright", light.surface_bright, from_40(nv, 98)),
			("surface_dim", light.surface_dim, from_40(nv, 87)),
			("surface_container", light.surface_container, from_40(nv, 94)),
			("surface_container_high", light.surface_container_high, from_40(nv, 92)),
			("surface_container_highest", light.surface_container_highest, shade(nv, 100)),
			("surface_container_low", light.surface_container_low, from_40(nv, 96)),
			("surface_container_lowest", light.surface_container_lowest, shade(nv, 0)),
			("surface_tint", light.surface_tint, shade(p, 600)),
			("primary_fixed", light.primary_fixed, shade(p, 100)),
			("primary_fixed_dim", light.primary_fixed_dim, shade(p, 200)),
			("on_primary_fixed", light.on_primary_fixed, shade(p, 900)),
			("on_primary_fixed_variant", light.on_primary_fixed_variant, shade(p, 700)),
			("secondary_fixed", light.secondary_fixed, shade(s, 100)),
			("secondary_fixed_dim", light.secondary_fixed_dim, shade(s, 200)),
			("on_secondary_fixed", light.on_secondary_fixed, shade(s, 900)),
			("on_secondary_fixed_variant", light.on_secondary_fixed_variant, shade(s, 700)),
			("tertiary_fixed", light.tertiary_fixed, shade(t, 100)),
			("tertiary_fixed_dim", light.tertiary_fixed_dim, shade(t, 200)),
			("on_tertiary_fixed", light.on_tertiary_fixed, shade(t, 900)),
			("on_tertiary_fixed_variant", light.on_tertiary_fixed_variant, shade(t, 700)),
		]);
	}

	#[test]
	#[rustfmt::skip] // One role a row, as a table.
	fn each_dark_role_is_the_tone_compose_gives_it_on_android_12() {
		let palette = palette();
		let [p, s, t, nv] = [
			&palette.accent1,
			&palette.accent2,
			&palette.accent3,
			&palette.neutral2,
		];
		let dark = ColorScheme::dynamic_dark(&palette);

		assert_roles(&[
			("primary", dark.primary, shade(p, 200)),
			("on_primary", dark.on_primary, shade(p, 800)),
			("primary_container", dark.primary_container, shade(p, 700)),
			("on_primary_container", dark.on_primary_container, shade(p, 100)),
			("inverse_primary", dark.inverse_primary, shade(p, 600)),
			("secondary", dark.secondary, shade(s, 200)),
			("on_secondary", dark.on_secondary, shade(s, 800)),
			("secondary_container", dark.secondary_container, shade(s, 700)),
			("on_secondary_container", dark.on_secondary_container, shade(s, 100)),
			("tertiary", dark.tertiary, shade(t, 200)),
			("on_tertiary", dark.on_tertiary, shade(t, 800)),
			("tertiary_container", dark.tertiary_container, shade(t, 700)),
			("on_tertiary_container", dark.on_tertiary_container, shade(t, 100)),
			("background", dark.background, from_40(nv, 6)),
			("on_background", dark.on_background, shade(nv, 100)),
			("surface", dark.surface, from_40(nv, 6)),
			("on_surface", dark.on_surface, shade(nv, 100)),
			("surface_variant", dark.surface_variant, shade(nv, 700)),
			("on_surface_variant", dark.on_surface_variant, shade(nv, 200)),
			("inverse_surface", dark.inverse_surface, shade(nv, 100)),
			("inverse_on_surface", dark.inverse_on_surface, shade(nv, 800)),
			("outline", dark.outline, shade(nv, 400)),
			("outline_variant", dark.outline_variant, shade(nv, 700)),
			("scrim", dark.scrim, shade(nv, 1000)),
			("surface_bright", dark.surface_bright, from_40(nv, 24)),
			("surface_dim", dark.surface_dim, from_40(nv, 6)),
			("surface_container", dark.surface_container, from_40(nv, 12)),
			("surface_container_high", dark.surface_container_high, from_40(nv, 17)),
			("surface_container_highest", dark.surface_container_highest, from_40(nv, 22)),
			("surface_container_low", dark.surface_container_low, shade(nv, 900)),
			("surface_container_lowest", dark.surface_container_lowest, from_40(nv, 4)),
			("surface_tint", dark.surface_tint, shade(p, 200)),
			("primary_fixed", dark.primary_fixed, shade(p, 100)),
			("primary_fixed_dim", dark.primary_fixed_dim, shade(p, 200)),
			("on_primary_fixed", dark.on_primary_fixed, shade(p, 900)),
			("on_primary_fixed_variant", dark.on_primary_fixed_variant, shade(p, 700)),
			("secondary_fixed", dark.secondary_fixed, shade(s, 100)),
			("secondary_fixed_dim", dark.secondary_fixed_dim, shade(s, 200)),
			("on_secondary_fixed", dark.on_secondary_fixed, shade(s, 900)),
			("on_secondary_fixed_variant", dark.on_secondary_fixed_variant, shade(s, 700)),
			("tertiary_fixed", dark.tertiary_fixed, shade(t, 100)),
			("tertiary_fixed_dim", dark.tertiary_fixed_dim, shade(t, 200)),
			("on_tertiary_fixed", dark.on_tertiary_fixed, shade(t, 900)),
			("on_tertiary_fixed_variant", dark.on_tertiary_fixed_variant, shade(t, 700)),
		]);
	}

	#[test]
	fn the_error_roles_are_the_baseline_s_and_not_the_system_s() {
		let palette = palette();
		let error_roles = |scheme: ColorScheme| {
			[
				scheme.error,
				scheme.on_error,
				scheme.error_container,
				scheme.on_error_container,
			]
		};

		assert_eq!(
			error_roles(ColorScheme::dynamic_light(&palette)),
			error_roles(ColorScheme::light())
		);
		assert_eq!(
			error_roles(ColorScheme::dynamic_dark(&palette)),
			error_roles(ColorScheme::dark())
		);
	}

	#[test]
	fn the_first_neutral_palette_gives_no_role() {
		let palette = palette();
		let other = SystemPalette {
			neutral1: palette.accent1,
			..palette
		};

		assert_eq!(
			ColorScheme::dynamic_light(&other),
			ColorScheme::dynamic_light(&palette)
		);
		assert_eq!(
			ColorScheme::dynamic_dark(&other),
			ColorScheme::dynamic_dark(&palette)
		);
	}

	#[test]
	fn a_seed_gives_the_accents_that_material_color_utilities_gives_it() {
		let accents = |scheme: ColorScheme| [scheme.primary, scheme.secondary, scheme.tertiary];
		let light = |seed| ColorScheme::from_seed(rgb(seed), WindowAppearance::Light);
		let dark = |seed| ColorScheme::from_seed(rgb(seed), WindowAppearance::Dark);

		assert_eq!(accents(light(0x67_50a4)), [
			rgb(0x67_50a4),
			rgb(0x62_5b71),
			rgb(0x7e_5260)
		]);
		assert_eq!(accents(dark(0x67_50a4)), [
			rgb(0xcf_bcff),
			rgb(0xcb_c2db),
			rgb(0xef_b8c8)
		]);
		assert_eq!(light(0x00_00ff).primary, rgb(0x34_3dff));
		assert_eq!(dark(0x00_00ff).primary, rgb(0xbe_c2ff));
	}

	#[test]
	fn a_color_goes_to_android_s_argb_and_back() {
		let color = gpui::rgba(0x1234_5678);

		assert_eq!(argb(color), 0x7812_3456);
		assert_eq!(rgba(argb(color)), color);
	}
}
