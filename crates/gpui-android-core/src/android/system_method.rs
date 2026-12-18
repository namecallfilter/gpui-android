//! What the app asks of Android itself and takes no answer to. The host registers these methods as the
//! app's own Android code registers its own, with `gpui.` in front of their names.

use serde::Serialize;

use crate::android::HostMethod;

/// Opens `url` in the app that Android has for it.
#[derive(Serialize)]
pub(crate) struct OpenUrl<'a> {
	pub(crate) url: &'a str,
}

impl HostMethod for OpenUrl<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.open_url";
}

#[derive(Serialize)]
pub(super) struct OpenCustomTab<'a> {
	pub(super) url: &'a str,
}

impl HostMethod for OpenCustomTab<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.open_custom_tab";
}

/// Loads the image at `uri` and keeps it.
#[derive(Serialize)]
pub(super) struct PrefetchImage<'a> {
	pub(super) uri: &'a str,
}

impl HostMethod for PrefetchImage<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.prefetch_image";
}

/// How long a toast is shown.
// Each is the constant `LENGTH_` and its name of Android's `Toast`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToastDuration {
	/// About 2 seconds.
	Short = 0,
	/// About 3.5 seconds.
	Long = 1,
}

#[derive(Serialize)]
pub(super) struct ShowToast<'a> {
	pub(super) text: &'a str,
	/// A [`ToastDuration`]'s constant.
	pub(super) duration: i32,
}

impl HostMethod for ShowToast<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.show_toast";
}

/// What the user did, which the device answers with the touch feedback it has for that.
///
/// A version of Android that does not have one of these gives the nearest that it has.
// Each is the constant of its name in Android's `HapticFeedbackConstants`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HapticFeedback {
	/// Pressed and held something, which then did something.
	LongPress = 0,
	/// Pressed a virtual key on the screen.
	VirtualKey = 1,
	/// Pressed a key of a soft keyboard.
	KeyboardPress = 3,
	/// Moved to another hour or minute of a clock.
	ClockTick = 4,
	/// Asked for what can be done with something, as a right click does.
	ContextClick = 6,
	/// Let go of a key of a soft keyboard.
	KeyboardRelease = 7,
	/// Let go of a virtual key.
	VirtualKeyRelease = 8,
	/// Moved a handle of a text selection or the cursor.
	TextHandleMove = 9,
	/// Started a gesture, as on a soft keyboard.
	GestureStart = 12,
	/// Finished a gesture, as on a soft keyboard.
	GestureEnd = 13,
	/// Confirmed or completed something.
	Confirm = 16,
	/// Was refused something, or failed at it.
	Reject = 17,
	/// Turned a switch or a button on.
	ToggleOn = 21,
	/// Turned a switch or a button off.
	ToggleOff = 22,
	/// Moved far enough in a swipe or a similar gesture that letting go does something.
	GestureThresholdActivate = 23,
	/// Moved back in such a gesture, so that letting go does nothing.
	GestureThresholdDeactivate = 24,
	/// Started to drag something.
	DragStart = 25,
	/// Moved from one of a few choices to the next, as on a slider with steps.
	SegmentTick = 26,
	/// Moved from one of many choices to the next, where ticks follow each other fast.
	SegmentFrequentTick = 27,
}

#[derive(Serialize)]
pub(super) struct PerformHapticFeedback {
	/// A [`HapticFeedback`]'s constant.
	pub(super) feedback: i32,
}

impl HostMethod for PerformHapticFeedback {
	type Output = ();

	const NAME: &'static str = "gpui.perform_haptic_feedback";
}
