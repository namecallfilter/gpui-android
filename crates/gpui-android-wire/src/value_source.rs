use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::frame_length::{FrameId, FrameQuantity};
use crate::reader::Reader;
use crate::timing::Timing;
use crate::value::{Value, wire_enum};

wire_enum! {
	/// Which of the [`ValueSource`]s moves a value, as the first byte of its encoding.
	pub enum ValueSourceKind {
		Free = 0,
		Looping = 1,
		ScrollOffset = 2,
		ScrollMovement = 3,
		Pressed = 4,
		Back = 5,
		ScrollMovementToFrame = 6,
		RefreshPull = 7,
	}
}

wire_enum! {
	/// Which way a container scrolls, of the two that a scroll-linked value follows.
	pub enum Axis {
		/// Left and right.
		Horizontal = 0,
		/// Up and down.
		Vertical = 1,
	}
}

wire_enum! {
	/// How a looping value goes on once it gets to 1.
	pub enum Repeat {
		/// From 0 again.
		Restart = 0,
		/// Back to 0, and then up again.
		Reverse = 1,
	}
}

/// What moves a driven value. It is fixed when the value is created.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueSource {
	/// Only the engine's commands move it.
	Free,
	/// The host runs it from 0 to 1 over `period` milliseconds, which is a finite number above 0,
	/// and on as `repeat` says, for as long as it exists. It starts at 0, whatever number it is
	/// created at.
	Looping { period: f32, repeat: Repeat },
	/// The host has it at how far the node whose `ScrollValues` names it is scrolled along `axis`,
	/// in dp, from the batch that names it on.
	ScrollOffset { axis: Axis },
	/// The host adds each distance in dp that the node whose `ScrollValues` names it scrolls along
	/// `axis`, positive as the content moves up or left, and keeps the sum from `min` to `max`, and
	/// no further above `min` than the node is scrolled from its start. They are finite, and `min`
	/// is no more than `max`.
	ScrollMovement { axis: Axis, min: f32, max: f32 },
	/// As `ScrollMovement`, kept from 0 to `scale` times `quantity` of a laid-out frame plus
	/// `offset` dp, or from that length to 0 if it is below 0: the frame that `frame` names for a
	/// prop of the node whose `ScrollValues` names the value. The range is from 0 to 0 until a
	/// layout resolves the frame, and keeps the last length it resolved while it follows none.
	/// `scale` and `offset` are finite.
	ScrollMovementToFrame {
		axis: Axis,
		frame: FrameId,
		quantity: FrameQuantity,
		scale: f32,
		offset: f32,
	},
	/// The host moves it to 1 with `press` while a node whose `PressValues` names it is pressed, or
	/// a list whose `ListRefreshPresses` names it shows that it refreshes, and back to 0 with
	/// `release` once none is or does. It starts at 0, whatever number it is created at.
	Pressed { press: Timing, release: Timing },
	/// The system's predictive back gesture moves it, while back goes to the node whose
	/// `BackValue` names it and the gesture starts with the value at 0: toward 1 as the gesture
	/// comes from the left edge, and toward -1 from the right. The host settles it with `settle`
	/// at 1 or -1 once the gesture completes, and then reports back, or at 0 once the gesture is
	/// cancelled. The engine's commands move it too, as they do a free one.
	Back { settle: Timing },
	/// The host has it at how far the list whose `ListRefreshValues` names it is pulled to refresh:
	/// 0 at rest, 1 at the pull that refreshes the list once it is let go, and up to its
	/// `ListRefreshLimit` past it. It
	/// moves to 1 while the list shows that it refreshes, and back to 0 as the list stops showing
	/// it, as the list's own indicator does. It starts at 0, whatever number it is created at.
	RefreshPull,
}

impl ValueSource {
	fn kind(self) -> ValueSourceKind {
		match self {
			Self::Free => ValueSourceKind::Free,
			Self::Looping { .. } => ValueSourceKind::Looping,
			Self::ScrollOffset { .. } => ValueSourceKind::ScrollOffset,
			Self::ScrollMovement { .. } => ValueSourceKind::ScrollMovement,
			Self::ScrollMovementToFrame { .. } => ValueSourceKind::ScrollMovementToFrame,
			Self::Pressed { .. } => ValueSourceKind::Pressed,
			Self::Back { .. } => ValueSourceKind::Back,
			Self::RefreshPull => ValueSourceKind::RefreshPull,
		}
	}
}

impl Value<'_> for ValueSource {
	fn write(&self, out: &mut Vec<u8>) {
		self.kind().write(out);
		match *self {
			Self::Free | Self::RefreshPull => {}
			Self::Looping { period, repeat } => {
				period.write(out);
				repeat.write(out);
			}
			Self::ScrollOffset { axis } => axis.write(out),
			Self::ScrollMovement { axis, min, max } => {
				axis.write(out);
				min.write(out);
				max.write(out);
			}
			Self::ScrollMovementToFrame {
				axis,
				frame,
				quantity,
				scale,
				offset,
			} => {
				axis.write(out);
				frame.write(out);
				quantity.write(out);
				scale.write(out);
				offset.write(out);
			}
			Self::Pressed { press, release } => {
				press.write(out);
				release.write(out);
			}
			Self::Back { settle } => settle.write(out),
		}
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		match ValueSourceKind::read(reader)? {
			ValueSourceKind::Free => Ok(Self::Free),
			ValueSourceKind::Looping => {
				let offset = reader.position();
				let period = reader.f32()?;
				if !(period.is_finite() && period > 0.) {
					return Err(malformed(offset));
				}
				Ok(Self::Looping {
					period,
					repeat: Repeat::read(reader)?,
				})
			}
			ValueSourceKind::ScrollOffset => Ok(Self::ScrollOffset {
				axis: Axis::read(reader)?,
			}),
			ValueSourceKind::ScrollMovement => {
				let axis = Axis::read(reader)?;
				let offset = reader.position();
				let (min, max) = (reader.f32()?, reader.f32()?);
				if !(min.is_finite() && max.is_finite() && min <= max) {
					return Err(malformed(offset));
				}
				Ok(Self::ScrollMovement { axis, min, max })
			}
			ValueSourceKind::ScrollMovementToFrame => {
				let axis = Axis::read(reader)?;
				let frame = FrameId::read(reader)?;
				let quantity = FrameQuantity::read(reader)?;
				let at = reader.position();
				let (scale, offset) = (reader.f32()?, reader.f32()?);
				if !(scale.is_finite() && offset.is_finite()) {
					return Err(malformed(at));
				}
				Ok(Self::ScrollMovementToFrame {
					axis,
					frame,
					quantity,
					scale,
					offset,
				})
			}
			ValueSourceKind::Pressed => Ok(Self::Pressed {
				press: Timing::read(reader)?,
				release: Timing::read(reader)?,
			}),
			ValueSourceKind::Back => Ok(Self::Back {
				settle: Timing::read(reader)?,
			}),
			ValueSourceKind::RefreshPull => Ok(Self::RefreshPull),
		}
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		match ValueSourceKind::read(reader)? {
			ValueSourceKind::Free | ValueSourceKind::RefreshPull => Ok(()),
			ValueSourceKind::Looping => reader.skip(5),
			ValueSourceKind::ScrollOffset => reader.skip(1),
			ValueSourceKind::ScrollMovement => reader.skip(9),
			ValueSourceKind::ScrollMovementToFrame => reader.skip(14),
			ValueSourceKind::Pressed => {
				Timing::skip(reader)?;
				Timing::skip(reader)
			}
			ValueSourceKind::Back => Timing::skip(reader),
		}
	}
}

fn malformed(offset: usize) -> DecodeError {
	DecodeError {
		offset,
		kind: DecodeErrorKind::Malformed {
			type_name: "ValueSource",
		},
	}
}
