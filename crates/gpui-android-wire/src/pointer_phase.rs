use crate::reader::Reader;
use crate::value::{Value, wire_enum};

wire_enum! {
	/// What a pointer did. The host sends it with the pointer's event as its code.
	pub enum PointerPhase {
		Down = 0,
		/// The pointer moved while it was down.
		Move = 1,
		Up = 2,
		/// The pointer is no longer the app's: something else on the host took its gesture. No
		/// `Up` follows.
		Cancel = 3,
		/// The pointer, a mouse or a stylus, moved while it was not down.
		Hover = 4,
	}
}

impl PointerPhase {
	/// The phase whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}
