use crate::decode_error::{DecodeError, DecodeErrorKind};

#[derive(Clone)]
pub(crate) struct Reader<'batch> {
	bytes: &'batch [u8],
	position: usize,
}

impl<'batch> Reader<'batch> {
	pub(crate) fn new(bytes: &'batch [u8]) -> Self {
		Self { bytes, position: 0 }
	}

	pub(crate) fn position(&self) -> usize {
		self.position
	}

	pub(crate) fn is_at_end(&self) -> bool {
		self.position == self.bytes.len()
	}

	pub(crate) fn since(&self, start: usize) -> &'batch [u8] {
		&self.bytes[start..self.position]
	}

	pub(crate) fn rest(&self) -> &'batch [u8] {
		&self.bytes[self.position..]
	}

	pub(crate) fn take(&mut self, len: usize) -> Result<&'batch [u8], DecodeError> {
		let taken = self.rest().get(..len).ok_or(DecodeError {
			offset: self.position,
			kind: DecodeErrorKind::Truncated,
		})?;
		self.position += len;
		Ok(taken)
	}

	pub(crate) fn skip(&mut self, len: usize) -> Result<(), DecodeError> {
		self.take(len).map(|_| ())
	}

	pub(crate) fn u8(&mut self) -> Result<u8, DecodeError> {
		self.array().map(u8::from_le_bytes)
	}

	pub(crate) fn u16(&mut self) -> Result<u16, DecodeError> {
		self.array().map(u16::from_le_bytes)
	}

	pub(crate) fn u32(&mut self) -> Result<u32, DecodeError> {
		self.array().map(u32::from_le_bytes)
	}

	pub(crate) fn f32(&mut self) -> Result<f32, DecodeError> {
		self.array().map(f32::from_le_bytes)
	}

	pub(crate) fn take_items(
		&mut self, count: u32, item_len: u32,
	) -> Result<&'batch [u8], DecodeError> {
		let len = u64::from(count) * u64::from(item_len);
		let Ok(len) = usize::try_from(len) else {
			return Err(DecodeError {
				offset: self.position,
				kind: DecodeErrorKind::Truncated,
			});
		};
		self.take(len)
	}

	pub(crate) fn skip_items(&mut self, count: u32, item_len: u32) -> Result<(), DecodeError> {
		self.take_items(count, item_len).map(|_| ())
	}

	pub(crate) fn skip_str(&mut self) -> Result<(), DecodeError> {
		let len = self.u32()?;
		self.skip_items(len, 1)
	}

	pub(crate) fn str(&mut self) -> Result<&'batch str, DecodeError> {
		let offset = self.position;
		let len = self.u32()?;
		let bytes = self.take_items(len, 1)?;
		str::from_utf8(bytes).map_err(|_| DecodeError {
			offset,
			kind: DecodeErrorKind::InvalidUtf8,
		})
	}

	fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
		let bytes = self.take(N)?;
		Ok(bytes.try_into().expect("`take(N)` returns N bytes"))
	}
}
