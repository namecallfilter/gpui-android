use gpui_android_wire::{BatchWriter, NodeId, SystemBarIcons};

use crate::WindowAppearance;
use crate::android::Base;

/// The icons of the system bars: those that the app gave a bar, or those that show on a surface of
/// the window's appearance.
#[derive(Debug, Default)]
pub(crate) struct SystemBars {
	status: Option<SystemBarIcons>,
	navigation: Option<SystemBarIcons>,
	/// The icons that the host was last sent.
	sent: Option<Icons>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Icons {
	status: SystemBarIcons,
	navigation: SystemBarIcons,
}

impl SystemBars {
	pub(crate) fn set_status(&mut self, icons: SystemBarIcons) {
		self.status = Some(icons);
	}

	pub(crate) fn set_navigation(&mut self, icons: SystemBarIcons) {
		self.navigation = Some(icons);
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
			WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
			WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
		};
		Icons {
			status: self.status.unwrap_or(contrasting),
			navigation: self.navigation.unwrap_or(contrasting),
		}
	}
}
