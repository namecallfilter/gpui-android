use std::fmt::{self, Display, Formatter};

use gpui_android_wire::NodeId;

use crate::view_node::ViewNode;

/// What a [`Preview`](crate::Preview) finds a node on the screen by.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Query {
	/// The node whose test tag this is.
	Tag(String),
	/// The text or text input whose text this is.
	Text(String),
	/// The node whose accessibility label this is.
	Label(String),
}

impl Query {
	pub(crate) fn matches(&self, node: &ViewNode) -> bool {
		let (wanted, given) = match self {
			Self::Tag(tag) => (tag, &node.test_tag),
			Self::Text(text) => (text, &node.text),
			Self::Label(label) => (label, &node.label),
		};
		given.as_ref() == Some(wanted)
	}
}

impl Display for Query {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Tag(tag) => write!(f, "test tag {tag:?}"),
			Self::Text(text) => write!(f, "text {text:?}"),
			Self::Label(label) => write!(f, "label {label:?}"),
		}
	}
}

/// Why a [`Preview`](crate::Preview) could not act as a user would. It sent the app nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
	#[error("no node on the screen that a user can reach has the {0}")]
	NotFound(Query),
	#[error("a tap at ({x}, {y}) has the host report nothing")]
	NothingAt { x: f32, y: f32 },
	/// A tap in the middle of the node would reach neither it, nor a node in it, nor one it is in.
	#[error(
		"a tap in the middle of node {} reaches neither it, nor a node in it, nor one it is in",
		.0.0
	)]
	NotClickable(NodeId),
	/// The node is no text input that the user can edit, and has none in it.
	#[error("node {} is no text input that the user can edit, and has none in it", .0.0)]
	NotEditable(NodeId),
	/// No node on the screen takes back, which on a device finishes the Activity.
	#[error("no node on the screen takes back")]
	NoBackHandler,
}
