//! The main-thread half of gpui-android's layout: wire batches in, view frames out.
//!
//! The engine's app thread sends layout props, not positions. A host hands each batch to a
//! [`LayoutTree`], which mirrors the node tree, and computes the tree inside the platform's own
//! layout pass, so a resize or a keyboard change is laid out without waiting for the app thread.
//! Nodes whose size depends on their content, such as text and text inputs, are measured by the
//! host through a callback, and the host says how large the image of an image node is once it has loaded it.
//!
//! [`LayoutTree::apply`] is also where a batch is checked: it rejects any batch that does not
//! leave a single well-formed tree, before the host touches a view.
//!
//! # Examples
//!
//! ```
//! use gpui_android_layout::{Frame, LayoutTree, Size};
//! use gpui_android_wire::{
//! 	AttachmentId, Batch, BatchSeq, BatchWriter, Header, Length, NodeId, NodeKind, Prop,
//! 	PropChange,
//! };
//!
//! let header = Header {
//! 	attachment: AttachmentId(1),
//! 	seq: BatchSeq(1),
//! };
//! let mut writer = BatchWriter::new(Vec::new(), header);
//! writer.create(NodeId(0), NodeKind::Container);
//! writer.set_props(NodeId(0), [PropChange::Set(Prop::Width(Length::Dp(100.)))]);
//! writer.create(NodeId(1), NodeKind::Text);
//! writer.set_children(NodeId(0), &[NodeId(1)]);
//! writer.set_root(NodeId(0));
//! let bytes = writer.finish();
//!
//! // Two device pixels to the dp.
//! let mut tree = LayoutTree::new(2.);
//! tree.apply(&Batch::parse(&bytes)?)?;
//!
//! let screen = Size {
//! 	width: Some(1080.),
//! 	height: Some(1920.),
//! };
//! // The host measures text. Here every text is one 40 by 20 pixel line.
//! tree.compute(screen, |_node, _constraints| Size {
//! 	width: 40.,
//! 	height: 20.,
//! });
//!
//! let frames: Vec<(NodeId, Frame)> = tree.frames().collect();
//! assert_eq!(frames[0].1, Frame {
//! 	x: 0.,
//! 	y: 0.,
//! 	width: 200.,
//! 	height: 20.
//! });
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod apply_error;
mod followed;
mod geometry;
mod layout_tree;
mod measure_cache;
mod style;
mod taffy_tree;
mod values;

pub use apply_error::{ApplyError, ApplyStreamError};
pub use geometry::{Constraint, Frame, Insets, Size};
pub use layout_tree::LayoutTree;
pub use measure_cache::{MeasureCache, MeasuredNode};
