use std::fmt::{self, Debug, Formatter};

use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::prop::{Prop, PropChange, PropId};
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::value::Value;

/// A value of a prop that a transition can move.
#[derive(Clone, Copy, PartialEq)]
pub struct AnimatedProp<'text>(Prop<'text>);

impl<'text> AnimatedProp<'text> {
	/// The props of [`IDS`](Self::IDS) that are drawn and not laid out, in id order: those that an
	/// entrance moves.
	pub const DRAWN: &[PropId] = &[
		PropId::Background,
		PropId::BorderColor,
		PropId::Opacity,
		PropId::TopLeftRadius,
		PropId::TopRightRadius,
		PropId::BottomRightRadius,
		PropId::BottomLeftRadius,
		PropId::TranslateX,
		PropId::TranslateY,
		PropId::ScaleX,
		PropId::ScaleY,
		PropId::Rotation,
		PropId::Elevation,
		PropId::BorderGapStart,
		PropId::BorderGapLength,
		PropId::Blur,
	];
	/// The props that a transition can move, in id order.
	pub const IDS: &[PropId] = &[
		PropId::Width,
		PropId::Height,
		PropId::PaddingTop,
		PropId::PaddingRight,
		PropId::PaddingBottom,
		PropId::PaddingLeft,
		PropId::Background,
		PropId::TextColor,
		PropId::MarginTop,
		PropId::MarginRight,
		PropId::MarginBottom,
		PropId::MarginLeft,
		PropId::ColumnGap,
		PropId::RowGap,
		PropId::BorderTopWidth,
		PropId::BorderRightWidth,
		PropId::BorderBottomWidth,
		PropId::BorderLeftWidth,
		PropId::BorderColor,
		PropId::Opacity,
		PropId::TopLeftRadius,
		PropId::TopRightRadius,
		PropId::BottomRightRadius,
		PropId::BottomLeftRadius,
		PropId::TranslateX,
		PropId::TranslateY,
		PropId::ScaleX,
		PropId::ScaleY,
		PropId::Rotation,
		PropId::Elevation,
		PropId::BorderGapStart,
		PropId::BorderGapLength,
		PropId::Blur,
	];

	/// `prop`, if a transition can move it.
	#[must_use]
	pub fn new(prop: Prop<'text>) -> Option<Self> {
		Self::IDS.contains(&prop.id()).then_some(Self(prop))
	}

	#[must_use]
	pub fn prop(self) -> Prop<'text> {
		self.0
	}

	/// Writes the prop's id and its value to `out`, as an entry of a
	/// [`SetProps`](crate::Op::SetProps) op that sets it.
	pub fn write_entry(self, out: &mut Vec<u8>) {
		Value::write(&self, out);
	}
}

impl Debug for AnimatedProp<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.0, f)
	}
}

/// A prop's id and its value, as an entry of a [`SetProps`](crate::Op::SetProps) op that sets it.
impl<'text> Value<'text> for AnimatedProp<'text> {
	fn write(&self, out: &mut Vec<u8>) {
		PropChange::Set(self.0).write(out);
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		// An id with a flag of another kind of entry, such as a reset's, is no prop's.
		let id = PropId::read(reader)?;
		if !Self::IDS.contains(&id) {
			return Err(DecodeError {
				offset,
				kind: DecodeErrorKind::Malformed {
					type_name: "AnimatedProp",
				},
			});
		}
		Prop::read_value(id, reader).map(Self)
	}
}

/// Values of props that a transition can move, each prop once: what a node's props show while its
/// view is pressed, or what they start from in its entrance.
pub type AnimatedValues<'text> = Records<'text, AnimatedProp<'text>>;

/// Values of props that a transition can move, as an engine keeps them, which is as it sends them.
pub type AnimatedValuesBuf = RecordsBuf<AnimatedProp<'static>>;

records!(AnimatedProp<'_>);
