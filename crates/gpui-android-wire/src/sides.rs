use std::fmt::{self, Debug, Formatter};
use std::ops::BitOr;

use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::reader::Reader;
use crate::value::Value;

/// A set of a node's sides, sent as one byte with a bit for each side: 1 for the top, 2 for the
/// right, 4 for the bottom and 8 for the left.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Sides(u8);

impl Sides {
	/// All four sides.
	pub const ALL: Self = Self(Self::TOP.0 | Self::RIGHT.0 | Self::BOTTOM.0 | Self::LEFT.0);
	pub const BOTTOM: Self = Self(1 << 2);
	pub const LEFT: Self = Self(1 << 3);
	/// No side.
	pub const NONE: Self = Self(0);
	pub const RIGHT: Self = Self(1 << 1);
	pub const TOP: Self = Self(1);

	/// Whether every side of `other` is one of these.
	#[must_use]
	pub const fn contains(self, other: Self) -> bool {
		self.0 & other.0 == other.0
	}

	/// Whether this is no side.
	#[must_use]
	pub const fn is_empty(self) -> bool {
		self.0 == 0
	}
}

impl Debug for Sides {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let names = [
			(Self::TOP, "TOP"),
			(Self::RIGHT, "RIGHT"),
			(Self::BOTTOM, "BOTTOM"),
			(Self::LEFT, "LEFT"),
		];
		let mut set = f.debug_set();
		for (side, name) in names {
			if self.contains(side) {
				set.entry(&format_args!("{name}"));
			}
		}
		set.finish()
	}
}

impl BitOr for Sides {
	type Output = Self;

	fn bitor(self, other: Self) -> Self {
		Self(self.0 | other.0)
	}
}

impl Value<'_> for Sides {
	const FIXED_SIZE: Option<u32> = Some(1);

	fn write(&self, out: &mut Vec<u8>) {
		out.push(self.0);
	}

	fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let bits = reader.u8()?;
		if bits & !Self::ALL.0 != 0 {
			return Err(DecodeError {
				offset,
				kind: DecodeErrorKind::UnknownCode {
					type_name: "Sides",
					code: u16::from(bits),
				},
			});
		}
		Ok(Self(bits))
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		reader.skip(1)
	}
}
