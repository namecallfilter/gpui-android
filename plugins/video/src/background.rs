use std::fmt::{self, Debug, Formatter};
use std::time::Duration;

use gpui::android::{AppExt, HostCall, HostItems, HostMethod, HostStream};
use gpui::{App, Global};
use serde::{Deserialize, Serialize, Serializer};

use crate::Player;

/// Artwork shown in Android's media controls, such as the media notification and the lock screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Artwork<'a> {
	/// A URI that Media3 loads the image from, such as `https:`, `content:`, `file:`, or `asset:`.
	Uri(&'a str),
	/// Encoded image bytes, such as PNG or JPEG, that Media3 decodes directly.
	Bytes(&'a [u8]),
}

impl Debug for Artwork<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Uri(_) => f.debug_tuple("Uri").field(&"[redacted]").finish(),
			Self::Bytes(bytes) => write!(f, "Bytes({} bytes)", bytes.len()),
		}
	}
}

impl Serialize for Artwork<'_> {
	fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		#[derive(Serialize)]
		#[serde(rename_all = "snake_case")]
		enum Wire<'a> {
			Uri(&'a str),
			Bytes(String),
		}
		match self {
			Self::Uri(uri) => Wire::Uri(uri).serialize(serializer),
			Self::Bytes(bytes) => Wire::Bytes(encode_base64(bytes)).serialize(serializer),
		}
	}
}

/// What Android's media controls, such as its media notification and the lock screen, show of a
/// player or [`BackgroundSession`] that plays on in the background.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Background<'a> {
	/// The title of what plays.
	pub title: &'a str,
	/// Who made what plays, which Android shows under the title.
	pub artist: &'a str,
	/// The artwork shown with the media, or `None` for none.
	pub artwork: Option<Artwork<'a>>,
}

impl<'a> Background<'a> {
	/// Metadata with `title`, `artist`, and no artwork.
	#[must_use]
	pub const fn new(title: &'a str, artist: &'a str) -> Self {
		Self {
			title,
			artist,
			artwork: None,
		}
	}
}

/// How a [`BackgroundSession`] handles playback commands from Android's media controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandHandling {
	/// Media3 forwards play, pause, stop, and seek commands straight to the attached [`Player`].
	/// Skip commands enabled via [`SessionNavigation`] are still delivered to the session's command
	/// stream, and so are seeks to a position while the session has a [`SessionTimeline`].
	#[default]
	Direct,
	/// Media3 delivers play, pause, stop, seek, and skip commands to the session's
	/// [`SessionCommand`] stream instead of mutating the attached [`Player`] directly.
	Intercept,
}

/// Which skip controls a [`BackgroundSession`] offers in Android's media controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
pub struct SessionNavigation {
	/// Whether the media controls offer a next-item button ([`SessionCommand::SkipToNext`]).
	pub has_next: bool,
	/// Whether the media controls offer a previous-item button
	/// ([`SessionCommand::SkipToPrevious`]).
	pub has_previous: bool,
}

/// How a [`BackgroundSession`] is opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
pub struct BackgroundSessionOptions<'a> {
	/// What Android's media controls show of what plays.
	pub metadata: Background<'a>,
	/// The player that the session starts attached to, or `None` to start in standby until
	/// [`BackgroundSession::set_player`] attaches one.
	///
	/// The player must have been opened with [`Media::background`](crate::Media::background) set to
	/// `None`.
	#[serde(serialize_with = "serialize_player_id")]
	pub player: Option<Player>,
	/// How commands from Android's media controls are handled.
	pub commands: CommandHandling,
	/// Which skip controls Android's media controls offer.
	pub navigation: SessionNavigation,
}

/// Where the media of a [`BackgroundSession`] is and how it plays, which Android's media controls
/// show in place of what the attached [`Player`] says, as
/// [`BackgroundSession::set_timeline`] sets it.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gpui_android_video::{SessionPlaybackState, SessionTimeline};
///
/// let timeline = SessionTimeline::new(Duration::from_secs(95), SessionPlaybackState::Playing)
/// 	.with_duration(Duration::from_mins(30))
/// 	.with_speed(1.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct SessionTimeline {
	/// Where the media is now. Android moves it on at `speed` while the media plays, so the app
	/// tells of it again only when it is elsewhere, as after a seek.
	pub position: Duration,
	/// How long the media is, or `None` if that is not known or it has no end, as a live stream has
	/// none. The user can seek only in media whose duration is given.
	pub duration: Option<Duration>,
	pub state: SessionPlaybackState,
	/// How fast the media plays while it does, where 1 is its own speed.
	pub speed: f32,
}

impl SessionTimeline {
	/// Media at `position` that is `state`, of no known duration, which plays at its own speed.
	#[must_use]
	pub const fn new(position: Duration, state: SessionPlaybackState) -> Self {
		Self {
			position,
			duration: None,
			state,
			speed: 1.,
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

	/// Tells how fast the media plays while it does, where 1 is its own speed.
	#[must_use]
	pub const fn with_speed(self, speed: f32) -> Self {
		Self { speed, ..self }
	}
}

/// Whether the media of a [`SessionTimeline`] plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SessionPlaybackState {
	Playing,
	Paused,
	/// The media plays once enough of it is loaded.
	Buffering,
	/// The media is stopped, as after [`SessionCommand::Stop`]. The media notification stays until
	/// the user dismisses it, but no longer keeps the service in the foreground.
	Stopped,
}

/// A playback command sent to a [`BackgroundSession`] from Android's media controls, such as the
/// media notification, lock screen, or a headset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "SessionCommandWire")]
#[non_exhaustive]
pub enum SessionCommand {
	Play,
	Pause,
	Stop,
	/// Seek to this position in the media, which is in the session's [`SessionTimeline`] while it
	/// has one.
	SeekTo(Duration),
	SeekBack,
	SeekForward,
	SkipToNext,
	SkipToPrevious,
}

#[derive(Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum SessionCommandWire {
	Play,
	Pause,
	Stop,
	SeekTo { position_millis: u64 },
	SeekBack,
	SeekForward,
	SkipToNext,
	SkipToPrevious,
}

impl From<SessionCommandWire> for SessionCommand {
	fn from(wire: SessionCommandWire) -> Self {
		match wire {
			SessionCommandWire::Play => Self::Play,
			SessionCommandWire::Pause => Self::Pause,
			SessionCommandWire::Stop => Self::Stop,
			SessionCommandWire::SeekTo { position_millis } => {
				Self::SeekTo(Duration::from_millis(position_millis))
			}
			SessionCommandWire::SeekBack => Self::SeekBack,
			SessionCommandWire::SeekForward => Self::SeekForward,
			SessionCommandWire::SkipToNext => Self::SkipToNext,
			SessionCommandWire::SkipToPrevious => Self::SkipToPrevious,
		}
	}
}

/// An app-managed background playback session in `AudioPlaybackService`.
///
/// The session owns a single Media3 `MediaSession` and keeps `AudioPlaybackService` open for as
/// long as the app keeps the [`SessionCommand`] stream that [`BackgroundSession::open`] returned.
/// The app can update metadata and artwork live, intercept playback commands, and hand the session
/// off across [`Player`]s without tearing down the service or creating duplicate `MediaSession`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackgroundSession {
	id: u64,
}

impl BackgroundSession {
	/// Opens a background playback session as `options` say, and returns it with the stream of
	/// commands from Android's media controls, which keeps the session open for as long as the app
	/// keeps the stream.
	pub fn open(
		cx: &mut App, options: &BackgroundSessionOptions<'_>,
	) -> (Self, HostItems<SessionCommand>) {
		let sessions = cx.default_global::<BackgroundSessions>();
		sessions.last += 1;
		let session = Self { id: sessions.last };
		let commands = cx.open_host_stream(&OpenSession {
			session: session.id,
			options,
		});
		(session, commands)
	}

	/// The id that the host knows the session by.
	#[must_use]
	pub fn id(self) -> u64 {
		self.id
	}

	/// Updates the title, artist, and artwork shown in Android's media controls without
	/// interrupting playback or restarting the service.
	pub fn set_metadata(self, cx: &App, metadata: &Background<'_>) -> HostCall<()> {
		cx.call_host(&SetSessionMetadata {
			session: self.id,
			metadata,
		})
	}

	/// Attaches `player` to the session, or detaches the current player into standby when `None`,
	/// keeping the same `MediaSession` and foreground service alive across player swaps.
	///
	/// Fails if `player` is closed or was opened with its own
	/// [`Media::background`](crate::Media::background) session.
	pub fn set_player(self, cx: &App, player: Option<Player>) -> HostCall<()> {
		cx.call_host(&SetSessionPlayer {
			session: self.id,
			player,
		})
	}

	/// Updates whether Android's media controls offer next-item and previous-item buttons.
	pub fn set_navigation(self, cx: &App, navigation: SessionNavigation) -> HostCall<()> {
		cx.call_host(&SetSessionNavigation {
			session: self.id,
			navigation,
		})
	}

	/// Has Android's media controls show `timeline` in place of the position, duration, state, and
	/// speed of the attached player, or with `None` the player's own again, such as for a stream
	/// whose program does not start where its playlist does. The timeline stays across
	/// [`set_player`](Self::set_player) and in standby.
	///
	/// While a timeline is set, the controls seek in it: a seek to a position comes to the
	/// session's command stream as a [`SessionCommand::SeekTo`] even with
	/// [`CommandHandling::Direct`], for the app to move its player. Other commands are handled as
	/// [`BackgroundSessionOptions::commands`] says, and the app tells of the timeline again as they
	/// change what plays.
	///
	/// Fails if `timeline`'s speed is not above 0.
	pub fn set_timeline(self, cx: &App, timeline: Option<SessionTimeline>) -> HostCall<()> {
		cx.call_host(&SetSessionTimeline {
			session: self.id,
			timeline: timeline.map(TimelineMillis::from),
		})
	}
}

#[derive(Default)]
struct BackgroundSessions {
	last: u64,
}

impl Global for BackgroundSessions {}

#[derive(Serialize)]
struct OpenSession<'a> {
	session: u64,
	#[serde(flatten)]
	options: &'a BackgroundSessionOptions<'a>,
}

impl HostStream for OpenSession<'_> {
	type Item = SessionCommand;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.background_session";
}

#[derive(Serialize)]
struct SetSessionMetadata<'a> {
	session: u64,
	metadata: &'a Background<'a>,
}

impl HostMethod for SetSessionMetadata<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.session_set_metadata";
}

#[derive(Serialize)]
struct SetSessionPlayer {
	session: u64,
	#[serde(serialize_with = "serialize_player_id")]
	player: Option<Player>,
}

impl HostMethod for SetSessionPlayer {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.session_set_player";
}

#[derive(Serialize)]
struct SetSessionNavigation {
	session: u64,
	navigation: SessionNavigation,
}

impl HostMethod for SetSessionNavigation {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.session_set_navigation";
}

#[derive(Serialize)]
struct SetSessionTimeline {
	session: u64,
	timeline: Option<TimelineMillis>,
}

impl HostMethod for SetSessionTimeline {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.session_set_timeline";
}

#[derive(Serialize)]
struct TimelineMillis {
	position_millis: u128,
	duration_millis: Option<u128>,
	state: SessionPlaybackState,
	speed: f32,
}

impl From<SessionTimeline> for TimelineMillis {
	fn from(timeline: SessionTimeline) -> Self {
		Self {
			position_millis: timeline.position.as_millis(),
			duration_millis: timeline.duration.as_ref().map(Duration::as_millis),
			state: timeline.state,
			speed: timeline.speed,
		}
	}
}

#[derive(Serialize)]
pub(crate) struct SetPlayerBackground<'a> {
	pub(crate) player: u64,
	pub(crate) background: &'a Background<'a>,
}

impl HostMethod for SetPlayerBackground<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.set_background";
}

#[expect(
	clippy::ref_option,
	reason = "serde's `serialize_with` requires `&Option<T>`"
)]
fn serialize_player_id<S: Serializer>(
	player: &Option<Player>, serializer: S,
) -> Result<S::Ok, S::Error> {
	match player {
		Some(player) => serializer.serialize_u64(player.id()),
		None => serializer.serialize_none(),
	}
}

fn encode_base64(bytes: &[u8]) -> String {
	const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for chunk in bytes.chunks(3) {
		let b0 = usize::from(chunk[0]);
		let b1 = usize::from(chunk.get(1).copied().unwrap_or(0));
		let b2 = usize::from(chunk.get(2).copied().unwrap_or(0));
		let triple = (b0 << 16) | (b1 << 8) | b2;
		out.push(char::from(ALPHABET[(triple >> 18) & 0x3f]));
		out.push(char::from(ALPHABET[(triple >> 12) & 0x3f]));
		out.push(if chunk.len() > 1 {
			char::from(ALPHABET[(triple >> 6) & 0x3f])
		} else {
			'='
		});
		out.push(if chunk.len() > 2 {
			char::from(ALPHABET[triple & 0x3f])
		} else {
			'='
		});
	}
	out
}

#[cfg(test)]
mod tests {
	use super::encode_base64;

	#[test]
	fn base64_matches_rfc_4648_vectors() {
		for (input, expected) in [
			(b"".as_slice(), ""),
			(b"f", "Zg=="),
			(b"fo", "Zm8="),
			(b"foo", "Zm9v"),
			(b"foob", "Zm9vYg=="),
			(b"fooba", "Zm9vYmE="),
			(b"foobar", "Zm9vYmFy"),
			(b"\x89PNG\r\n\x1a\n", "iVBORw0KGgo="),
		] {
			assert_eq!(encode_base64(input), expected, "for {input:?}");
		}
	}
}
