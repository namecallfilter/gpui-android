use crate::Rgba;

/// The system's color palette, from Android 12 on: the tonal palettes that Android makes from the
/// wallpaper or from the colors the user picked, which `android.R.color.system_accent1_0` and the
/// rest name. Which of their colors stands for what is the app's to decide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemPalette {
	/// The first accent palette, Android's `system_accent1_*`.
	pub accent1: TonalPalette,
	/// The second accent palette, Android's `system_accent2_*`.
	pub accent2: TonalPalette,
	/// The third accent palette, Android's `system_accent3_*`.
	pub accent3: TonalPalette,
	/// The first neutral palette, Android's `system_neutral1_*`.
	pub neutral1: TonalPalette,
	/// The second neutral palette, Android's `system_neutral2_*`.
	pub neutral2: TonalPalette,
	/// The error palette, Android's `system_error_*`, which Android has from Android 15 on.
	pub error: Option<TonalPalette>,
}

impl SystemPalette {
	/// The palettes whose colors the host gives as Android's `0xAARRGGBB` colors, each palette's
	/// at [`TonalPalette::SHADES`] in turn, in the order of the fields.
	///
	/// # Panics
	///
	/// Panics if `colors` is not the colors of five palettes or six.
	#[cfg(any(target_os = "android", test))]
	pub(crate) fn from_argb(colors: &[i32]) -> Self {
		let (palettes, []) = colors.as_chunks() else {
			panic!(
				"the host gives every shade of each palette, not {} colors",
				colors.len()
			);
		};
		let [accent1, accent2, accent3, neutral1, neutral2, error @ ..] = palettes else {
			panic!(
				"the host gives five palettes or six, not {}",
				palettes.len()
			);
		};
		assert!(
			error.len() <= 1,
			"the host gives five palettes or six, not {}",
			palettes.len()
		);
		Self {
			accent1: TonalPalette::from_argb(accent1),
			accent2: TonalPalette::from_argb(accent2),
			accent3: TonalPalette::from_argb(accent3),
			neutral1: TonalPalette::from_argb(neutral1),
			neutral2: TonalPalette::from_argb(neutral2),
			error: error.first().map(TonalPalette::from_argb),
		}
	}
}

/// The colors of one of the system's tonal palettes, at each of the shades that Android names them
/// by, from the lightest to the darkest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TonalPalette {
	/// The color at each of [`TonalPalette::SHADES`], in that order.
	pub shades: [Rgba; 13],
}

impl TonalPalette {
	/// The shades that Android names a palette's colors by, as the 500 in `system_accent1_500`,
	/// from 0, which is the lightest, to 1000, which is the darkest.
	pub const SHADES: [u16; 13] = [0, 10, 50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000];

	/// The color at `shade`, if it is one of [`TonalPalette::SHADES`].
	#[must_use]
	pub fn shade(&self, shade: u16) -> Option<Rgba> {
		let index = Self::SHADES.iter().position(|&named| named == shade)?;
		Some(self.shades[index])
	}

	#[cfg(any(target_os = "android", test))]
	fn from_argb(colors: &[i32; 13]) -> Self {
		use crate::rgba;

		Self {
			shades: colors.map(|argb| rgba(argb.cast_unsigned().rotate_left(8))),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::rgba;

	/// The colors of `palettes` palettes, each shade of each a color of its own.
	fn colors(palettes: i32) -> Vec<i32> {
		(0..palettes * 13)
			.map(|color| color | 0xff00_0000_u32.cast_signed())
			.collect()
	}

	#[test]
	fn each_palette_takes_its_shades_from_the_lightest_on() {
		let palette = SystemPalette::from_argb(&colors(5));

		assert_eq!(palette.accent1.shade(0), Some(rgba(0x0000_00ff)));
		assert_eq!(palette.accent1.shade(1000), Some(rgba(0x0000_0cff)));
		assert_eq!(palette.accent2.shade(0), Some(rgba(0x0000_0dff)));
		assert_eq!(palette.neutral2.shade(500), Some(rgba(0x0000_3bff)));
		assert_eq!(palette.error, None);
	}

	#[test]
	fn a_sixth_palette_is_the_error_palette() {
		let palette = SystemPalette::from_argb(&colors(6));

		assert_eq!(
			palette.error.and_then(|error| error.shade(10)),
			Some(rgba(0x0000_42ff))
		);
	}

	#[test]
	fn android_colors_are_alpha_first() {
		let palette = SystemPalette::from_argb(&[0x8011_2233_u32.cast_signed(); 65]);

		assert_eq!(palette.accent3.shade(50), Some(rgba(0x1122_3380)));
	}

	#[test]
	fn a_shade_that_android_does_not_name_has_no_color() {
		let palette = SystemPalette::from_argb(&colors(5));

		assert_eq!(palette.accent1.shade(150), None);
	}

	#[test]
	#[should_panic(expected = "five palettes or six, not 7")]
	fn a_seventh_palette_is_a_host_bug() {
		SystemPalette::from_argb(&colors(7));
	}

	#[test]
	#[should_panic(expected = "every shade of each palette, not 66 colors")]
	fn a_palette_short_of_shades_is_a_host_bug() {
		let mut colors = colors(5);
		colors.push(0);
		SystemPalette::from_argb(&colors);
	}
}
