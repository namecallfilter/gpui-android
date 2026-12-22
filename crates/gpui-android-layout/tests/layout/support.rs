//! What the tests of the layout tree share: batches to apply, text to measure and frames to read.

use gpui_android_layout::{ApplyError, Constraint, Frame, LayoutTree, Size};
use gpui_android_wire::{
	AttachmentId, Batch, BatchSeq, BatchWriter, Header, NodeId, NodeKind, Prop, PropChange,
	TextDecoration, Timing, TimingKind,
};

pub const SCREEN: Size<Option<f32>> = Size {
	width: Some(400.),
	height: Some(800.),
};

/// Text in these tests is 10 pixels a character and 20 pixels a line.
pub const CHARACTER: f32 = 10.;
pub const LINE: f32 = 20.;

/// An underline or a strikethrough, which is drawn and not laid out.
pub const DECORATION: TextDecoration = TextDecoration {
	thickness: 1.,
	color: None,
	wavy: false,
};

pub type Write = fn(&mut BatchWriter);

pub fn try_apply(
	tree: &mut LayoutTree, write: impl FnOnce(&mut BatchWriter),
) -> Result<(), ApplyError> {
	let header = Header {
		attachment: AttachmentId(1),
		seq: BatchSeq(1),
	};
	let mut writer = BatchWriter::new(Vec::new(), header);
	write(&mut writer);
	let bytes = writer.finish();
	tree.apply(&Batch::parse(&bytes).expect("the writer writes well-formed batches"))
}

pub fn apply(tree: &mut LayoutTree, write: impl FnOnce(&mut BatchWriter)) {
	try_apply(tree, write).expect("the batch leaves a well-formed tree");
}

pub fn set<const N: usize>(writer: &mut BatchWriter, node: u32, props: [Prop<'_>; N]) {
	writer.set_props(NodeId(node), props.map(PropChange::Set));
}

pub fn children<const N: usize>(writer: &mut BatchWriter, node: u32, children: [u32; N]) {
	writer.set_children(NodeId(node), &children.map(NodeId));
}

/// Measures every text node as `characters` characters, broken into lines at the width it is
/// given.
pub fn text(characters: f32) -> impl FnMut(NodeId, Size<Constraint>) -> Size<f32> {
	move |_, constraints| {
		let content = characters * CHARACTER;
		let width = match constraints.width {
			Constraint::Exactly(width) | Constraint::AtMost(width) => content.min(width),
			Constraint::MinContent => CHARACTER,
			Constraint::MaxContent => content,
		};
		Size {
			width,
			height: (content / width).ceil() * LINE,
		}
	}
}

pub fn no_text(node: NodeId, _: Size<Constraint>) -> Size<f32> {
	panic!("{node:?} is not a text node, so it is not measured");
}

/// The frames of the nodes that were last laid out, in the order of their ids.
pub fn frames(tree: &LayoutTree) -> Vec<[f32; 4]> {
	let mut frames: Vec<(NodeId, Frame)> = tree.frames().collect();
	frames.sort_by_key(|(node, _)| *node);
	let frame = |(_, frame): (NodeId, Frame)| [frame.x, frame.y, frame.width, frame.height];
	frames.into_iter().map(frame).collect()
}

pub fn content_sizes(tree: &LayoutTree) -> Vec<(NodeId, [f32; 2])> {
	tree.content_sizes()
		.map(|(node, size)| (node, [size.width, size.height]))
		.collect()
}

/// A spring, for an op that takes a timing.
pub fn spring() -> Timing {
	Timing {
		kind: TimingKind::Spring,
		duration: 0.,
		x1: 0.,
		y1: 0.,
		x2: 0.,
		y2: 0.,
		stiffness: 400.,
		damping_ratio: 0.5,
		delay: 0.0,
	}
}

/// A container with the two containers 1 and 2 as its children.
pub fn two_children() -> LayoutTree {
	let mut tree = LayoutTree::new(1.);
	apply(&mut tree, |writer| {
		for node in 0..3 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		children(writer, 0, [1, 2]);
		writer.set_root(NodeId(0));
	});
	tree
}
