use crate::reader::Reader;
use crate::value::{Value, wire_enum};

wire_enum! {
	/// How the load of an image node's image stands. The host sends it as its code.
	pub enum ImageLoad {
		/// The image has been loading for long enough that something else can be shown meanwhile.
		Loading = 0,
		/// The image is loaded, and shown.
		Loaded = 1,
		/// The image cannot be loaded.
		Failed = 2,
	}
}

impl ImageLoad {
	/// The load whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}
