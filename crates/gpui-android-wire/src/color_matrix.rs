use std::fmt::{self, Debug, Formatter};

use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf};
use crate::value::Value;

/// A 4 by 5 matrix, row by row, that each color of a picture is multiplied by, as Android's
/// `ColorMatrix` has it, with its offsets from 0 to 255: 20 numbers, or none to leave the colors as
/// they are.
#[derive(Clone, Copy, PartialEq)]
pub struct ColorMatrix<'text>(Records<'text, f32>);

impl ColorMatrix<'_> {
	/// No matrix.
	pub const NONE: Self = Self(Records::NONE);

	/// The numbers, row by row.
	pub fn iter(&self) -> impl ExactSizeIterator<Item = f32> {
		self.0.iter()
	}
}

impl Debug for ColorMatrix<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		self.0.fmt(f)
	}
}

impl<'text> Value<'text> for ColorMatrix<'text> {
	fn write(&self, out: &mut Vec<u8>) {
		self.0.write(out);
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let numbers = Records::read(reader)?;
		if !matches!(numbers.count, 0 | 20) {
			return Err(DecodeError {
				offset,
				kind: DecodeErrorKind::Malformed {
					type_name: "ColorMatrix",
				},
			});
		}
		Ok(Self(numbers))
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		Records::<f32>::skip(reader)
	}
}

/// [`ColorMatrix`] as an engine keeps it, which is as it sends it.
#[derive(Clone, Default, PartialEq)]
pub struct ColorMatrixBuf(RecordsBuf<f32>);

impl ColorMatrixBuf {
	/// The matrix of the numbers in `matrix`, row by row.
	#[must_use]
	pub fn new(matrix: &[f32; 20]) -> Self {
		let mut numbers = RecordsBuf::<f32>::default();
		for number in matrix {
			numbers.push(number);
		}
		Self(numbers)
	}

	/// The matrix as a prop takes it.
	#[must_use]
	pub fn as_matrix(&self) -> ColorMatrix<'_> {
		ColorMatrix(self.0.as_records())
	}
}

impl Debug for ColorMatrixBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		self.as_matrix().fmt(f)
	}
}
