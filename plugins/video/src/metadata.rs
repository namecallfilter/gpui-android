use std::time::Duration;

use serde::Deserialize;

/// ID3 frames that a stream has at a moment of its video.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "MetadataMillis")]
pub struct TimedMetadata {
	/// The moment that the frames are for, from where [`Playback::position`](crate::Playback) is.
	pub position: Duration,
	/// The frames, in the order that the stream has them.
	pub frames: Vec<Id3Frame>,
}

/// A frame of an ID3 tag.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Id3Frame {
	/// A text frame.
	Text {
		/// The frame's id, such as `TIT2` for a title or `TXXX` for a text of the stream's own.
		id: String,
		/// What the text is, which a `TXXX` frame says.
		description: Option<String>,
		/// The text, of which a frame can have several.
		values: Vec<String>,
	},
	/// A `PRIV` frame.
	Private {
		/// Who defines what the data is, such as `com.apple.streaming.transportStreamTimestamp`.
		owner: String,
		/// The data.
		data: Vec<u8>,
	},
}

#[derive(Deserialize)]
struct MetadataMillis {
	position_millis: u64,
	frames: Vec<Id3Frame>,
}

impl From<MetadataMillis> for TimedMetadata {
	fn from(metadata: MetadataMillis) -> Self {
		Self {
			position: Duration::from_millis(metadata.position_millis),
			frames: metadata.frames,
		}
	}
}
