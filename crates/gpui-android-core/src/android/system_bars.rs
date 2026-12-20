use gpui_android_wire::{self as wire, BatchWriter, NodeId};

use crate::WindowAppearance;
use crate::android::Base;

/// The shade of a system bar's icons, which an app matches to what it draws under the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SystemBarIcons {
	/// The icons that show on a surface of the window's
	/// [`appearance`](crate::Window::appearance): dark icons while it is light and light icons
	/// while it is dark, which change as it does.
	#[default]
	Auto,
	/// Dark icons, for a light surface: Android's light bar appearance.
	Dark,
	/// Light icons, for a dark surface.
	Light,
}

/// The icons of both system bars, which
/// [`WindowExt::set_system_bars_style`](crate::android::WindowExt::set_system_bars_style) gives
/// them at once. By default each bar has [`SystemBarIcons::Auto`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct SystemBarsStyle {
	pub status: SystemBarIcons,
	pub navigation: SystemBarIcons,
}

impl SystemBarsStyle {
	/// Both bars with `icons`.
	#[must_use]
	pub const fn new(icons: SystemBarIcons) -> Self {
		Self {
			status: icons,
			navigation: icons,
		}
	}

	/// Gives the status bar `icons`.
	#[must_use]
	pub const fn with_status(self, icons: SystemBarIcons) -> Self {
		Self {
			status: icons,
			..self
		}
	}

	/// Gives the navigation bar `icons`.
	#[must_use]
	pub const fn with_navigation(self, icons: SystemBarIcons) -> Self {
		Self {
			navigation: icons,
			..self
		}
	}
}

/// The icons of the system bars: those that the app gave a bar, or those that show on a surface of
/// the window's appearance.
#[derive(Debug, Default)]
pub(crate) struct SystemBars {
	style: SystemBarsStyle,
	/// The icons that the host was last sent.
	sent: Option<Icons>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Icons {
	status: wire::SystemBarIcons,
	navigation: wire::SystemBarIcons,
}

impl SystemBars {
	pub(crate) fn set_style(&mut self, style: SystemBarsStyle) {
		self.style = style;
	}

	pub(crate) fn set_status(&mut self, icons: SystemBarIcons) {
		self.style.status = icons;
	}

	pub(crate) fn set_navigation(&mut self, icons: SystemBarIcons) {
		self.style.navigation = icons;
	}

	/// Whether the bars' icons in a window of `appearance` are not those that the host was last
	/// sent.
	pub(crate) fn changed(&self, appearance: WindowAppearance) -> bool {
		self.sent != Some(self.icons(appearance))
	}

	/// Sends the bars' icons in a window of `appearance` to the host in a batch that takes it from
	/// `base`, where the window's root is `root`: when they changed, and when the host has just
	/// attached, as its Activity's bars have their theme's icons.
	pub(crate) fn write(
		&mut self, writer: &mut BatchWriter, root: NodeId, base: Base, appearance: WindowAppearance,
	) {
		let icons = self.icons(appearance);
		if base == Base::Nothing || self.sent != Some(icons) {
			writer.set_system_bar_icons(root, Some(icons.status), Some(icons.navigation));
			self.sent = Some(icons);
		}
	}

	fn icons(&self, appearance: WindowAppearance) -> Icons {
		let contrasting = match appearance {
			WindowAppearance::Light | WindowAppearance::VibrantLight => wire::SystemBarIcons::Dark,
			WindowAppearance::Dark | WindowAppearance::VibrantDark => wire::SystemBarIcons::Light,
		};
		let resolve = |icons| match icons {
			SystemBarIcons::Auto => contrasting,
			SystemBarIcons::Dark => wire::SystemBarIcons::Dark,
			SystemBarIcons::Light => wire::SystemBarIcons::Light,
		};
		Icons {
			status: resolve(self.style.status),
			navigation: resolve(self.style.navigation),
		}
	}
}
