use gpui::android::{Accessibility, AccessibleElement};
use gpui::prelude::*;
use gpui::{Div, FontWeight, Pixels, Rgba, SharedString, Svg, Window, WindowAppearance, div, rgb};

/// Someone the user talks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
	pub name: &'static str,
	pub tone: Tone,
}

impl Person {
	/// The name that mentions use, the first word of the person's name.
	#[must_use]
	pub fn first_name(&self) -> &'static str {
		self.name.split(' ').next().unwrap_or(self.name)
	}

	fn initials(&self) -> SharedString {
		self.name
			.split(' ')
			.filter_map(|word| word.chars().next())
			.take(2)
			.collect::<String>()
			.into()
	}
}

/// The color of an avatar, a container and the content on it, as Material's tonal palettes give
/// them: tone 90 and 10 in light mode, and 30 and 90 in dark mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
	Blue,
	Green,
	Orange,
	Pink,
	Teal,
	Purple,
}

impl Tone {
	/// The container's color and the content's on it, in `window`'s appearance.
	pub fn colors(self, window: &Window) -> (Rgba, Rgba) {
		let (light, on_light, dark) = match self {
			Self::Blue => (0xd8_e2ff, 0x00_1a41, 0x2b_4678),
			Self::Green => (0xc4_eed0, 0x00_210f, 0x1f_5132),
			Self::Orange => (0xff_dcc2, 0x2e_1500, 0x6a_3b12),
			Self::Pink => (0xff_d9e2, 0x3e_001d, 0x7b_2949),
			Self::Teal => (0xb9_ecea, 0x00_2020, 0x1e_4e4d),
			Self::Purple => (0xea_ddff, 0x21_005d, 0x4f_378b),
		};
		match window.appearance() {
			WindowAppearance::Light | WindowAppearance::VibrantLight => (rgb(light), rgb(on_light)),
			WindowAppearance::Dark | WindowAppearance::VibrantDark => (rgb(dark), rgb(light)),
		}
	}
}

/// A round avatar `size` across, of `person`'s initials on their tone.
pub fn avatar(person: &Person, size: Pixels, window: &Window) -> Div {
	circle(person.tone, size, window).child(person.initials())
}

/// A round avatar `size` across, of `icon` on `tone`, for a group.
pub fn group_avatar(icon: Svg, tone: Tone, size: Pixels, window: &Window) -> Div {
	let (_, on) = tone.colors(window);
	circle(tone, size, window).child(icon.size(size * 0.55).text_color(on))
}

fn circle(tone: Tone, size: Pixels, window: &Window) -> Div {
	let (container, on) = tone.colors(window);
	div()
		.accessibility(Accessibility::hidden)
		.flex()
		.flex_none()
		.items_center()
		.justify_center()
		.size(size)
		.rounded_full()
		.bg(container)
		.text_color(on)
		.text_size(size * 0.4)
		.font_weight(FontWeight::MEDIUM)
}
