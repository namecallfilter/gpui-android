use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::batch::WIRE_VERSION;

/// Why a batch could not be decoded.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError {
	/// Byte offset into the batch of the code or string that is wrong, or of the read that ran past
	/// the end.
	pub offset: usize,
	pub kind: DecodeErrorKind,
}

/// What is wrong with the batch at [`DecodeError::offset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeErrorKind {
	/// The batch ends in the middle of a value.
	Truncated,
	/// The batch was written by a different version of the format.
	UnsupportedVersion {
		found: u32,
	},
	/// A code that no variant of `type_name` uses.
	UnknownCode {
		type_name: &'static str,
		code: u16,
	},
	InvalidUtf8,
	/// A value of `type_name` whose parts do not fit together.
	Malformed {
		type_name: &'static str,
	},
}

impl Display for DecodeError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let offset = self.offset;
		match self.kind {
			DecodeErrorKind::Truncated => write!(f, "batch ends inside the value at byte {offset}"),
			DecodeErrorKind::UnsupportedVersion { found } => {
				write!(
					f,
					"batch has wire version {found} and this library reads version {WIRE_VERSION}"
				)
			}
			DecodeErrorKind::UnknownCode { type_name, code } => {
				write!(f, "unknown {type_name} code {code} at byte {offset}")
			}
			DecodeErrorKind::InvalidUtf8 => write!(f, "string at byte {offset} is not UTF-8"),
			DecodeErrorKind::Malformed { type_name } => {
				write!(f, "{type_name} at byte {offset} does not fit together")
			}
		}
	}
}

impl Error for DecodeError {}
