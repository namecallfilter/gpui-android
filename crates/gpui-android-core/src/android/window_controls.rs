//! What the app asks of the window of the Activity that shows it. The host registers the methods here
//! itself, keeps what each was last called with and gives it to each Activity that shows the app.

use serde::Serialize;

use crate::android::HostMethod;

/// A way to hold the screen that an app locks it to, with
/// [`AppExt::set_screen_orientation`](super::AppExt::set_screen_orientation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ScreenOrientation {
	/// Upright, and never upside down.
	Portrait,
	/// On either of its long sides, as the user holds it, unless the user locked the screen's
	/// rotation, which leaves it one of them.
	Landscape,
}

/// Hides the system bars, or shows them.
#[derive(Debug, Serialize)]
pub(crate) struct SetFullscreen {
	pub(crate) fullscreen: bool,
}

impl HostMethod for SetFullscreen {
	type Output = ();

	const NAME: &'static str = "gpui.set_fullscreen";
}

/// Keeps the screen on, or lets it turn off.
#[derive(Serialize)]
pub(super) struct SetKeepScreenOn {
	pub(super) keep_on: bool,
}

impl HostMethod for SetKeepScreenOn {
	type Output = ();

	const NAME: &'static str = "gpui.set_keep_screen_on";
}

/// Locks the screen to an orientation, or to none.
#[derive(Serialize)]
pub(super) struct SetScreenOrientation {
	pub(super) orientation: Option<ScreenOrientation>,
}

impl HostMethod for SetScreenOrientation {
	type Output = ();

	const NAME: &'static str = "gpui.set_screen_orientation";
}
