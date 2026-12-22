//! The dialog that Android shows a prompt in. The host registers the method here itself.

use serde::Serialize;

use crate::android::HostMethod;

/// Asks the user in a dialog of Android's over the Activity that shows a window, which is shown
/// again in the next one that shows it until the user answers.
#[derive(Serialize)]
pub(crate) struct ShowPrompt<'a> {
	/// The name of the window, or `None` for the one without a name.
	pub(crate) window: Option<&'a str>,
	/// Whether the dialog has Android's alert icon.
	pub(crate) warns: bool,
	pub(crate) message: &'a str,
	pub(crate) detail: Option<&'a str>,
	/// The labels of the buttons.
	pub(crate) answers: Vec<&'a str>,
	/// The button that back and a touch outside the dialog stand for, without which they leave the
	/// dialog as it is.
	pub(crate) cancel: Option<usize>,
}

impl HostMethod for ShowPrompt<'_> {
	/// The index of the button, or `None` if the user dismissed a dialog that has none.
	type Output = Option<usize>;

	const NAME: &'static str = "gpui.show_prompt";
}
