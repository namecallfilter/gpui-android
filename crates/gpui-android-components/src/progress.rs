//! What Material's progress indicators share: the progress they show, their colors and what they
//! tell accessibility services.

use gpui::android::{Accessibility, Role};
use gpui::{Hsla, Rgba, SharedString};

use crate::ColorScheme;

/// The colors of a progress indicator: its indicator's and its track's.
#[derive(Clone, Copy)]
pub(crate) struct Colors {
	pub(crate) indicator: Rgba,
	pub(crate) track: Rgba,
}

/// The colors that the app gives a progress indicator in place of the theme's.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ChosenColors {
	pub(crate) indicator: Option<Hsla>,
	pub(crate) track: Option<Hsla>,
}

impl ChosenColors {
	/// The indicator's colors: those that the app chose, and for the rest the theme's in `scheme`,
	/// as Compose's `ProgressIndicatorDefaults` are.
	pub(crate) fn in_scheme(self, scheme: &ColorScheme) -> Colors {
		Colors {
			indicator: self.indicator.map_or(scheme.primary, Rgba::from),
			track: self.track.map_or(scheme.secondary_container, Rgba::from),
		}
	}
}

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
