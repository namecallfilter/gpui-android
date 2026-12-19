//! A video that Media3's `ExoPlayer` plays on the host, shown in Media3 `PlayerView`s.
//!
//! This is a gpui-android plugin, as [`plugins/README.md`](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
//! describes: a Rust crate that an app depends on, and the Android library in the repository's
//! [`plugins/video/android`](https://github.com/namecallfilter/gpui-android/tree/master/plugins/video/android),
//! which the app's Android build depends on and which registers its views, methods and stream as
//! the app's library loads.
//!
//! ```
//! use gpui::android::HostItems;
//! use gpui::{App, Styled, px};
//! use gpui_android_video::{Media, Playback, Player};
//!
//! /// Opens a player of the app's intro, which plays at once, and an element that shows it.
//! fn intro(cx: &mut App) -> (Player, HostItems<Playback>) {
//! 	let (player, playback) = Player::open(cx, &Media {
//! 		playing: true,
//! 		..Media::new("asset:///intro.mp4")
//! 	});
//! 	let _view = player.view().w(px(320.)).h(px(180.));
//! 	(player, playback)
//! }
//! ```
//!
//! A player also plays HLS, live or recorded. [`Playback::live`] says where it is in a live stream,
//! and [`Player::playback`] asks for that again as it plays on. [`Player::video_tracks`] lists a
//! stream's qualities, of which [`Player::select_video`] picks one, and [`Player::metadata`] gives
//! its ID3 tags.
//!
//! A player takes Android's audio focus and pauses as headphones are unplugged, as [`Audio`] says,
//! and [`decoders`] asks which of the phone's decoders play a type of media.
//!
//! # The app's Android code
//!
//! What the crate does not do, the app's Android code does with the hooks that the plugin's
//! Android library has, which it sets before it opens a player, such as in
//! `Application.onCreate`. Each hook of `VideoPlugin` is told of the player's media in a
//! `MediaContext`, with its [`Player::id`], [`Media::tag`] and [`Media::extras`]:
//!
//! - `playerBuilder`, `dataSourceFactory` and `mediaItemBuilder` make the builder of each player,
//!   what it loads its media with, and the builder of the item that it plays, such as with a DRM
//!   configuration or subtitles;
//! - `onCreatePlayer` sets up each `ExoPlayer` before it prepares, and `onCreatePlayerView` each
//!   `PlayerView`;
//! - `VideoPlugin.player` gives the open `ExoPlayer` of a [`Player::id`].
//!
//! `AudioPlaybackService.customizeSession` sets up each media session of a player that plays in
//! the background, and `AudioPlaybackService.mediaNotificationProvider` makes the provider of its
//! media notification.
//!
//! # Playing in the background
//!
//! A player whose [`Media::background`] is set — or a [`BackgroundSession`] that the app manages
//! across players — plays on as the user leaves the app, from the plugin's `AudioPlaybackService`:
//! a foreground service while the player plays, with Media3's media notification of it. An app that
//! opens either declares the service in its `AndroidManifest.xml`, with the permissions of a
//! foreground service that plays media. The plugin's own manifest leaves them out, as Google Play
//! asks each app that has them why.
//!
//! ```xml
//! <manifest xmlns:android="http://schemas.android.com/apk/res/android">
//! 	<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
//! 	<uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />
//! 	<application>
//! 		<service
//! 			android:name="io.github.namecallfilter.gpui.video.AudioPlaybackService"
//! 			android:exported="false"
//! 			android:foregroundServiceType="mediaPlayback">
//! 			<intent-filter>
//! 				<action android:name="androidx.media3.session.MediaSessionService" />
//! 			</intent-filter>
//! 		</service>
//! 	</application>
//! </manifest>
//! ```
//!
//! In an app without it, the stream that [`Player::open`] returns for such a player fails.

use std::fmt::{self, Debug, Formatter};
use std::time::Duration;

use gpui::android::{AppExt, HostCall, HostItems, HostMethod, HostStream, NativeView, native_view};
use gpui::{App, Global};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

mod background;
mod decoder;
mod metadata;
mod tracks;

pub use background::{
	Artwork, Background, BackgroundSession, BackgroundSessionOptions, CommandHandling,
	SessionCommand, SessionNavigation,
};
pub use decoder::{Decoder, decoders};
pub use metadata::{Id3Frame, TimedMetadata};
pub use tracks::{VideoSelection, VideoTrack};

/// The name that the plugin's Android library registers the factory of a player's views as.
pub const NATIVE_VIEW: &str = "io.github.namecallfilter.gpui.video.player";

/// A video that a player plays, and how.
///
/// Its `Debug` output leaves the URI and the extras out, as either can hold a token. Media3 logs the
/// errors of every player itself, and one that a playlist or a `file:` URI causes can quote it. An
/// app that has to keep that out of Android's log sets a logger of its own with Media3's
/// `Log.setLogger`.
#[derive(Clone, Copy, Serialize)]
pub struct Media<'a> {
	/// Where Media3 loads the video from, such as `asset:///intro.mp4` for an asset of the app or
	/// an `https:` URL. One whose path ends in `.m3u8` is an HLS playlist.
	pub uri: &'a str,
	/// Whether the player plays the video from the start again when it ends.
	pub looping: bool,
	/// Whether the player plays the video as soon as it can.
	pub playing: bool,
	/// How the player's sound goes with other apps' and with the phone's outputs.
	pub audio: Audio,
	/// How much of the video the player loads ahead, or `None` for as much as the app's Android
	/// code has its players load, which is Media3's own choice unless the app makes another.
	pub buffering: Option<Buffering>,
	/// The schemes of the event messages, or `emsg` boxes, that hold ID3 tags in the fMP4 segments of
	/// an HLS stream, for [`Player::metadata`] to give with those of
	/// `https://aomedia.org/emsg/ID3` and `https://developer.apple.com/streaming/emsg-id3`, which
	/// need no naming. The ID3 tags of MPEG-TS segments need none either.
	pub id3_emsg_schemes: &'a [&'a str],
	/// What Android's media controls show of the video, for a single player that plays on in the
	/// background as the [crate's documentation](crate#playing-in-the-background) says, or `None`
	/// for one that plays only while Android keeps the app running (or is attached to a
	/// [`BackgroundSession`]).
	///
	/// The buttons of the player's notification, of the lock screen and of headphones control it,
	/// and its [`Playback`] tells the app what they did. [`Player::set_background`] updates its
	/// metadata and artwork live. While no view shows the player, it still decodes the video, which
	/// [`Player::select_video`] with [`VideoSelection::Off`] stops.
	///
	/// For command interception or handing one background session across multiple players without
	/// restarting the service, leave this `None` and use [`BackgroundSession`].
	///
	/// From Android 12 an app starts a foreground service only while the user sees it, so the app
	/// opens such a player then: one that it opens in the background, such as for the next episode
	/// once the last has ended, plays without the service, for as long as Android keeps the app.
	pub background: Option<Background<'a>>,
	/// A name of the app's own for the video, which the app's Android code reads from the
	/// `MediaContext` that the plugin's hooks are given, such as to pick a DRM scheme for it.
	pub tag: Option<&'a str>,
	/// Data of the app's own for its Android code, which reads it from the `MediaContext` that the
	/// plugin's hooks are given, as `org.json` reads it: a JSON object as a `JSONObject`.
	pub extras: Option<&'a Value>,
}

impl<'a> Media<'a> {
	/// The video at `uri`, which a player opens paused, plays once and loads ahead as Media3 does.
	/// It takes the audio focus as it plays, and pauses as the headphones that it plays in go.
	#[must_use]
	pub const fn new(uri: &'a str) -> Self {
		Self {
			uri,
			looping: false,
			playing: false,
			audio: Audio {
				focus: true,
				pause_when_noisy: true,
			},
			buffering: None,
			id3_emsg_schemes: &[],
			background: None,
			tag: None,
			extras: None,
		}
	}
}

impl Debug for Media<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let Self {
			uri: _,
			looping,
			playing,
			audio,
			buffering,
			id3_emsg_schemes,
			background,
			tag,
			extras,
		} = self;
		f.debug_struct("Media")
			.field("uri", &"[redacted]")
			.field("looping", looping)
			.field("playing", playing)
			.field("audio", audio)
			.field("buffering", buffering)
			.field("id3_emsg_schemes", id3_emsg_schemes)
			.field("background", background)
			.field("tag", tag)
			.field("extras", &extras.map(|_| "[redacted]"))
			.finish()
	}
}

/// How a player's sound goes with the sound of other apps and with the phone's outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Audio {
	/// Whether the player takes Android's audio focus as it plays, for which other apps' media and
	/// the app's other players that take it pause, and gives way with it: it pauses as another
	/// takes the focus, and plays quieter or pauses for as long as a notification's sound or a call
	/// needs it. A player of a video without sound, such as one that loops behind the app's screen,
	/// is better without it, as it takes the focus all the same.
	pub focus: bool,
	/// Whether the player pauses as its sound is about to come out of the phone's speaker, as the
	/// headphones that it plays in are unplugged or disconnect.
	pub pause_when_noisy: bool,
}

/// How much of a video a player loads ahead of where it plays.
///
/// Media3 takes a `for_playback` and an `after_rebuffer` of at most `min`, and a `min` of at most
/// `max`. With others the stream that [`Player::open`] returned fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Buffering {
	/// The player loads more once it has less than this.
	#[serde(rename = "min_millis", serialize_with = "as_millis")]
	pub min: Duration,
	/// The player stops loading once it has this.
	#[serde(rename = "max_millis", serialize_with = "as_millis")]
	pub max: Duration,
	/// What the player has to have before it plays, at first and after it is moved.
	#[serde(rename = "for_playback_millis", serialize_with = "as_millis")]
	pub for_playback: Duration,
	/// What the player has to have before it plays on after it ran out.
	#[serde(rename = "after_rebuffer_millis", serialize_with = "as_millis")]
	pub after_rebuffer: Duration,
}

fn as_millis<S: Serializer>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
	serializer.serialize_u128(duration.as_millis())
}

/// What a player does, as it tells the app at each change and as [`Player::playback`] asks it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "PlaybackMillis")]
pub struct Playback {
	/// Whether it plays, or plays once it can, rather than being paused.
	pub playing: bool,
	/// Whether the video moves on now, which it does not while the player is paused, loads what it
	/// plays next or has given its [`Audio::focus`] away for a while, as for a call.
	pub is_playing: bool,
	/// What it does with the video.
	pub state: PlaybackState,
	/// Whether it has played to the end of the video, where it stays until it is moved. Where it
	/// is then may be short of how long the video is.
	pub ended: bool,
	/// Where it is in the video. In a live stream this is from the start of what the stream still
	/// has, which moves on as the stream does.
	pub position: Duration,
	/// Where in the video what it has loaded ends, from where `position` is.
	pub buffered: Duration,
	/// How long the video is, which is not known until the player has read it.
	pub duration: Option<Duration>,
	/// How many times the video's own speed it plays at.
	pub speed: f32,
	/// Where it is in a live stream that says when it was recorded, or `None` in any other video.
	pub live: Option<LivePosition>,
	/// Why it stopped, until [`Player::prepare`] has it try again.
	pub error: Option<PlaybackError>,
}

/// What a player does with its video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
	/// Nothing, as it stopped with an error.
	Idle,
	/// It loads what it needs before it can play.
	Buffering,
	/// It has enough of the video to play.
	Ready,
	/// It has played to the end.
	Ended,
}

/// Where a player is in a live stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LivePosition {
	/// How far it is behind the live edge, by the phone's clock.
	pub offset: Duration,
	/// When the moment at position zero was recorded, as the time since the Unix epoch. Adding
	/// [`Playback::position`] gives when the moment that plays was.
	pub window_start_epoch: Option<Duration>,
}

/// Why a player stopped.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct PlaybackError {
	/// The code of Media3's `PlaybackException`, such as 2004 for `ERROR_CODE_IO_BAD_HTTP_STATUS`.
	pub code: i32,
	/// What failed, for a log: the name of the code, and Media3's and Java's names of what caused
	/// it. It has no part of the media's URI.
	pub message: String,
}

#[derive(Deserialize)]
struct PlaybackMillis {
	playing: bool,
	is_playing: bool,
	state: PlaybackState,
	position_millis: u64,
	buffered_millis: u64,
	duration_millis: Option<u64>,
	speed: f32,
	live: Option<LiveMillis>,
	error: Option<PlaybackError>,
}

#[derive(Deserialize)]
struct LiveMillis {
	offset_millis: u64,
	window_start_epoch_millis: Option<u64>,
}

impl From<PlaybackMillis> for Playback {
	fn from(playback: PlaybackMillis) -> Self {
		Self {
			playing: playback.playing,
			is_playing: playback.is_playing,
			state: playback.state,
			ended: playback.state == PlaybackState::Ended,
			position: Duration::from_millis(playback.position_millis),
			buffered: Duration::from_millis(playback.buffered_millis),
			duration: playback.duration_millis.map(Duration::from_millis),
			speed: playback.speed,
			live: playback.live.map(|live| LivePosition {
				offset: Duration::from_millis(live.offset_millis),
				window_start_epoch: live.window_start_epoch_millis.map(Duration::from_millis),
			}),
			error: playback.error,
		}
	}
}

/// A player on the host, which is open while the [`Playback`] stream that [`Player::open`] returned
/// is: the host makes the player as the stream opens and lets go of it as the stream closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Player {
	id: u64,
}

impl Player {
	/// Opens a player for `media`, and returns it with the stream of playback updates, which
	/// keeps the player open for as long as the app keeps the stream.
	pub fn open(cx: &mut App, media: &Media<'_>) -> (Self, HostItems<Playback>) {
		let players = cx.default_global::<Players>();
		players.last += 1;
		let player = Self { id: players.last };
		let playback = cx.open_host_stream(&Open {
			player: player.id,
			media,
		});
		(player, playback)
	}

	/// The id that the app's Android code knows the player by, in the `MediaContext` that the
	/// plugin's hooks are given, and that it finds the player's `ExoPlayer` by with
	/// `VideoPlugin.player`.
	#[must_use]
	pub fn id(self) -> u64 {
		self.id
	}

	/// An element that shows the player's video, in a Media3 `PlayerView` with no controls. The
	/// views of several elements can show one player: the last to be attached to a window shows
	/// its video. An element given a [`key`](NativeView::key) keeps its `PlayerView` as it moves to
	/// another place in the window.
	#[must_use]
	pub fn view(self) -> NativeView {
		native_view(NATIVE_VIEW).arguments(&Arguments { player: self.id })
	}

	/// Plays the video if `playing`, or pauses it.
	pub fn set_playing(self, cx: &App, playing: bool) -> HostCall<()> {
		cx.call_host(&SetPlaying {
			player: self.id,
			playing,
		})
	}

	/// Moves the player to `position` in the video.
	pub fn seek_to(self, cx: &App, position: Duration) -> HostCall<()> {
		cx.call_host(&SeekTo {
			player: self.id,
			millis: position.as_millis(),
		})
	}

	/// Moves the player to where Media3 starts the video: a little behind the live edge of a live
	/// stream, and the start of any other video.
	pub fn seek_to_live(self, cx: &App) -> HostCall<()> {
		cx.call_host(&SeekToLive { player: self.id })
	}

	/// Has a player that stopped with a [`PlaybackError`] try again from where it is, and does
	/// nothing to another. One that a live stream has left behind, whose code is 1002, first has to
	/// [`seek_to_live`](Self::seek_to_live).
	pub fn prepare(self, cx: &App) -> HostCall<()> {
		cx.call_host(&Prepare { player: self.id })
	}

	/// Asks the player what it does now. The stream that [`open`](Self::open) returned gives a
	/// [`Playback`] only when something changes, and not as the position moves on.
	pub fn playback(self, cx: &App) -> HostCall<Playback> {
		cx.call_host(&CurrentPlayback { player: self.id })
	}

	/// The tracks of the player's video, again at each change of them or of which play, until the
	/// player closes. There are none until the player has read the video.
	pub fn video_tracks(self, cx: &App) -> HostItems<Vec<VideoTrack>> {
		cx.open_host_stream(&VideoTracks { player: self.id })
	}

	/// Has the player play `selection` of its video's tracks, or fails if the video has no such
	/// track that the phone can play.
	///
	/// In an HLS stream another track comes with the next segment that the player loads, after what
	/// it has loaded by then, so playback does not stop. How soon that is depends on how far ahead
	/// the player loads, which [`Media::buffering`] says. Nothing is loaded again, but for the last
	/// segment of a stream without `EXT-X-INDEPENDENT-SEGMENTS`. A track that fails to load is left
	/// to what Media3 picks for a minute. Turning the video off or on again can load what plays next
	/// again, and a stream whose segments have both video and audio still loads the video while it
	/// is off.
	pub fn select_video(self, cx: &App, selection: VideoSelection) -> HostCall<()> {
		cx.call_host(&SelectVideo {
			player: self.id,
			selection,
		})
	}

	/// The ID3 tags of the player's stream, each as the player comes to it, until the player closes.
	/// Every one is given, however fast they come.
	pub fn metadata(self, cx: &App) -> HostItems<TimedMetadata> {
		cx.open_host_stream(&Metadata { player: self.id })
	}

	/// Plays the video at `speed` times its own speed, at its own pitch. Media3 takes a speed above
	/// 0, and fails the call for another.
	pub fn set_speed(self, cx: &App, speed: f32) -> HostCall<()> {
		cx.call_host(&SetSpeed {
			player: self.id,
			speed,
		})
	}

	/// Updates the title, artist, and artwork shown in Android's media controls for a player opened
	/// with [`Media::background`], without interrupting playback or restarting the service. Fails
	/// if the player was opened without `Media::background`.
	pub fn set_background(self, cx: &App, background: &Background<'_>) -> HostCall<()> {
		cx.call_host(&background::SetPlayerBackground {
			player: self.id,
			background,
		})
	}
}

#[derive(Default)]
struct Players {
	last: u64,
}

impl Global for Players {}

#[derive(Serialize)]
struct Arguments {
	player: u64,
}

#[derive(Serialize)]
struct Open<'a> {
	player: u64,
	#[serde(flatten)]
	media: &'a Media<'a>,
}

impl HostStream for Open<'_> {
	type Item = Playback;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.playback";
}

#[derive(Serialize)]
struct SetPlaying {
	player: u64,
	playing: bool,
}

impl HostMethod for SetPlaying {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.set_playing";
}

#[derive(Serialize)]
struct SeekTo {
	player: u64,
	millis: u128,
}

impl HostMethod for SeekTo {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.seek_to";
}

#[derive(Serialize)]
struct SetSpeed {
	player: u64,
	speed: f32,
}

impl HostMethod for SetSpeed {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.set_speed";
}

#[derive(Serialize)]
struct SeekToLive {
	player: u64,
}

impl HostMethod for SeekToLive {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.seek_to_live";
}

#[derive(Serialize)]
struct Prepare {
	player: u64,
}

impl HostMethod for Prepare {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.prepare";
}

#[derive(Serialize)]
struct CurrentPlayback {
	player: u64,
}

impl HostMethod for CurrentPlayback {
	type Output = Playback;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.current_playback";
}

#[derive(Serialize)]
struct VideoTracks {
	player: u64,
}

impl HostStream for VideoTracks {
	type Item = Vec<VideoTrack>;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.video_tracks";
}

#[derive(Serialize)]
struct SelectVideo {
	player: u64,
	selection: VideoSelection,
}

impl HostMethod for SelectVideo {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.select_video";
}

#[derive(Serialize)]
struct Metadata {
	player: u64,
}

impl HostStream for Metadata {
	type Item = TimedMetadata;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.metadata";
}
