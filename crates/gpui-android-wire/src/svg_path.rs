use crate::value::wire_struct;

wire_struct! {
	/// A single SVG path in its view box, which a host draws directly as a vector in the node's
	/// `TextColor`.
	SvgPath<'text> {
		min_x: f32,
		min_y: f32,
		width: f32,
		height: f32,
		data: &'text str,
	}
}
