use crate::decode_error::DecodeError;
use crate::prop::PropId;
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::value::{Value, wire_enum, wire_struct};

/// Names the frame that a [`FrameLength`] follows: that of the node whose
/// [`TrackedFrame`](PropId::TrackedFrame) is this id, or of the last such node in tree order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameId(pub u32);

impl Value<'_> for FrameId {
	const FIXED_SIZE: Option<u32> = Some(4);

	fn write(&self, out: &mut Vec<u8>) {
		self.0.write(out);
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		Ok(Self(reader.u32()?))
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(4)
	}
}

wire_enum! {
	/// What a [`FrameLength`] takes from the frame it follows, in dp.
	pub enum FrameQuantity {
		/// How far right the frame's left edge is of the left edge of the node whose prop takes
		/// the length, each where it is laid out.
		Left = 0,
		Width = 1,
		Height = 2,
	}
}

wire_struct! {
	/// A prop of a node whose length is `scale` times a quantity of another node's laid-out frame,
	/// plus `offset` dp. The prop is `Width`, `Height`, a padding, `TranslateX`, `TranslateY`,
	/// `TranslateXRelativeTo`, `TranslateYRelativeTo`, `BorderGapLength` or `ListRefreshOffset`.
	FrameLength {
		prop: PropId,
		frame: FrameId,
		quantity: FrameQuantity,
		scale: f32,
		offset: f32,
	}
}

/// The props of a node that follow frames, at most one [`FrameLength`] for each prop.
pub type FrameLengths<'text> = Records<'text, FrameLength>;

/// [`FrameLengths`] as an engine keeps them, which is as it sends them.
pub type FrameLengthsBuf = RecordsBuf<FrameLength>;

records!(FrameLength);
