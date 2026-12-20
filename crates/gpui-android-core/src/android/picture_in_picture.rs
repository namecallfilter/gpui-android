//! What the app asks of Android's picture-in-picture. The host registers the methods and the stream
//! here itself.

use serde::Serialize;

use crate::android::{HostMethod, HostStream};
use crate::{Bounds, Pixels};

/// How Android shows the app in picture-in-picture, as
/// [`AppExt::enter_picture_in_picture`](super::AppExt::enter_picture_in_picture) and
/// [`AppExt::set_picture_in_picture_on_leave`](super::AppExt::set_picture_in_picture_on_leave) ask
/// it to. An aspect ratio alone is one with no source rect hint.
///
/// The host's `GpuiHost.customizePictureInPicture` sets up Android's parameters further, such as
/// with actions or a title, before the host gives them to the Activity.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct PictureInPicture {
	/// How many times as wide as it is high the small window is, or as near to that as Android
	/// allows, from 1:2.39 to 2.39:1.
	pub aspect_ratio: f32,
	/// Where the video is in the window, as
	/// [`MeasuredElement::on_layout_in_window`](super::MeasuredElement::on_layout_in_window)
	/// tells an element. Android then animates that part of the window into picture-in-picture
	/// and, from Android 12 on, back out of it, rather than the whole window. Its aspect ratio is
	/// best the same as `aspect_ratio`.
	///
	/// In an Activity that shows several of the app's windows, it is in the window whose view
	/// the host attached last. The part of it outside that view is left out. Android keeps the
	/// last hint that the Activity was given, so one that is `None`, wholly outside the view, or
	/// given while the app is in picture-in-picture leaves it as it was.
	pub source_rect_hint: Option<Bounds<Pixels>>,
}

impl PictureInPicture {
	/// Picture-in-picture of `aspect_ratio` with no source rect hint.
	#[must_use]
	pub const fn new(aspect_ratio: f32) -> Self {
		Self {
			aspect_ratio,
			source_rect_hint: None,
		}
	}

	/// Animates the video at `hint` in the window, as [`source_rect_hint`](Self::source_rect_hint)
	/// says, or the whole window with `None`.
	#[must_use]
	pub fn with_source_rect_hint(self, hint: impl Into<Option<Bounds<Pixels>>>) -> Self {
		Self {
			source_rect_hint: hint.into(),
			..self
		}
	}
}

impl From<f32> for PictureInPicture {
	fn from(aspect_ratio: f32) -> Self {
		Self::new(aspect_ratio)
	}
}

#[derive(Serialize)]
pub(super) struct EnterPictureInPicture {
	pub(super) picture: PictureInPicture,
}

impl HostMethod for EnterPictureInPicture {
	type Output = bool;

	const NAME: &'static str = "gpui.enter_picture_in_picture";
}

#[derive(Serialize)]
pub(super) struct SetPictureInPictureOnLeave {
	pub(super) picture: Option<PictureInPicture>,
}

impl HostMethod for SetPictureInPictureOnLeave {
	type Output = ();

	const NAME: &'static str = "gpui.set_picture_in_picture_on_leave";
}

#[derive(Serialize)]
pub(super) struct PictureInPictureChanges;

impl HostStream for PictureInPictureChanges {
	type Item = bool;

	const NAME: &'static str = "gpui.picture_in_picture_changes";
}
