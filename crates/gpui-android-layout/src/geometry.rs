/// A width and a height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Size<T> {
	pub width: T,
	pub height: T,
}

/// The room the content of a measured node has along one axis, in pixels. The node's padding is
/// already taken off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Constraint {
	/// The content is this long: the layout has decided the node's length along the axis.
	Exactly(f32),
	/// The content can be up to this long.
	AtMost(f32),
	/// The content is made as short as it can be, for text by breaking every line it can.
	MinContent,
	/// Nothing limits the content.
	MaxContent,
}

/// Where a node's view goes inside its parent's view, in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
	pub x: f32,
	pub y: f32,
	pub width: f32,
	pub height: f32,
}

/// How far in from each edge of a rectangle, in whole pixels: from a node's frame to where its
/// view shows what is in it, or from the edges of the host's view to where the system bars and the
/// display cutout end.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets {
	pub top: f32,
	pub right: f32,
	pub bottom: f32,
	pub left: f32,
}
