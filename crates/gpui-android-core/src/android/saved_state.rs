//! What the app keeps for the process that Android starts again after it killed the app's process in
//! the background. The host has these methods in `SavedState.kt`.

use serde::Serialize;

use crate::android::HostMethod;

/// Keeps `state` for the app to get back with [`RestoredState`] should Android kill its process while
/// the app is in the background and the user then go back to it, in place of what the app kept
/// before, or keeps nothing with `None`.
///
/// Android asks for the state as the Activity that shows the app stops, before the app hears of the
/// stop, so an app keeps its state as it changes. Android keeps it with the Activity's task until the
/// user closes the task or the device restarts, in its own memory along with the states of the other
/// apps the user has open. So a state is small, a few kilobytes at most: what the user would miss,
/// such as a draft or where they were. A state that is too large for Android to take crashes the app
/// as its Activity stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SaveState<'a> {
	pub state: Option<&'a str>,
}

impl HostMethod for SaveState<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.save_state";
}

/// Returns the state that the app kept with [`SaveState`] in the process that Android killed before
/// it started this one for the user to go back to the app, or `None` if this process started
/// otherwise, as when the user opened the app anew.
///
/// It returns once the first Activity of this process that shows the app is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RestoredState;

impl HostMethod for RestoredState {
	type Output = Option<String>;

	const NAME: &'static str = "gpui.restored_state";
}
