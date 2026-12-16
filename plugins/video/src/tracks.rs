use serde::{Deserialize, Serialize};

/// One of the tracks of a video, such as one quality of an HLS stream.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VideoTrack {
	/// What [`VideoSelection::Track`] names the track by, in this video alone.
	pub id: String,
	/// How wide the track's picture is, in pixels, if the video says.
	pub width: Option<u32>,
	/// How high the track's picture is, in pixels, if the video says.
	pub height: Option<u32>,
	/// How many frames a second the track has, if the video says.
	pub frame_rate: Option<f32>,
	/// How many bits a second the track takes, if the video says. In an HLS stream that is with the
	/// audio that it loads with the track.
	pub bitrate: Option<u32>,
	/// The track's codecs, as RFC 6381 names them, such as `avc1.64001f`, if the video says.
	pub codecs: Option<String>,
	/// Whether the phone can play the track.
	pub supported: bool,
	/// Whether the track is for the player to load next: the one that the app picked, each that
	/// Media3 picks from under [`VideoSelection::Auto`], or none under [`VideoSelection::Off`].
	pub selected: bool,
}

/// Which of its video's tracks a player plays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoSelection {
	/// What Media3 picks, which changes with how fast the video loads and leaves out tracks that are
	/// larger than the screen.
	#[default]
	Auto,
	/// The track with this [`VideoTrack::id`].
	Track(String),
	/// None, for the audio alone.
	Off,
}
