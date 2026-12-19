use serde::Serialize;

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
	/// What the sound is, which Android can tune its output to, or `None` for what the app's Android
	/// code gives its players, which is none unless its `VideoPlugin.playerBuilder` gives another.
	pub content_type: Option<AudioContentType>,
	/// What the sound is for, which picks the volume that it plays at and how the player takes the
	/// audio focus, or `None` for what the app's Android code gives its players, which is
	/// [`AudioUsage::Media`] unless its `VideoPlugin.playerBuilder` gives another.
	pub usage: Option<AudioUsage>,
}

impl Audio {
	/// Sound that takes the audio focus and pauses as the headphones that it plays in go, of the
	/// content type and usage that the app's Android code gives its players.
	#[must_use]
	pub const fn new() -> Self {
		Self {
			focus: true,
			pause_when_noisy: true,
			content_type: None,
			usage: None,
		}
	}
}

impl Default for Audio {
	fn default() -> Self {
		Self::new()
	}
}

/// What a player's sound is, as Android's `AudioAttributes` say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioContentType {
	/// Speech, such as a podcast or an audiobook.
	Speech,
	/// Music.
	Music,
	/// The sound of a film or another video.
	Movie,
	/// A sound that goes with something the user does, such as a click.
	Sonification,
}

/// What a player's sound is for, as Android's `AudioAttributes` say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AudioUsage {
	/// Media, such as music or a film.
	Media,
	/// A game's sound.
	Game,
	/// A call's sound, such as of a video call.
	VoiceCommunication,
	/// An alarm.
	Alarm,
	/// A notification.
	Notification,
	/// Accessibility, such as a screen reader.
	Accessibility,
	/// Directions, such as of a navigation app.
	NavigationGuidance,
	/// The sound of the app's interface.
	Sonification,
	/// An assistant's answer.
	Assistant,
}
