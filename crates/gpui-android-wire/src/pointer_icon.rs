use crate::value::wire_enum;

wire_enum! {
	/// The icon of a mouse pointer: Android's `PointerIcon` whose type is this many after
	/// `TYPE_ARROW`.
	pub enum PointerIcon {
		Arrow = 0,
		ContextMenu = 1,
		Hand = 2,
		Crosshair = 7,
		Text = 8,
		VerticalText = 9,
		Alias = 10,
		Copy = 11,
		NoDrop = 12,
		HorizontalDoubleArrow = 14,
		VerticalDoubleArrow = 15,
		TopRightDiagonalDoubleArrow = 16,
		TopLeftDiagonalDoubleArrow = 17,
		Grab = 20,
		Grabbing = 21,
	}
}
