// Adapted from gpui 0.3.0, `src/platform/platform_info.rs`.

/// The host operating system and the kind of application delivering the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlatformInfo {
	/// The operating system whose input conventions the application follows.
	pub os: OperatingSystem,
	/// How the application is delivered, independently of its host OS.
	pub target: PlatformTarget,
}

/// The host operating system, including when the application runs in a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OperatingSystem {
	/// Apple's desktop operating system.
	Mac,
	/// Microsoft Windows.
	Windows,
	/// Linux, including browser hosts running `ChromeOS`.
	Linux,
	/// FreeBSD.
	FreeBsd,
	/// iOS and iPadOS.
	Ios,
	/// Android.
	Android,
	/// The backend could not identify the host operating system.
	Unknown,
}

/// The kind of application delivering the UI, independently of its host OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlatformTarget {
	/// A native application, including headless execution.
	Native,
	/// An application running in a browser.
	Web,
}

impl PlatformInfo {
	/// Whether the host operating system is macOS.
	#[must_use]
	pub fn is_mac(self) -> bool {
		self.os == OperatingSystem::Mac
	}
}
