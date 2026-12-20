//! What the app tells Android of the media it plays, and what Android asks it to do with them. The
//! host registers the method and the stream here itself.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::android::{HostMethod, HostStream};
use crate::{ImageSource, SharedString};

/// What the app plays, as it tells Android with
/// [`AppExt::set_media_session`](super::AppExt::set_media_session).
///
/// The host's `GpuiHost.customizeMediaSession` sets up Android's session further, such as with
/// the Activity that a tap on its notification opens, once the host has made it.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gpui::android::{MediaSession, PlaybackState};
///
/// let session = MediaSession::new("Lullaby", "Ada")
/// 	.with_duration(Duration::from_secs(180))
/// 	.with_state(PlaybackState::Playing);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct MediaSession {
	pub title: SharedString,
	pub artist: SharedString,
	/// The image that Android shows with the media, as in its media controls and on the lock
	/// screen, or `None` for none.
	///
	/// The host loads it as it loads an [`img`](crate::img)'s, from a URI, a path or the app's
	/// memory, at about the size that Android shows it, and loads it again only once the app gives
	/// another image. Android shows none while it loads, and none for an embedded resource.
	#[serde(skip)]
	pub artwork: Option<ImageSource>,
	/// How long the media is, or `None` if that is not known or it has no end, as a live stream has
	/// none. The user can seek only in media whose duration is given.
	pub duration: Option<Duration>,
	pub state: PlaybackState,
	/// Where the media is now. Android moves it on at `speed` while the media plays, so the app
	/// tells of it again only when it is elsewhere, as after a seek.
	pub position: Duration,
	/// How fast the media plays while it does, where 1 is its own speed.
	pub speed: f32,
	/// Whether the app takes a [`MediaAction::SkipToNext`].
	pub has_next: bool,
	/// Whether the app takes a [`MediaAction::SkipToPrevious`].
	pub has_previous: bool,
}

impl MediaSession {
	/// Media of `title` by `artist`, which is otherwise as [`MediaSession::default`] has it.
	#[must_use]
	pub fn new(title: impl Into<SharedString>, artist: impl Into<SharedString>) -> Self {
		Self {
			title: title.into(),
			artist: artist.into(),
			..Self::default()
		}
	}

	/// Has Android show `artwork` with the media.
	#[must_use]
	pub fn with_artwork(self, artwork: impl Into<ImageSource>) -> Self {
		Self {
			artwork: Some(artwork.into()),
			..self
		}
	}

	/// Tells how long the media is, or with `None` that it is not known or the media has no end.
	#[must_use]
	pub fn with_duration(self, duration: impl Into<Option<Duration>>) -> Self {
		Self {
			duration: duration.into(),
			..self
		}
	}

	/// Tells whether the media plays, is paused or buffers.
	#[must_use]
	pub fn with_state(self, state: PlaybackState) -> Self {
		Self { state, ..self }
	}

	/// Tells where the media is now.
	#[must_use]
	pub fn with_position(self, position: Duration) -> Self {
		Self { position, ..self }
	}

	/// Tells how fast the media plays while it does, where 1 is its own speed.
	#[must_use]
	pub fn with_speed(self, speed: f32) -> Self {
		Self { speed, ..self }
	}

	/// Tells whether the app takes a [`MediaAction::SkipToNext`].
	#[must_use]
	pub fn with_next(self, has_next: bool) -> Self {
		Self { has_next, ..self }
	}

	/// Tells whether the app takes a [`MediaAction::SkipToPrevious`].
	#[must_use]
	pub fn with_previous(self, has_previous: bool) -> Self {
		Self {
			has_previous,
			..self
		}
	}
}

impl Default for MediaSession {
	/// Media with no title that is paused at its start, and plays at its own speed.
	fn default() -> Self {
		Self {
			title: SharedString::default(),
			artist: SharedString::default(),
			artwork: None,
			duration: None,
			state: PlaybackState::Paused,
			position: Duration::ZERO,
			speed: 1.,
			has_next: false,
			has_previous: false,
		}
	}
}

/// Whether the media of a [`MediaSession`] plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
	Playing,
	Paused,
	/// The media plays once enough of it is loaded.
	Buffering,
}

/// What the user asks of the media that the app plays, outside of the app's own views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MediaAction {
	Play,
	Pause,
	Stop,
	SkipToNext,
	SkipToPrevious,
	/// Go on from this position.
	SeekTo(Duration),
}

#[derive(Serialize)]
pub(super) struct SetMediaSession<'a> {
	pub(super) session: Option<&'a MediaSession>,
	/// The URI that the host loads the session's artwork from, if it has artwork there is a URI
	/// of.
	pub(super) artwork: Option<&'a str>,
}

impl HostMethod for SetMediaSession<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.set_media_session";
}

#[derive(Serialize)]
pub(super) struct MediaActions;

impl HostStream for MediaActions {
	type Item = MediaAction;

	const NAME: &'static str = "gpui.media_actions";
}
