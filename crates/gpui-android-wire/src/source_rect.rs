use crate::value::wire_struct;

wire_struct! {
	/// The part of an image that an image node shows, in the image's pixels from its top left
	/// corner. The host cuts it to the image, and shows nothing for one that is wholly outside it.
	SourceRect {
		x: i32,
		y: i32,
		width: i32,
		height: i32,
	}
}
