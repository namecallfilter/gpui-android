use serde::Deserialize;

/// A subtitle that a player shows, as [`Player::cues`](crate::Player::cues) gives it to an app that
/// draws its subtitles itself.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Cue {
	/// What the subtitle says, without its styling. Lines are separated by `\n`.
	pub text: String,
	/// Where the subtitle's line is, as a fraction of the height of the video from its top, or
	/// `None` for the bottom, if the subtitles say.
	pub line: Option<f32>,
	/// Where the subtitle is across the video, as a fraction of its width from its left, or `None`
	/// for the middle, if the subtitles say.
	pub position: Option<f32>,
}
