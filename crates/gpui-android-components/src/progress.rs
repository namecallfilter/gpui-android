//! What Material's progress indicators share: the progress they show and what they tell
//! accessibility services.

use gpui::SharedString;
use gpui::android::{Accessibility, Role};

/// `progress` as an indicator shows it: one under 0 as 0, one over 1 as 1, and one that is not a
/// number as 0.
pub(crate) fn shown(progress: f32) -> f32 {
	if progress.is_nan() {
		0.
	} else {
		progress.clamp(0., 1.)
	}
}

/// `accessibility` telling services of a progress indicator with `label`, and with `progress`,
/// from 0 to 1, if it is determinate.
pub(crate) fn told(
	accessibility: Accessibility, label: SharedString, progress: Option<f32>,
) -> Accessibility {
	let accessibility = accessibility.role(Role::ProgressIndicator).label(label);
	match progress {
		Some(progress) => accessibility.range(0.0..=1.0, progress),
		None => accessibility,
	}
}
