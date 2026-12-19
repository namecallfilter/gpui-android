use std::marker::PhantomData;

use crate::decode_error::DecodeError;
use crate::reader::Reader;
use crate::value::Value;

/// A list of records that are each a `T` on the wire: their number, and then each record in turn.
/// The crate's `records!` macro gives a list of a record type its methods.
#[derive(Clone, Copy, PartialEq)]
pub struct Records<'text, T> {
	pub(crate) count: u32,
	/// Each record as it is on the wire, one after another.
	pub(crate) encoded: &'text [u8],
	pub(crate) record: PhantomData<T>,
}

impl<T> Records<'_, T> {
	/// No records.
	pub const NONE: Self = Self {
		count: 0,
		encoded: &[],
		record: PhantomData,
	};
}

impl<'text, T: Value<'text>> Value<'text> for Records<'text, T> {
	fn write(&self, out: &mut Vec<u8>) {
		self.count.write(out);
		out.extend_from_slice(self.encoded);
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		let start = reader.position();
		for _ in 0..count {
			T::read(reader)?;
		}
		Ok(Self {
			count,
			encoded: reader.since(start),
			record: PhantomData,
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		if let Some(item_len) = T::FIXED_SIZE {
			return reader.skip_items(count, item_len);
		}
		for _ in 0..count {
			T::skip(reader)?;
		}
		Ok(())
	}
}

/// A list of records as an engine keeps it, which is as it sends it.
#[derive(Clone, PartialEq)]
pub struct RecordsBuf<T> {
	pub(crate) count: u32,
	pub(crate) encoded: Vec<u8>,
	pub(crate) record: PhantomData<T>,
}

impl<T> Default for RecordsBuf<T> {
	fn default() -> Self {
		Self {
			count: 0,
			encoded: Vec::new(),
			record: PhantomData,
		}
	}
}

/// Gives the lists of the record type `$record` their methods, which read and write records with
/// the crate's own `Value`.
macro_rules! records {
	($record:ty) => {
		impl $crate::records::Records<'_, $record> {
			/// The records, in order.
			pub fn iter(&self) -> impl ExactSizeIterator<Item = $record> {
				let mut reader = $crate::reader::Reader::new(self.encoded);
				(0..self.count).map(move |_| {
					<$record as $crate::value::Value>::read(&mut reader)
						.expect("each record was checked when it was read or written")
				})
			}
		}

		impl ::std::fmt::Debug for $crate::records::Records<'_, $record> {
			fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
				f.debug_list().entries(self.iter()).finish()
			}
		}

		impl $crate::records::RecordsBuf<$record> {
			/// Adds a record after the ones the list has.
			pub fn push(&mut self, record: &$record) {
				$crate::value::Value::write(record, &mut self.encoded);
				self.count += 1;
			}

			/// The records as a prop takes them.
			#[must_use]
			pub fn as_records(&self) -> $crate::records::Records<'_, $record> {
				$crate::records::Records {
					count: self.count,
					encoded: &self.encoded,
					record: ::std::marker::PhantomData,
				}
			}
		}

		impl ::std::fmt::Debug for $crate::records::RecordsBuf<$record> {
			fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
				::std::fmt::Debug::fmt(&self.as_records(), f)
			}
		}
	};
}
pub(crate) use records;
