use crate::reader::Reader;
use crate::value::{Value, wire_enum};

wire_enum! {
	/// What made a click. The host sends it with the click as its code.
	pub enum ClickSource {
		/// A finger, or anything else that did not go through those below.
		Touch = 0,
		/// A key pressed while the view had focus.
		Keyboard = 1,
		/// An accessibility service that asked for the click.
		Accessibility = 2,
		/// The left button of a mouse, or of a touchpad that moves its pointer.
		Mouse = 3,
	}
}

impl ClickSource {
	/// The source whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}
