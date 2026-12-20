use crate::reader::Reader;
use crate::value::{Value, wire_enum, wire_struct};

wire_enum! {
	/// What a node is to an accessibility service, which tells the user so and offers what can be
	/// done with that kind of thing.
	#[non_exhaustive]
	pub enum Role {
		/// Something that does what it says when it is clicked.
		Button = 0,
		/// Something that is checked or not, or partly, which a click changes.
		Checkbox = 1,
		/// Something that is on or off, which a click changes. Its checked state is whether it is on.
		Switch = 2,
		/// One of a group of options of which one is chosen. Its checked state is whether it is the
		/// one.
		RadioButton = 3,
		/// A value in a range that the user sets.
		Slider = 4,
		/// How far something has got, as a value in a range.
		ProgressIndicator = 5,
		/// A picture, which its label describes.
		Image = 6,
		/// The heading of what comes after it.
		Heading = 7,
		/// One of a row of tabs, of which one is chosen. Its selected state is whether it is the one.
		Tab = 8,
	}
}

wire_enum! {
	/// Whether something that can be checked is.
	pub enum Toggled {
		False = 0,
		True = 1,
		/// Partly, as a checkbox is when some of the options it stands for are checked and some not.
		Mixed = 2,
	}
}

impl From<bool> for Toggled {
	fn from(checked: bool) -> Self {
		if checked { Self::True } else { Self::False }
	}
}

wire_enum! {
	/// Whether an accessibility service tells the user of a change to a node, or to what is in it,
	/// as it happens, wherever the user is.
	pub enum LiveRegion {
		/// It does not.
		Off = 0,
		/// Once it has said what it is saying.
		Polite = 1,
		/// At once, cutting off what it is saying.
		Assertive = 2,
	}
}

wire_struct! {
	/// A value in a range, such as that of a slider or of a progress indicator.
	ValueRange {
		min: f32,
		max: f32,
		/// From `min` to `max`.
		value: f32,
	}
}

/// What separates the labels of a node's `CustomActions`.
pub const CUSTOM_ACTION_SEPARATOR: char = '\u{1f}';

wire_struct! {
	/// How many rows and columns a collection has, as a grid or a table does, whose items say
	/// where they are in it.
	CollectionInfo {
		rows: u32,
		columns: u32,
	}
}

wire_struct! {
	/// Where an item is in the collection around it: the row and the column it starts at, from 0,
	/// and how many of each it covers.
	CollectionItemInfo {
		row: u32,
		row_span: u32,
		column: u32,
		column_span: u32,
		/// Whether the item heads its row or its column.
		heading: bool,
	}
}

wire_enum! {
	/// What an accessibility service asked of a node. The host sends it with the action as its
	/// code, and with the value that is asked for, which only a set reads.
	pub enum AccessibilityAction {
		/// Set the value of the node's range to the one that comes with the action.
		SetValue = 0,
		/// Move the value of the node's range a step up.
		Increment = 1,
		/// Move the value of the node's range a step down.
		Decrement = 2,
		/// Dismiss the node, as a snackbar or a sheet is dismissed.
		Dismiss = 3,
	}
}

impl AccessibilityAction {
	/// The action whose code is `code`, if there is one.
	#[must_use]
	pub fn from_code(code: u8) -> Option<Self> {
		Self::read(&mut Reader::new(&[code])).ok()
	}
}
