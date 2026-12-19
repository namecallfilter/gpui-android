use serde::{Deserialize, Serialize};

/// What a video's tracks carry, of which a player plays one or none of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
	/// The picture, such as one quality of an HLS stream.
	Video,
	/// The sound, such as one language of a film's dialogue.
	Audio,
	/// Subtitles or captions.
	Text,
}

/// One of the tracks of a video, such as one quality of an HLS stream or one language of its sound
/// or subtitles.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
	/// What [`TrackSelection::Track`] names the track by, in this video alone.
	pub id: String,
	/// The track's name for the user, such as `English (SDH)`, if the video says.
	pub label: Option<String>,
	/// The track's language, as an IETF BCP 47 tag such as `en-US`, if the video says.
	pub language: Option<String>,
	/// How wide the picture of a video track is, in pixels, if the video says.
	pub width: Option<u32>,
	/// How high the picture of a video track is, in pixels, if the video says.
	pub height: Option<u32>,
	/// How many frames a second a video track has, if the video says.
	pub frame_rate: Option<f32>,
	/// How many channels an audio track has, such as 6 for 5.1 sound, if the video says.
	pub channel_count: Option<u32>,
	/// How many samples a second an audio track has, if the video says.
	pub sample_rate: Option<u32>,
	/// How many bits a second the track takes, if the video says. In an HLS stream that is with the
	/// audio that it loads with a video track.
	pub bitrate: Option<u32>,
	/// The track's codecs, as RFC 6381 names them, such as `avc1.64001f`, if the video says.
	pub codecs: Option<String>,
	/// Whether the phone can play the track.
	pub supported: bool,
	/// Whether the track is for the player to play: the one that the app picked, or what Media3
	/// picks under [`TrackSelection::Auto`], which for video is each track that it picks from,
	/// and none under [`TrackSelection::Off`].
	pub selected: bool,
}

/// Which of its video's tracks of a [`TrackKind`] a player plays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackSelection {
	/// What Media3 picks. For video that changes with how fast the video loads and leaves out
	/// tracks that are larger than the screen. For sound and subtitles it is the language that the
	/// app's Android code prefers, and for subtitles none unless the video marks them as forced or
	/// to be shown, or the phone's caption settings turn captions on.
	#[default]
	Auto,
	/// The track with this [`Track::id`].
	Track(String),
	/// None, such as no picture for the sound alone, or no subtitles.
	Off,
}
