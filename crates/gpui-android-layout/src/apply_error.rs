use gpui_android_wire::{DecodeError, NodeId, NodeKind, PropId, ValueId};
use thiserror::Error;

/// Why streaming a wire batch directly into a [`LayoutTree`](crate::LayoutTree) failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ApplyStreamError {
	#[error(transparent)]
	Decode(#[from] DecodeError),
	#[error(transparent)]
	Apply(#[from] ApplyError),
}

/// Why a batch does not describe a well-formed tree.
///
/// The engine never sends such a batch, so this is a bug in the engine and not a condition to
/// recover from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ApplyError {
	#[error("{node:?} is created, but it already exists")]
	Exists { node: NodeId },
	/// Ids index an array on the host, so a new id is a freed one or the next unused one.
	#[error("{node:?} is created with an id past the next unused one")]
	SparseId { node: NodeId },
	#[error("an op names {node:?}, which does not exist")]
	Missing { node: NodeId },
	#[error("{node:?} is given children, but it is a {kind:?}")]
	NotAContainer { node: NodeId, kind: NodeKind },
	#[error("{node:?} is scrolled, but it is a {kind:?}")]
	NotAScroll { node: NodeId, kind: NodeKind },
	/// The target is outside the node, or in a row or an overlay in it, which is laid out on its
	/// own.
	#[error("{node:?} is scrolled to {target:?}, which is not laid out in it")]
	NotInScroll { node: NodeId, target: NodeId },
	#[error("{node:?} is given a text to edit, but it is a {kind:?}")]
	NotATextInput { node: NodeId, kind: NodeKind },
	#[error("{node:?} is given rows, but it is a {kind:?}")]
	NotAList { node: NodeId, kind: NodeKind },
	/// The rows are past the end of the list, or the list would have more rows than a `u32`
	/// counts.
	#[error("an op names rows that {node:?} does not have")]
	RowsOutOfRange { node: NodeId },
	/// The child is still a child or a row somewhere, or is named twice by this op. `parent` is
	/// the list if the child is given as a row.
	#[error("{child:?} is put in {parent:?}, but it already has a parent or shows a row")]
	ChildHasParent { parent: NodeId, child: NodeId },
	#[error("{child:?} is put in {parent:?}, but it is the root")]
	ChildIsRoot { parent: NodeId, child: NodeId },
	#[error("{child:?} is put in {parent:?}, which is inside it")]
	Cycle { parent: NodeId, child: NodeId },
	#[error("{node:?} is made the root, but it has a parent or shows a row")]
	RootHasParent { node: NodeId },
	#[error("{node:?} is shown over the tree, but it is a {kind:?}")]
	NotAnOverlay { node: NodeId, kind: NodeKind },
	#[error("{node:?} is shown over the tree, but it is the root, has a parent or shows a row")]
	ShownOverlayInUse { node: NodeId },
	#[error("{node:?} is deleted while it is the root, a child or a row")]
	DeletedInUse { node: NodeId },
	#[error("{node:?} is left neither the root, a child nor a row")]
	Detached { node: NodeId },
	#[error("{value:?} is created while it exists")]
	ValueReused { value: ValueId },
	#[error("an op names {value:?}, which does not exist")]
	ValueMissing { value: ValueId },
	#[error("{value:?} is deleted while a prop names it")]
	ValueDeletedInUse { value: ValueId },
	#[error("`ScrollValues` names {value:?}, which no scroll moves")]
	ValueNotScrollLinked { value: ValueId },
	#[error("`PressValues` or `ListRefreshPresses` names {value:?}, which no press moves")]
	ValueNotPressLinked { value: ValueId },
	#[error("a drag or a pinch moves {value:?}, which is not free")]
	ValueNotFree { value: ValueId },
	#[error("`BackValue` names {value:?}, which no back gesture moves")]
	ValueNotBackLinked { value: ValueId },
	/// The content that a drag lets scroll is inside its node, so the node does not scroll itself.
	#[error("{node:?} is given a `Drag` that lets its content scroll, but it is a {kind:?}")]
	ContentBoundOnScroll { node: NodeId, kind: NodeKind },
	/// Only `Width`, `Height`, `TranslateX`, `TranslateY`, `TranslateXRelativeTo`,
	/// `TranslateYRelativeTo`, `BorderGapLength` and `ListRefreshOffset` take their length from a
	/// frame.
	#[error("{node:?} is given a `FrameLength` for {prop:?}, which takes no length from a frame")]
	FrameLengthForUnsupportedProp { node: NodeId, prop: PropId },
	/// A prop takes one length.
	#[error("{node:?} is given two `FrameLength`s for {prop:?}")]
	TwoFrameLengthsForProp { node: NodeId, prop: PropId },
	/// A left edge is measured from the node's own, which a size taken from it could move.
	#[error("{node:?} is given a `FrameLength` for {prop:?} from a frame's left edge")]
	SizeFromFrameLeft { node: NodeId, prop: PropId },
}
