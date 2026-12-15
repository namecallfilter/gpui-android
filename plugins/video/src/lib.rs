//! A video that Media3's `ExoPlayer` plays on the host, shown in Media3 `PlayerView`s.
//!
//! This is a gpui-native plugin, as [`plugins/README.md`](https://github.com/namecallfilter/gpui-native/blob/master/plugins/README.md)
//! describes: a Rust crate that an app depends on, and the Android library in the repository's
//! [`plugins/video/android`](https://github.com/namecallfilter/gpui-native/tree/master/plugins/video/android),
//! which the app's Android build depends on and which registers its views, methods and stream as
//! the app's library loads.
//!
//! ```
//! use gpui::native::HostItems;
//! use gpui::{App, Styled, px};
//! use gpui_native_video::{Media, Playback, Player};
//!
//! /// Opens a player of the app's intro, which plays at once, and an element that shows it.
//! fn intro(cx: &mut App) -> (Player, HostItems<Playback>) {
//! 	let (player, playback) = Player::open(cx, &Media {
//! 		uri: "asset:///intro.mp4",
//! 		looping: false,
//! 		playing: true,
//! 	});
//! 	let _view = player.view().w(px(320.)).h(px(180.));
//! 	(player, playback)
//! }
//! ```

use std::time::Duration;

use gpui::native::{AppExt, HostCall, HostItems, HostMethod, HostStream, NativeView, native_view};
use gpui::{App, Global};
use serde::{Deserialize, Serialize};

/// The name that the plugin's Android library registers the factory of a player's views as.
pub const NATIVE_VIEW: &str = "io.github.namecallfilter.gpui.video.player";

/// A video that a player plays, and how.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Media<'a> {
	/// Where Media3 loads the video from, such as `asset:///intro.mp4` for an asset of the app or
	/// an `https:` URL.
	pub uri: &'a str,
	/// Whether the player plays the video from the start again when it ends.
	pub looping: bool,
	/// Whether the player plays the video as soon as it can.
	pub playing: bool,
}

/// What a player does, as it tells the app at each change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "PlaybackMillis")]
pub struct Playback {
	/// Whether it plays, or plays once it can, rather than being paused.
	pub playing: bool,
	/// Whether it has played to the end of the video, where it stays until it is moved. Where it
	/// is then may be short of how long the video is.
	pub ended: bool,
	/// Where it is in the video.
	pub position: Duration,
	/// How long the video is, which is not known until the player has read it.
	pub duration: Option<Duration>,
}

#[derive(Deserialize)]
struct PlaybackMillis {
	playing: bool,
	ended: bool,
	position_millis: u64,
	duration_millis: Option<u64>,
}

impl From<PlaybackMillis> for Playback {
	fn from(playback: PlaybackMillis) -> Self {
		Self {
			playing: playback.playing,
			ended: playback.ended,
			position: Duration::from_millis(playback.position_millis),
			duration: playback.duration_millis.map(Duration::from_millis),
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

	/// An element that shows the player's video, in a Media3 `PlayerView` with no controls. The
	/// views of several elements can show one player: the last to be attached to a window shows
	/// its video.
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

	/// Plays the video at `speed` times its own speed, at its own pitch. Media3 takes a speed above
	/// 0, and fails the call for another.
	pub fn set_speed(self, cx: &App, speed: f32) -> HostCall<()> {
		cx.call_host(&SetSpeed {
			player: self.id,
			speed,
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
