// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ColorScheme.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ColorLightTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ColorDarkTokens.kt`.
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

//! Material's color roles.

use gpui::android::SystemPalette;
use gpui::{Rgba, WindowAppearance, rgb};

use super::{dynamic, palette_tokens as palette};

/// The colors of Material's color roles, which components take their colors from.
///
/// [`ColorScheme::light`] and [`ColorScheme::dark`] are Material's baseline schemes,
/// [`ColorScheme::dynamic_light`] and [`ColorScheme::dynamic_dark`] derive the roles from the
/// system's palette, and [`ColorScheme::from_seed`] derives them from one color.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorScheme {
	/// The primary color is the color displayed most frequently across your app's screens and
	/// components.
	pub primary: Rgba,
	/// Color used for text and icons displayed on top of the primary color.
	pub on_primary: Rgba,
	/// The preferred tonal color of containers.
	pub primary_container: Rgba,
	/// The color (and state variants) that should be used for content on top of
	/// [`primary_container`](Self::primary_container).
	pub on_primary_container: Rgba,
	/// Color to be used as a "primary" color in places where the inverse color scheme is needed,
	/// such as the action on a [`SnackbarHost`](crate::SnackbarHost).
	pub inverse_primary: Rgba,
	/// The secondary color provides more ways to accent and distinguish your product. Secondary
	/// colors are best for:
	///
	/// - Floating action buttons
	/// - Selection controls, like checkboxes and radio buttons
	/// - Highlighting selected text
	/// - Links and headlines
	pub secondary: Rgba,
	/// Color used for text and icons displayed on top of the secondary color.
	pub on_secondary: Rgba,
	/// A tonal color to be used in containers.
	pub secondary_container: Rgba,
	/// The color (and state variants) that should be used for content on top of
	/// [`secondary_container`](Self::secondary_container).
	pub on_secondary_container: Rgba,
	/// The tertiary color that can be used to balance primary and secondary colors, or bring
	/// heightened attention to an element such as an input field.
	pub tertiary: Rgba,
	/// Color used for text and icons displayed on top of the tertiary color.
	pub on_tertiary: Rgba,
	/// A tonal color to be used in containers.
	pub tertiary_container: Rgba,
	/// The color (and state variants) that should be used for content on top of
	/// [`tertiary_container`](Self::tertiary_container).
	pub on_tertiary_container: Rgba,
	/// The background color that appears behind scrollable content.
	pub background: Rgba,
	/// Color used for text and icons displayed on top of the background color.
	pub on_background: Rgba,
	/// The surface color that affects surfaces of components, such as cards, sheets, and menus.
	pub surface: Rgba,
	/// Color used for text and icons displayed on top of the surface color.
	pub on_surface: Rgba,
	/// Another option for a color with similar uses of [`surface`](Self::surface).
	pub surface_variant: Rgba,
	/// The color (and state variants) that can be used for content on top of
	/// [`surface`](Self::surface).
	pub on_surface_variant: Rgba,
	/// This color will be used by components that apply tonal elevation and is applied on top of
	/// [`surface`](Self::surface). The higher the elevation the more this color is used.
	pub surface_tint: Rgba,
	/// A color that contrasts sharply with [`surface`](Self::surface). Useful for surfaces that sit
	/// on top of other surfaces with [`surface`](Self::surface) color.
	pub inverse_surface: Rgba,
	/// A color that contrasts well with [`inverse_surface`](Self::inverse_surface). Useful for
	/// content that sits on top of containers that are [`inverse_surface`](Self::inverse_surface).
	pub inverse_on_surface: Rgba,
	/// The error color is used to indicate errors in components, such as invalid text in a text
	/// field.
	pub error: Rgba,
	/// Color used for text and icons displayed on top of the error color.
	pub on_error: Rgba,
	/// The preferred tonal color of error containers.
	pub error_container: Rgba,
	/// The color (and state variants) that should be used for content on top of
	/// [`error_container`](Self::error_container).
	pub on_error_container: Rgba,
	/// Subtle color used for boundaries. Outline color role adds contrast for accessibility
	/// purposes.
	pub outline: Rgba,
	/// Utility color used for boundaries for decorative elements when strong contrast is not
	/// required.
	pub outline_variant: Rgba,
	/// Color of a scrim that obscures content.
	pub scrim: Rgba,
	/// A [`surface`](Self::surface) variant that is always brighter than
	/// [`surface`](Self::surface), whether in light or dark mode.
	pub surface_bright: Rgba,
	/// A [`surface`](Self::surface) variant that affects containers of components, such as cards,
	/// sheets, and menus.
	pub surface_container: Rgba,
	/// A [`surface`](Self::surface) variant for containers with higher emphasis than
	/// [`surface_container`](Self::surface_container). Use this role for content which requires
	/// more emphasis than [`surface_container`](Self::surface_container).
	pub surface_container_high: Rgba,
	/// A [`surface`](Self::surface) variant for containers with higher emphasis than
	/// [`surface_container_high`](Self::surface_container_high). Use this role for content which
	/// requires more emphasis than [`surface_container_high`](Self::surface_container_high).
	pub surface_container_highest: Rgba,
	/// A [`surface`](Self::surface) variant for containers with lower emphasis than
	/// [`surface_container`](Self::surface_container). Use this role for content which requires
	/// less emphasis than [`surface_container`](Self::surface_container).
	pub surface_container_low: Rgba,
	/// A [`surface`](Self::surface) variant for containers with lower emphasis than
	/// [`surface_container_low`](Self::surface_container_low). Use this role for content which
	/// requires less emphasis than [`surface_container_low`](Self::surface_container_low).
	pub surface_container_lowest: Rgba,
	/// A [`surface`](Self::surface) variant that is always dimmer than [`surface`](Self::surface),
	/// whether in light or dark mode.
	pub surface_dim: Rgba,
	/// A [`primary`](Self::primary) variant that maintains the same tone in light and dark themes.
	/// The fixed color role may be used instead of the equivalent container role in situations
	/// where such fixed behavior is desired.
	pub primary_fixed: Rgba,
	/// A [`primary`](Self::primary) variant that maintains the same tone in light and dark themes.
	/// Dim roles provide a stronger, more emphasized tone relative to the equivalent fixed color.
	pub primary_fixed_dim: Rgba,
	/// Color used for text and icons displayed on top of [`primary_fixed`](Self::primary_fixed) or
	/// [`primary_fixed_dim`](Self::primary_fixed_dim). Maintains the same tone in light and dark
	/// themes.
	pub on_primary_fixed: Rgba,
	/// An [`on_primary_fixed`](Self::on_primary_fixed) variant which provides less emphasis. Useful
	/// when a strong contrast is not required.
	pub on_primary_fixed_variant: Rgba,
	/// A [`secondary`](Self::secondary) variant that maintains the same tone in light and dark
	/// themes. The fixed color role may be used instead of the equivalent container role in
	/// situations where such fixed behavior is desired.
	pub secondary_fixed: Rgba,
	/// A [`secondary`](Self::secondary) variant that maintains the same tone in light and dark
	/// themes. Dim roles provide a stronger, more emphasized tone relative to the equivalent fixed
	/// color.
	pub secondary_fixed_dim: Rgba,
	/// Color used for text and icons displayed on top of [`secondary_fixed`](Self::secondary_fixed)
	/// or [`secondary_fixed_dim`](Self::secondary_fixed_dim). Maintains the same tone in light and
	/// dark themes.
	pub on_secondary_fixed: Rgba,
	/// An [`on_secondary_fixed`](Self::on_secondary_fixed) variant which provides less emphasis.
	/// Useful when a strong contrast is not required.
	pub on_secondary_fixed_variant: Rgba,
	/// A [`tertiary`](Self::tertiary) variant that maintains the same tone in light and dark
	/// themes. The fixed color role may be used instead of the equivalent container role in
	/// situations where such fixed behavior is desired.
	pub tertiary_fixed: Rgba,
	/// A [`tertiary`](Self::tertiary) variant that maintains the same tone in light and dark
	/// themes. Dim roles provide a stronger, more emphasized tone relative to the equivalent fixed
	/// color.
	pub tertiary_fixed_dim: Rgba,
	/// Color used for text and icons displayed on top of [`tertiary_fixed`](Self::tertiary_fixed)
	/// or [`tertiary_fixed_dim`](Self::tertiary_fixed_dim). Maintains the same tone in light and
	/// dark themes.
	pub on_tertiary_fixed: Rgba,
	/// An [`on_tertiary_fixed`](Self::on_tertiary_fixed) variant which provides less emphasis.
	/// Useful when a strong contrast is not required.
	pub on_tertiary_fixed_variant: Rgba,
}

impl ColorScheme {
	/// Material's baseline light scheme, Compose's `lightColorScheme()`.
	#[must_use]
	pub fn light() -> Self {
		Self {
			primary: rgb(palette::PRIMARY_40),
			on_primary: rgb(palette::PRIMARY_100),
			primary_container: rgb(palette::PRIMARY_90),
			on_primary_container: rgb(palette::PRIMARY_10),
			inverse_primary: rgb(palette::PRIMARY_80),
			secondary: rgb(palette::SECONDARY_40),
			on_secondary: rgb(palette::SECONDARY_100),
			secondary_container: rgb(palette::SECONDARY_90),
			on_secondary_container: rgb(palette::SECONDARY_10),
			tertiary: rgb(palette::TERTIARY_40),
			on_tertiary: rgb(palette::TERTIARY_100),
			tertiary_container: rgb(palette::TERTIARY_90),
			on_tertiary_container: rgb(palette::TERTIARY_10),
			background: rgb(palette::NEUTRAL_98),
			on_background: rgb(palette::NEUTRAL_10),
			surface: rgb(palette::NEUTRAL_98),
			on_surface: rgb(palette::NEUTRAL_10),
			surface_variant: rgb(palette::NEUTRAL_VARIANT_90),
			on_surface_variant: rgb(palette::NEUTRAL_VARIANT_30),
			surface_tint: rgb(palette::PRIMARY_40),
			inverse_surface: rgb(palette::NEUTRAL_20),
			inverse_on_surface: rgb(palette::NEUTRAL_95),
			error: rgb(palette::ERROR_40),
			on_error: rgb(palette::ERROR_100),
			error_container: rgb(palette::ERROR_90),
			on_error_container: rgb(palette::ERROR_10),
			outline: rgb(palette::NEUTRAL_VARIANT_50),
			outline_variant: rgb(palette::NEUTRAL_VARIANT_80),
			scrim: rgb(palette::NEUTRAL_0),
			surface_bright: rgb(palette::NEUTRAL_98),
			surface_container: rgb(palette::NEUTRAL_94),
			surface_container_high: rgb(palette::NEUTRAL_92),
			surface_container_highest: rgb(palette::NEUTRAL_90),
			surface_container_low: rgb(palette::NEUTRAL_96),
			surface_container_lowest: rgb(palette::NEUTRAL_100),
			surface_dim: rgb(palette::NEUTRAL_87),
			primary_fixed: rgb(palette::PRIMARY_90),
			primary_fixed_dim: rgb(palette::PRIMARY_80),
			on_primary_fixed: rgb(palette::PRIMARY_10),
			on_primary_fixed_variant: rgb(palette::PRIMARY_30),
			secondary_fixed: rgb(palette::SECONDARY_90),
			secondary_fixed_dim: rgb(palette::SECONDARY_80),
			on_secondary_fixed: rgb(palette::SECONDARY_10),
			on_secondary_fixed_variant: rgb(palette::SECONDARY_30),
			tertiary_fixed: rgb(palette::TERTIARY_90),
			tertiary_fixed_dim: rgb(palette::TERTIARY_80),
			on_tertiary_fixed: rgb(palette::TERTIARY_10),
			on_tertiary_fixed_variant: rgb(palette::TERTIARY_30),
		}
	}

	/// Material's baseline dark scheme, Compose's `darkColorScheme()`.
	#[must_use]
	pub fn dark() -> Self {
		Self {
			primary: rgb(palette::PRIMARY_80),
			on_primary: rgb(palette::PRIMARY_20),
			primary_container: rgb(palette::PRIMARY_30),
			on_primary_container: rgb(palette::PRIMARY_90),
			inverse_primary: rgb(palette::PRIMARY_40),
			secondary: rgb(palette::SECONDARY_80),
			on_secondary: rgb(palette::SECONDARY_20),
			secondary_container: rgb(palette::SECONDARY_30),
			on_secondary_container: rgb(palette::SECONDARY_90),
			tertiary: rgb(palette::TERTIARY_80),
			on_tertiary: rgb(palette::TERTIARY_20),
			tertiary_container: rgb(palette::TERTIARY_30),
			on_tertiary_container: rgb(palette::TERTIARY_90),
			background: rgb(palette::NEUTRAL_6),
			on_background: rgb(palette::NEUTRAL_90),
			surface: rgb(palette::NEUTRAL_6),
			on_surface: rgb(palette::NEUTRAL_90),
			surface_variant: rgb(palette::NEUTRAL_VARIANT_30),
			on_surface_variant: rgb(palette::NEUTRAL_VARIANT_80),
			surface_tint: rgb(palette::PRIMARY_80),
			inverse_surface: rgb(palette::NEUTRAL_90),
			inverse_on_surface: rgb(palette::NEUTRAL_20),
			error: rgb(palette::ERROR_80),
			on_error: rgb(palette::ERROR_20),
			error_container: rgb(palette::ERROR_30),
			on_error_container: rgb(palette::ERROR_90),
			outline: rgb(palette::NEUTRAL_VARIANT_60),
			outline_variant: rgb(palette::NEUTRAL_VARIANT_30),
			scrim: rgb(palette::NEUTRAL_0),
			surface_bright: rgb(palette::NEUTRAL_24),
			surface_container: rgb(palette::NEUTRAL_12),
			surface_container_high: rgb(palette::NEUTRAL_17),
			surface_container_highest: rgb(palette::NEUTRAL_22),
			surface_container_low: rgb(palette::NEUTRAL_10),
			surface_container_lowest: rgb(palette::NEUTRAL_4),
			surface_dim: rgb(palette::NEUTRAL_6),
			primary_fixed: rgb(palette::PRIMARY_90),
			primary_fixed_dim: rgb(palette::PRIMARY_80),
			on_primary_fixed: rgb(palette::PRIMARY_10),
			on_primary_fixed_variant: rgb(palette::PRIMARY_30),
			secondary_fixed: rgb(palette::SECONDARY_90),
			secondary_fixed_dim: rgb(palette::SECONDARY_80),
			on_secondary_fixed: rgb(palette::SECONDARY_10),
			on_secondary_fixed_variant: rgb(palette::SECONDARY_30),
			tertiary_fixed: rgb(palette::TERTIARY_90),
			tertiary_fixed_dim: rgb(palette::TERTIARY_80),
			on_tertiary_fixed: rgb(palette::TERTIARY_10),
			on_tertiary_fixed_variant: rgb(palette::TERTIARY_30),
		}
	}

	/// Material's baseline light scheme for expressive themes, Compose's
	/// `expressiveLightColorScheme()`: the baseline light scheme with the content on containers in
	/// tone 30 of their palettes rather than tone 10.
	#[must_use]
	pub fn expressive_light() -> Self {
		Self {
			on_primary_container: rgb(palette::PRIMARY_30),
			on_secondary_container: rgb(palette::SECONDARY_30),
			on_tertiary_container: rgb(palette::TERTIARY_30),
			on_error_container: rgb(palette::ERROR_30),
			..Self::light()
		}
	}

	/// The light scheme of the system's `palette`, whose roles are tones of its palettes as Compose
	/// gives them on Android 12 and 13, on every version of Android. Its error roles are those of
	/// [`ColorScheme::light`].
	#[must_use]
	pub fn dynamic_light(palette: &SystemPalette) -> Self {
		dynamic::light(dynamic::system_palettes(palette))
	}

	/// The dark scheme of the system's `palette`, whose roles are tones of its palettes as Compose
	/// gives them on Android 12 and 13, on every version of Android. Its error roles are those of
	/// [`ColorScheme::dark`].
	#[must_use]
	pub fn dynamic_dark(palette: &SystemPalette) -> Self {
		dynamic::dark(dynamic::system_palettes(palette))
	}

	/// The scheme of `appearance` that Material derives from the `seed` color: tonal palettes of
	/// the seed's CAM16 hue and chroma, as Android 12 derives the system's palette from a wallpaper,
	/// whose tones give the roles that [`ColorScheme::dynamic_light`] and
	/// [`ColorScheme::dynamic_dark`] give the system's.
	#[must_use]
	pub fn from_seed(seed: Rgba, appearance: WindowAppearance) -> Self {
		let palettes = dynamic::seed_palettes(seed);
		match appearance {
			WindowAppearance::Light | WindowAppearance::VibrantLight => dynamic::light(palettes),
			WindowAppearance::Dark | WindowAppearance::VibrantDark => dynamic::dark(palettes),
		}
	}
}

#[cfg(test)]
mod tests {
	use gpui::rgb;

	use super::ColorScheme;

	#[test]
	fn the_baseline_schemes_are_material_s_purple() {
		let light = ColorScheme::light();
		let dark = ColorScheme::dark();
		let expressive = ColorScheme::expressive_light();

		assert_eq!(
			[
				light.primary,
				light.surface_tint,
				light.surface,
				light.outline
			],
			[
				rgb(0x67_50a4),
				rgb(0x67_50a4),
				rgb(0xfe_f7ff),
				rgb(0x79_747e)
			]
		);
		assert_eq!([dark.primary, dark.surface_tint, dark.surface], [
			rgb(0xd0_bcff),
			rgb(0xd0_bcff),
			rgb(0x14_1218)
		]);
		assert_eq!(expressive.on_primary_container, rgb(0x4f_378b));
	}
}
