use crate::batch::ValueId;
use crate::decode_error::DecodeError;
use crate::reader::Reader;
use crate::records::{Records, RecordsBuf, records};
use crate::value::Value;

/// Driven values that a node's prop names, in the order the engine gave them.
pub type ValueIds<'text> = Records<'text, ValueId>;

/// [`ValueIds`] as an engine keeps them, which is as it sends them.
pub type ValueIdsBuf = RecordsBuf<ValueId>;

records!(ValueId);

impl Value<'_> for ValueId {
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
