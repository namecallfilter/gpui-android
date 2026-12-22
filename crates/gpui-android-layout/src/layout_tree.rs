use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::{iter, mem};

use gpui_android_wire::{
	Axis, Batch, BatchReader, FrameId, FrameQuantity, NodeId, NodeIds, NodeKind, Op, Prop,
	PropChange, PropHeader, PropId, PropReader, Props, Rows, Sides, StreamOp, ValueId,
};
use taffy::{
	AvailableSpace, Cache, ClearState, DetailedLayoutInfo, Dimension, Display, ExpandedDimension,
	ExpandedLengthPercentage, LengthPercentage, Rect,
};

use crate::apply_error::{ApplyError, ApplyStreamError};
use crate::followed::{Followed, FrameProps, FromFrame};
use crate::geometry::{Constraint, Frame, Insets, Size};
use crate::measure_cache::MeasuredNode;
use crate::style::{self, Effect, LayoutStyle, StreamProp};
use crate::taffy_tree::{self, NodeLayout};
use crate::values::Values;

/// The layout of one attachment's node tree, in device pixels.
///
/// It belongs to the thread that lays out views. The pixel density is fixed for the life of the
/// tree: a host whose density changes attaches again and gets a new one.
#[derive(Debug)]
pub struct LayoutTree {
	nodes: Nodes,
	root: Option<NodeId>,
	density: f32,
	/// How far the system bars and the display cutout cover the host's view at each edge.
	safe_area: Insets,
	/// How far up from the bottom of the host's view the keyboard covers it.
	keyboard: f32,
	values: Values,
	/// The nodes the batch being applied created or took out of their place. Each must have a
	/// place again, or be deleted, by the end of the batch.
	displaced: Vec<NodeId>,
	/// The nodes that were last laid out: the root or the node of a row, and then every node
	/// inside it, each after the node it is a child of, and after the root each overlay that has
	/// a place and the nodes inside it in the same way.
	laid_out: Vec<NodeId>,
	/// Every overlay, in the order they were created.
	overlays: Vec<NodeId>,
	/// The props that stopped following a frame while they showed another value than their own,
	/// with their own, which [`unfollow_frame_lengths`](Self::unfollow_frame_lengths) passes.
	restores: Vec<(NodeId, Prop<'static>)>,
	/// The nodes whose frames an id names, in no order.
	trackers: Vec<NodeId>,
	/// The nodes with props that follow frames, in no order.
	followers: Vec<NodeId>,
	/// The lists that are as long as their rows, in no order.
	inferring: Vec<NodeId>,
	/// Reused by each batch: the node whose frame each id names, by the root, overlay or row it
	/// is laid out in and the id.
	named: HashMap<(NodeId, FrameId), NodeId>,
	/// Reused by each batch: each node's props that follow a frame, by their index in its
	/// `follows`, and the node whose frame each follows, if it follows one.
	sources: Vec<(NodeId, usize, Option<NodeId>)>,
	/// The props of nodes in rows or overlays that follow the frame of a node outside their row or
	/// overlay, by node and index in its `follows`, which each resolution resolves whatever it laid
	/// out.
	outer_follows: Vec<(NodeId, usize)>,
	/// Reused by each resolution: each node's props that follow a frame, by their index in its
	/// `follows`, and the length each takes.
	resolved: Vec<(NodeId, usize, f32)>,
	/// Monotonic revision assigned to measured nodes whenever their content changes.
	next_measure_version: u64,
}

/// Indexed by [`NodeId`], split into dense layout arrays (`styles`, `caches`, `layouts`,
/// `children`) and cold per-node metadata so Taffy traversal and rounding stay cache-local.
#[derive(Debug, Default)]
pub(crate) struct Nodes {
	meta: Vec<Option<Node>>,
	pub(crate) styles: Vec<LayoutStyle>,
	pub(crate) caches: Vec<Cache>,
	pub(crate) layouts: Vec<NodeLayout>,
	/// Layout children (`Place::ChildOf`), read directly by Taffy's tree traversal traits.
	pub(crate) children: Vec<Vec<NodeId>>,
	/// Out-of-flow (`position: absolute`) children hoisted to their containing block; populated
	/// only for nodes whose `NodeLayout::has_hoisted` is true.
	pub(crate) hoisted: HashMap<NodeId, Vec<NodeId>>,
	/// Cached CSS Grid track/item info for grid containers.
	pub(crate) detailed: HashMap<NodeId, DetailedLayoutInfo<String>>,
	/// The native views that the host could not measure when it was last asked to.
	pub(crate) unmeasured: Vec<NodeId>,
}

#[derive(Debug)]
pub(crate) struct Node {
	pub(crate) kind: NodeKind,
	place: Place,
	/// Overlay children (`Place::OverlayOf`), laid out independently from this node.
	overlay_children: Vec<NodeId>,
	/// Present on a list.
	list: Option<Box<List>>,
	/// Present on an image.
	image: Option<Box<Image>>,
	/// What pads the node beyond the padding that its props give it, which its style has added to
	/// that padding.
	padded: Option<Box<Padded>>,
	/// The border that the node's props give it, while it is an overlay, which its style gives no
	/// room.
	overlaid_border: Option<Box<Rect<LengthPercentage>>>,
	/// The id that names the node's frame, if it has one.
	tracks: Option<FrameId>,
	/// The node's props that can follow a frame.
	frame_props: FrameProps,
	/// Advances whenever content-affecting props, text, or `measure_again` invalidate measurement.
	pub(crate) content_version: u64,
}

impl Node {
	#[inline]
	pub(crate) fn is_measured(&self) -> bool {
		matches!(
			self.kind,
			NodeKind::Text | NodeKind::NativeView | NodeKind::TextInput
		)
	}
}

/// What pads a node beyond the padding that its props give it.
#[derive(Debug, Clone, Copy)]
struct Padded {
	/// The padding that the node's props give it.
	own: Rect<LengthPercentage>,
	/// The sides at which the safe area pads the node.
	safe_area: Sides,
	keyboard: bool,
}

/// Where a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
	/// Outside every node. The root is, and so is a node that showed a row until the host let go
	/// of it. A batch leaves no other node there.
	Nowhere,
	ChildOf(NodeId),
	/// The node shows a row of the list, and is laid out on its own.
	RowOf(NodeId),
	/// The node is an overlay that is a child of the node, which the node's layout does not hold:
	/// it is laid out on its own, in the space the root is.
	OverlayOf(NodeId),
	/// The node is an overlay that is shown over the whole tree, in no node of it, and is laid out
	/// as any overlay is.
	OverTree,
}

/// What the tree keeps of a list.
#[derive(Debug, Default)]
struct List {
	/// How many rows the list has.
	count: u32,
	rows: Rows,
	/// Whether the list lays its rows out side by side, as its `ListAxis` prop says.
	horizontal: bool,
	/// Whether the list lays each of its rows out at the list's size, as its `ListPaged` prop says.
	paged: bool,
	lengths: ListLengths,
	/// How long the list's rows were together when the list was last laid out as long as they are,
	/// with the gaps between them and the list's padding along it, in pixels.
	rows_length: f32,
}

impl List {
	fn new(density: f32) -> Self {
		let mut list = Self::default();
		let estimate = PropId::RowHeightEstimate.default_value();
		list.lengths.set(&estimate, density);
		list
	}
}

/// The lengths that a list's props give its rows, in the whole pixels that the host gives each.
#[derive(Debug, Default)]
struct ListLengths {
	/// How long a row is taken to be while no row has a node.
	row_estimate: f32,
	/// How far the rows are from the edges of the list.
	across_start: f32,
	across_end: f32,
	along_start: f32,
	along_end: f32,
	/// How far apart the rows are.
	gap: f32,
}

impl ListLengths {
	/// Takes what `prop` says if it is one of these lengths.
	fn set(&mut self, prop: &Prop<'_>, density: f32) {
		let pixels = |dp: f32| (dp * density).round();
		match *prop {
			Prop::RowHeightEstimate(dp) => self.row_estimate = pixels(dp).max(1.),
			Prop::ListContentPaddingStart(dp) => self.across_start = pixels(dp),
			Prop::ListContentPaddingEnd(dp) => self.across_end = pixels(dp),
			Prop::ListContentPaddingAlongStart(dp) => self.along_start = pixels(dp),
			Prop::ListContentPaddingAlongEnd(dp) => self.along_end = pixels(dp),
			Prop::ListItemGap(dp) => self.gap = pixels(dp),
			_ => {}
		}
	}
}

/// What the tree keeps of an image.
#[derive(Debug)]
struct Image {
	/// The width and the height that the node's props give it. The node's style has
	/// [`size`](Self::size) for them.
	styled: taffy::Size<Dimension>,
	/// The size of the image that the host shows, in pixels, once the host has loaded it.
	loaded: Option<Size<f32>>,
}

/// Effective style snapshot taken lazily on the first layout-affecting prop in a `SetProps` op.
struct StyleEdit {
	old_style: LayoutStyle,
	pads_safe_area: Sides,
	avoids_keyboard: bool,
	overlays_border: bool,
}

/// Tracks lazy style editing during a single `SetProps` pass so visual-only updates avoid
/// touching `LayoutStyle` or dirtying Taffy.
struct RestyleState {
	style_edit: Option<StyleEdit>,
	content_changed: bool,
	tracks_changed: bool,
	follows_changed: bool,
}

impl RestyleState {
	fn new() -> Self {
		Self {
			style_edit: None,
			content_changed: false,
			tracks_changed: false,
			follows_changed: false,
		}
	}

	/// Snapshots the node's effective style and restores its raw prop-backed `size`, `padding`,
	/// and `border` once before the first layout-affecting prop mutates `style`.
	fn begin_style_edit(&mut self, node: &Node, style: &mut LayoutStyle) -> &mut StyleEdit {
		self.style_edit.get_or_insert_with(|| {
			let old_style = *style;
			if let Some(image) = &node.image {
				style.size = image.styled;
			}
			let mut pads_safe_area = Sides::NONE;
			let mut avoids_keyboard = false;
			if let Some(padded) = node.padded.as_deref() {
				style.padding = padded.own;
				pads_safe_area = padded.safe_area;
				avoids_keyboard = padded.keyboard;
			}
			let mut overlays_border = false;
			if let Some(border) = node.overlaid_border.as_deref() {
				style.border = *border;
				overlays_border = true;
			}
			StyleEdit {
				old_style,
				pads_safe_area,
				avoids_keyboard,
				overlays_border,
			}
		})
	}
}

impl LayoutTree {
	/// Creates an empty tree for a screen with `density` device pixels to the dp.
	#[must_use]
	pub fn new(density: f32) -> Self {
		Self {
			nodes: Nodes::default(),
			root: None,
			density,
			safe_area: Insets::default(),
			keyboard: 0.,
			values: Values::default(),
			displaced: Vec::new(),
			laid_out: Vec::new(),
			overlays: Vec::new(),
			restores: Vec::new(),
			trackers: Vec::new(),
			followers: Vec::new(),
			inferring: Vec::new(),
			named: HashMap::new(),
			sources: Vec::new(),
			outer_follows: Vec::new(),
			resolved: Vec::new(),
			next_measure_version: 0,
		}
	}

	/// Applies every op of `batch`.
	///
	/// When this returns `Ok`, the host can apply the same ops in the same order to its views
	/// without checking them. Every op kept to these rules:
	///
	/// - An op names a node that exists, and `Create` one that does not. A new id is a freed one
	///   or the next unused one, so ids stay dense.
	/// - `SetChildren` is given to a node that is not a text, a list, an SVG, a native view or a
	///   text input. Each child has no parent and shows no row at that moment (the node's old children
	///   are let go first), is not the root, and is not above the node.
	/// - `SetRoot` names a node that has no parent and shows no row.
	/// - `ShowOverlay` names an overlay that has no parent, shows no row and is not the root. No
	///   later op gives it one.
	/// - `Delete` names a node that has no parent, shows no row and is not the root. Its children
	///   and the nodes of its rows are let go, so a host detaches them from the view it drops.
	/// - `ScrollTo` and `AnimateScrollTo` name a node that scrolls, and `SetText` a text input.
	///   `ScrollToNode` names a node that scrolls, and one inside it that is laid out with it.
	/// - `ListSplice` and `ListRows` name a list, and rows that the list has. A node that showed a
	///   row which `ListSplice` removes, or which `ListRows` gives to another node, is let go.
	///   Each node that `ListRows` gives a row to is one that could be made a child of the list.
	/// - `ListScrollTo` and `ListReveal` name a list, and a row that the list has or the one after
	///   its last.
	///   `ListScrollToStart` names a list, and so do `ListScrollBy`, `ListPauseFollowing` and
	///   `ListRefreshed`.
	/// - `CreateValue` names a value that does not exist, and the other value ops, each binding,
	///   `ScrollValues`, `PressValues`, `Drag`, `DragAcross` and `Pinch` values that do.
	///   `ScrollValues` names only scroll-linked values, `PressValues` only press-linked ones, and
	///   `Drag`, `DragAcross` and `Pinch` only free ones.
	///   `DeleteValue` names a value that no prop names. A prop names no value once it is set to
	///   another or reset, or its node is deleted.
	///
	/// And at the end of the batch every node is the root, has a parent, shows a row or is an
	/// overlay that `ShowOverlay` named, apart from the nodes that the host [let go of](Self::release_row).
	///
	/// It then decides which frame each prop that follows one takes its length from, as
	/// [`resolve_frame_lengths`](Self::resolve_frame_lengths) says, and keeps each prop that
	/// stopped following one for [`unfollow_frame_lengths`](Self::unfollow_frame_lengths).
	///
	/// # Errors
	///
	/// Fails at the first op that breaks a rule, or at the end of the batch if a node is left
	/// outside the tree. Ops before the failure stay applied, so the tree must not be used again.
	///
	/// # Panics
	///
	/// May panic if an earlier call failed.
	pub fn apply(&mut self, batch: &Batch<'_>) -> Result<(), ApplyError> {
		self.laid_out.clear();
		for op in batch.ops() {
			match op {
				Op::Create { node, kind } => self.create(node, kind)?,
				Op::Delete { node } => self.delete(node)?,
				Op::SetProps { node, props } => self.set_props(node, props)?,
				Op::SetChildren { node, children } => self.set_children(node, children)?,
				Op::SetRoot { node } => self.set_root(node)?,
				Op::ShowOverlay { node } => self.show_overlay(node)?,
				Op::Focus { node }
				| Op::Blur { node }
				| Op::FinishActivity { node }
				| Op::AttachAgain { node }
				| Op::HideKeyboard { node }
				| Op::Announce { node, .. }
				| Op::RequestFrame { node }
				| Op::RequestDrawn { node }
				| Op::SetSystemBarIcons { node, .. }
				| Op::Enter { node, .. } => {
					self.nodes.get(node)?;
				}
				Op::ScrollTo { node, .. } | Op::AnimateScrollTo { node, .. } => {
					self.check_scroll(node)?;
				}
				Op::ScrollToNode { node, target, .. } => self.check_scroll_to_node(node, target)?,
				Op::SetText { node, .. } => self.set_text(node)?,
				Op::ListSplice {
					node,
					start,
					removed,
					inserted,
					..
				} => self.list_splice(node, start, removed, inserted)?,
				Op::ListRows { node, start, rows } => self.list_rows(node, start, rows)?,
				Op::ListMove { node, from, to, .. } => self.list_move(node, from, to)?,
				Op::ListScrollTo { node, row, .. }
				| Op::ListAnimateScrollTo { node, row, .. }
				| Op::ListReveal { node, row, .. }
				| Op::ListAnimateReveal { node, row, .. } => self.check_list_row(node, row)?,
				Op::ListScrollToStart { node, .. }
				| Op::ListPauseFollowing { node, .. }
				| Op::ListScrollBy { node, .. }
				| Op::ListRefreshed { node } => {
					self.nodes.list_mut(node)?;
				}
				Op::ListWanted { node, start, end } => self.check_list_wanted(node, start, end)?,
				Op::CreateValue { value, source, .. } => self.values.create(value, source)?,
				Op::DeleteValue { value } => self.values.delete(value)?,
				Op::SetValue { value, .. }
				| Op::ObserveValue { value, .. }
				| Op::AnimateValue { value, .. } => {
					self.values.get(value)?;
				}
			}
		}
		self.finish_apply()
	}

	/// Applies a wire batch in a single pass directly from `reader`, fast-skipping non-layout
	/// prop payloads (`DisplayList`, `TextRuns`, strings, visual/paint props) while enforcing the
	/// same tree, list, driven-value, and frame-following invariants as [`apply`](Self::apply).
	///
	/// # Errors
	///
	/// Fails if an op fails wire decoding or breaks a tree rule. Ops before the failure stay
	/// applied, so the tree must not be used again.
	///
	/// # Panics
	///
	/// May panic if an earlier call failed.
	pub fn apply_stream(&mut self, mut reader: BatchReader<'_>) -> Result<(), ApplyStreamError> {
		self.laid_out.clear();
		while let Some(op) = reader.next_op()? {
			match op {
				StreamOp::Create { node, kind } => self.create(node, kind)?,
				StreamOp::Delete { node } => self.delete(node)?,
				StreamOp::SetProps { node, mut props } => {
					self.set_props_stream(node, &mut props)?;
				}
				StreamOp::SetChildren { node, children } => self.set_children(node, children)?,
				StreamOp::SetRoot { node } => self.set_root(node)?,
				StreamOp::ShowOverlay { node } => self.show_overlay(node)?,
				StreamOp::Focus { node }
				| StreamOp::Blur { node }
				| StreamOp::FinishActivity { node }
				| StreamOp::AttachAgain { node }
				| StreamOp::HideKeyboard { node }
				| StreamOp::Announce { node }
				| StreamOp::RequestFrame { node }
				| StreamOp::RequestDrawn { node }
				| StreamOp::SetSystemBarIcons { node }
				| StreamOp::Enter { node } => {
					self.nodes.get(node)?;
				}
				StreamOp::ScrollTo { node } | StreamOp::AnimateScrollTo { node } => {
					self.check_scroll(node)?;
				}
				StreamOp::ScrollToNode { node, target } => {
					self.check_scroll_to_node(node, target)?;
				}
				StreamOp::SetText { node } => self.set_text(node)?,
				StreamOp::ListSplice {
					node,
					start,
					removed,
					inserted,
				} => self.list_splice(node, start, removed, inserted)?,
				StreamOp::ListRows { node, start, rows } => self.list_rows(node, start, rows)?,
				StreamOp::ListMove { node, from, to } => self.list_move(node, from, to)?,
				StreamOp::ListScrollTo { node, row }
				| StreamOp::ListAnimateScrollTo { node, row }
				| StreamOp::ListReveal { node, row }
				| StreamOp::ListAnimateReveal { node, row } => self.check_list_row(node, row)?,
				StreamOp::ListScrollToStart { node }
				| StreamOp::ListPauseFollowing { node }
				| StreamOp::ListScrollBy { node }
				| StreamOp::ListRefreshed { node } => {
					self.nodes.list_mut(node)?;
				}
				StreamOp::ListWanted { node, start, end } => {
					self.check_list_wanted(node, start, end)?;
				}
				StreamOp::CreateValue { value, source } => self.values.create(value, source)?,
				StreamOp::DeleteValue { value } => self.values.delete(value)?,
				StreamOp::SetValue { value }
				| StreamOp::ObserveValue { value }
				| StreamOp::AnimateValue { value } => {
					self.values.get(value)?;
				}
			}
		}
		self.finish_apply()?;
		Ok(())
	}

	fn finish_apply(&mut self) -> Result<(), ApplyError> {
		for node in self.displaced.drain(..) {
			if self.root != Some(node)
				&& let Some(Node {
					place: Place::Nowhere,
					..
				}) = self.nodes.slot(node)
			{
				return Err(ApplyError::Detached { node });
			}
		}
		self.refollow();
		Ok(())
	}

	fn check_scroll(&self, node: NodeId) -> Result<(), ApplyError> {
		let kind = self.nodes.get(node)?.kind;
		if !kind.scrolls() {
			return Err(ApplyError::NotAScroll { node, kind });
		}
		Ok(())
	}

	fn check_scroll_to_node(&self, node: NodeId, target: NodeId) -> Result<(), ApplyError> {
		self.check_scroll(node)?;
		self.nodes.get(target)?;
		if !self
			.nodes
			.laid_out_with(target)
			.skip(1)
			.any(|around| around == node)
		{
			return Err(ApplyError::NotInScroll { node, target });
		}
		Ok(())
	}

	fn set_text(&mut self, node: NodeId) -> Result<(), ApplyError> {
		let entry = self.nodes.get_mut(node)?;
		let kind = entry.kind;
		if kind != NodeKind::TextInput {
			return Err(ApplyError::NotATextInput { node, kind });
		}
		entry.content_version = next_version(&mut self.next_measure_version);
		self.nodes.mark_dirty(node);
		Ok(())
	}

	fn list_move(&mut self, node: NodeId, from: u32, to: u32) -> Result<(), ApplyError> {
		let list = self.nodes.list_mut(node)?;
		if from >= list.count || to >= list.count {
			return Err(ApplyError::RowsOutOfRange { node });
		}
		list.rows.move_row(from, to);
		Ok(())
	}

	fn check_list_row(&mut self, node: NodeId, row: u32) -> Result<(), ApplyError> {
		if row > self.nodes.list_mut(node)?.count {
			return Err(ApplyError::RowsOutOfRange { node });
		}
		Ok(())
	}

	fn check_list_wanted(&mut self, node: NodeId, start: u32, end: u32) -> Result<(), ApplyError> {
		if start > end || end > self.nodes.list_mut(node)?.count {
			return Err(ApplyError::RowsOutOfRange { node });
		}
		Ok(())
	}

	/// Records that the host has let go of `row`, a node it was given for a row of `list`: the
	/// node shows no row from here on. The engine then deletes it, or gives it a row again.
	///
	/// # Panics
	///
	/// Panics if `row` does not show a row of `list`, and may panic if an earlier
	/// [`apply`](Self::apply) failed.
	pub fn release_row(&mut self, list: NodeId, row: NodeId) {
		let rows = self.nodes.live_mut(list).list.as_mut();
		let released = rows.and_then(|list| list.rows.remove(row));
		assert!(released.is_some(), "a host lets go of a row it was given");
		self.nodes.live_mut(row).place = Place::Nowhere;
	}

	/// Records that the host shows an image in the image node `node`. `size` is that of the image
	/// in its own pixels, each of which the node gives a dp, as GPUI gives each a pixel of its own.
	///
	/// The node is then as wide as the image if its props leave its width auto, and as high as
	/// the image if they leave its height auto. If they give one of the two as a length in dp, the
	/// other that is auto keeps the image's ratio to that length. The node loses the size when a
	/// batch gives it an `ImageSource`, set or reset: the host has not loaded that image yet.
	///
	/// An image with no size of its own, like a color, gives the node none. A host has such an
	/// image as one whose width or height is not positive.
	///
	/// Returns whether that gives the node's style another width or height, which is when the tree
	/// is to be laid out again.
	///
	/// # Panics
	///
	/// Panics if `node` is not an image node, and may panic if an earlier [`apply`](Self::apply)
	/// failed.
	pub fn set_image_size(&mut self, node: NodeId, size: Size<f32>) -> bool {
		let density = self.density;
		let index = slot_index(node);
		let entry = self.nodes.live_mut(node);
		let image = entry.image.as_deref_mut();
		let image = image.expect("a host loads an image only for an image node");
		let loaded = (size.width > 0. && size.height > 0.).then_some(Size {
			width: size.width * density,
			height: size.height * density,
		});
		let before = image.size();
		image.loaded = loaded;
		let size = image.size();
		if size == before {
			return false;
		}
		self.nodes.styles[index].size = size;
		self.nodes.mark_dirty(node);
		true
	}

	/// Records how far the system bars and the display cutout cover the host's view at each
	/// edge, in pixels, which the nodes that are padded by the safe area add to their padding.
	///
	/// Returns whether that pads a node differently, which is when the tree is to be laid out
	/// again.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn set_safe_area(&mut self, safe_area: Insets) -> bool {
		if safe_area == self.safe_area {
			return false;
		}
		self.safe_area = safe_area;
		self.pad_again(|padded| !padded.safe_area.is_empty())
	}

	/// Records how far up from the bottom of the host's view the keyboard covers it, in pixels,
	/// which the nodes that avoid the keyboard add to their bottom padding where that is more than
	/// the safe area they are padded by at their bottom.
	///
	/// Returns whether that pads a node differently, which is when the tree is to be laid out
	/// again.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn set_keyboard(&mut self, keyboard: f32) -> bool {
		if keyboard.total_cmp(&self.keyboard).is_eq() {
			return false;
		}
		self.keyboard = keyboard;
		self.pad_again(|padded| padded.keyboard)
	}

	/// Pads again each node that `by` says is padded by what changed, and returns whether that
	/// pads one differently.
	fn pad_again(&mut self, by: impl Fn(Padded) -> bool) -> bool {
		let mut padded_anew = false;
		let len = self.nodes.meta.len();
		for index in 0..len {
			let Some(node) = self.nodes.meta[index].as_ref() else {
				continue;
			};
			let Some(padded) = node.padded.as_deref().copied().filter(|&padded| by(padded)) else {
				continue;
			};
			let padding = padding(padded, self.safe_area, self.keyboard);
			if self.nodes.styles[index].padding == padding {
				continue;
			}
			self.nodes.styles[index].padding = padding;
			let id = NodeId(u32::try_from(index).expect("node index fits in u32"));
			self.nodes.mark_dirty(id);
			padded_anew = true;
		}
		padded_anew
	}

	/// Lays the node `node` out with `prop` as a batch that sets it would: its padding adds to what
	/// pads the node beyond its props, and an image node's size is the image's where `prop` leaves
	/// it auto. A prop bound to a value stays bound.
	///
	/// A host shows each step of a layout prop that it moves on its own, as a transition does,
	/// this way, and each value of one that is bound to a value. A batch that sets or resets the
	/// prop replaces what was shown, the batch that gives it the target it moves to as well, so the
	/// host shows its step again after each such batch. A batch that binds it keeps what the layout
	/// has until the host shows the binding's value.
	///
	/// The node can be gone: while a host gives a batch to its views, the view of a node that the
	/// batch deletes can still show a prop.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn show(&mut self, node: NodeId, prop: Prop<'_>) {
		if self.nodes.slot(node).is_some() {
			let mut state = RestyleState::new();
			self.apply_style_prop(node, prop, &mut state);
			self.finish_restyle(node, &state);
		}
	}

	/// Records that what the node `node` shows has changed size, so that the next layout measures
	/// it again if it is measured.
	///
	/// The node can be gone: while a host gives a batch to its views, the view of a node that the
	/// batch deletes can still say this.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn measure_again(&mut self, node: NodeId) {
		if let Some(entry) = self.nodes.slot_mut(node) {
			entry.content_version = next_version(&mut self.next_measure_version);
			list(&mut self.nodes.unmeasured, node, false);
			self.nodes.mark_dirty(node);
		}
	}

	/// Lays the tree out in `available` pixels. An axis with `None` is unbounded, and the tree
	/// takes the size of its content along it. The rows of a list are not laid out with it, but
	/// for those of a list that is [as long as they are](PropId::ListInfersLength), which are laid
	/// out as [`compute_row`](Self::compute_row) does.
	///
	/// Each overlay that has a place, in a row or not, is then laid out on its own in the same
	/// space, as large as that space along each axis that is bounded: its parent's layout does not
	/// hold it, and its props do not size it.
	///
	/// `measure` is called for each text, native view and text input node whose layout is out of
	/// date, often more than once with different constraints, unless the layout has decided both
	/// its width and its height. It returns the size of the node's content in pixels, without the
	/// node's padding.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn compute(
		&mut self, available: Size<Option<f32>>,
		mut measure: impl FnMut(NodeId, Size<Constraint>) -> Size<f32>,
	) {
		self.compute_measured(available, |node, constraints| measure(node.id, constraints));
	}

	/// Lays the tree out as [`compute`](Self::compute) does, passing each measured node's kind and
	/// content revision so callers can cache measurements with [`MeasureCache`](crate::MeasureCache).
	///
	/// A native view that cannot be measured yet is not a number wide and high. It takes no room
	/// until it is [measured again](Self::measure_again), and a list that is as long as its rows
	/// takes the row it is in to be as long as the others are on average.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn compute_measured(
		&mut self, available: Size<Option<f32>>,
		mut measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
	) {
		let Self {
			nodes,
			root,
			laid_out,
			overlays,
			inferring,
			..
		} = self;
		laid_out.clear();
		let Some(root) = *root else {
			return;
		};
		let available_space = |length: Option<f32>| {
			length.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite)
		};
		let available = taffy::Size {
			width: available_space(available.width),
			height: available_space(available.height),
		};
		lay_out(nodes, inferring, root, available, &mut measure);
		list_laid_out(nodes, laid_out, root);
		for &overlay in &*overlays {
			if let Place::OverlayOf(_) | Place::OverTree = nodes.live(overlay).place {
				lay_out(nodes, inferring, overlay, available, &mut measure);
				list_laid_out(nodes, laid_out, overlay);
			}
		}
	}

	/// Lays out `row`, a node that shows a row of a list, and the nodes inside it, in a space
	/// `across` pixels long across the list: as wide as that if the list lays its rows out one
	/// under another, and as tall as that if it lays them out side by side. The row and its
	/// margins are that long across the list unless its style gives it a width, or a height, and
	/// the row is as long along the list as its content. A row of a pager is laid out in the
	/// list's length along it too, which its style can take with a size of 100%. `measure` is
	/// called as for [`compute`](Self::compute).
	///
	/// The row's frame is inside its top and left margins, moved by its insets. Returns the length
	/// that the row takes along the list, in whole pixels: that of its frame and of its margins at
	/// either end of it, and none if that is less than none or the row is not displayed.
	///
	/// # Panics
	///
	/// Panics if `row` shows no row, and may panic if an earlier [`apply`](Self::apply) failed.
	pub fn compute_row(
		&mut self, row: NodeId, across: f32,
		mut measure: impl FnMut(NodeId, Size<Constraint>) -> Size<f32>,
	) -> f32 {
		self.compute_row_measured(row, across, |node, constraints| {
			measure(node.id, constraints)
		})
	}

	/// Lays out a list row as [`compute_row`](Self::compute_row) does, passing each measured node's
	/// kind and content revision so callers can cache measurements with
	/// [`MeasureCache`](crate::MeasureCache).
	///
	/// # Panics
	///
	/// Panics if `row` shows no row, and may panic if an earlier [`apply`](Self::apply) failed.
	pub fn compute_row_measured(
		&mut self, row: NodeId, across: f32,
		mut measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
	) -> f32 {
		let along = lay_out_row(&mut self.nodes, &self.inferring, row, across, &mut measure);
		self.laid_out.clear();
		list_laid_out(&self.nodes, &mut self.laid_out, row);
		along
	}

	/// The frame of every node that was last laid out: by [`compute`](Self::compute), the root
	/// and the nodes inside it and then each overlay and the nodes inside it, and by
	/// [`compute_row`](Self::compute_row), the node of the row and those inside it but its
	/// overlays. A node comes after the node it is a child of. A frame is relative to the node it
	/// is a child of, and an overlay's to the space it was laid out in. A batch that is applied
	/// leaves no node laid out.
	///
	/// A node inside a `Display::None` subtree has an empty frame.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn frames(&self) -> impl Iterator<Item = (NodeId, Frame)> {
		self.laid_out.iter().map(|&id| {
			let layout = &self.nodes.layouts[slot_index(id)].final_layout;
			let frame = Frame {
				x: layout.location.x,
				y: layout.location.y,
				width: layout.size.width,
				height: layout.size.height,
			};
			(id, frame)
		})
	}

	/// The size of what each node that scrolls has to show, for the nodes that were last laid
	/// out, in the order of [`frames`](Self::frames): from the node's top left corner to the far
	/// edges of its children, and its padding and its border past them. The node scrolls by what
	/// that is larger than its frame.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn content_sizes(&self) -> impl Iterator<Item = (NodeId, Size<f32>)> {
		let laid_out = self.laid_out.iter();
		let scrolling = laid_out
			.map(|&id| (id, self.nodes.live(id)))
			.filter(|(_, node)| node.kind.scrolls());
		scrolling.map(|(id, _)| {
			let index = slot_index(id);
			let (mut right, mut bottom) = (0_f32, 0_f32);
			for &child in &self.nodes.children[index] {
				let child = &self.nodes.layouts[slot_index(child)].final_layout;
				right = right.max(child.location.x + child.size.width);
				bottom = bottom.max(child.location.y + child.size.height);
			}
			let taffy::Layout {
				padding, border, ..
			} = self.nodes.layouts[index].final_layout;
			let size = Size {
				width: right + padding.right + border.right,
				height: bottom + padding.bottom + border.bottom,
			};
			(id, size)
		})
	}

	/// How far in from each edge of its frame each native view and text input node that was last
	/// laid out shows what it holds, which is as far as its padding and its border reach, in the
	/// order of [`frames`](Self::frames). What it holds is measured in what is left.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn insets(&self) -> impl Iterator<Item = (NodeId, Insets)> {
		let laid_out = self.laid_out.iter();
		let inset = laid_out
			.map(|&id| (id, self.nodes.live(id)))
			.filter(|(_, node)| matches!(node.kind, NodeKind::NativeView | NodeKind::TextInput));
		inset.map(|(id, _)| {
			let taffy::Layout {
				padding, border, ..
			} = self.nodes.layouts[slot_index(id)].final_layout;
			let insets = Insets {
				top: padding.top + border.top,
				right: padding.right + border.right,
				bottom: padding.bottom + border.bottom,
				left: padding.left + border.left,
			};
			(id, insets)
		})
	}

	/// Passes each prop that the batches applied since the last call stopped from following a
	/// frame, while it showed another value than its own, to `shown` with its own value. A host
	/// shows them as it shows the batch's own changes, before it lays the tree out.
	///
	/// Which frame a prop follows, if any, is decided as each batch is applied, from the tree
	/// alone, as [`resolve_frame_lengths`](Self::resolve_frame_lengths) says.
	pub fn unfollow_frame_lengths(&mut self, mut shown: impl FnMut(NodeId, Prop<'static>)) {
		for (node, prop) in self.restores.drain(..) {
			shown(node, prop);
		}
	}

	/// Resolves the length of each prop that follows a frame on the nodes that were last laid out,
	/// and of each prop in a row that follows a frame outside its row, and passes each prop whose
	/// value changed with it to `shown`, with the value the host shows it at from then on, as it
	/// would show a value from a batch.
	///
	/// A prop follows the frame of the node that its id names: of the nodes laid out with it, by
	/// the same [`compute`](Self::compute) or [`compute_row`](Self::compute_row) and inside the
	/// same root, overlay or row, the last in tree order whose
	/// [`TrackedFrame`](PropId::TrackedFrame) is that id. A `Width` or `Height` that a prop in a
	/// row or an overlay takes from a frame that no node in the row or the overlay names is of the
	/// frame that the id names where the row's list, or the node the overlay is a child of, is
	/// laid out, and so on out, as it was last laid out. A layout prop, `Width`, `Height` or a
	/// padding, follows it only where its length can move no frame that an id names: the prop's
	/// node or a node around it is absolutely positioned, or the frame is outside its row or
	/// overlay, and the nearest such node, or else the row or the overlay, neither is nor holds a
	/// node that an id names. A prop that follows no frame shows its own value.
	///
	/// A host that shows a layout prop at once lays the tree out again and resolves again. That
	/// layout moves no frame that an id names, so the second resolution shows no layout prop: only
	/// drawn props, whose node's left edge it moved.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn resolve_frame_lengths(&mut self, mut shown: impl FnMut(NodeId, Prop<'static>)) {
		let Self {
			nodes,
			root,
			density,
			laid_out,
			outer_follows,
			resolved,
			..
		} = self;
		resolved.clear();
		for &reader in &*laid_out {
			for (index, followed) in nodes.live(reader).frame_props.follows().iter().enumerate() {
				if let Some(source) = followed.source {
					let length = nodes.followed_length(reader, source, &followed.from, *density);
					resolved.push((reader, index, length));
				}
			}
		}
		// A row that the host let go of until the next batch is no longer under the root.
		let shown_rows = outer_follows
			.iter()
			.filter(|&&(reader, _)| nodes.is_shown(reader, *root));
		for &(reader, index) in shown_rows {
			let followed = &nodes.live(reader).frame_props.follows()[index];
			let source = followed
				.source
				.expect("a prop that follows a frame outside its row or overlay follows one");
			let length = nodes.followed_length(reader, source, &followed.from, *density);
			resolved.push((reader, index, length));
		}
		for &(reader, index, length) in &*resolved {
			if let Some(prop) = nodes.live_mut(reader).frame_props.show(index, Some(length)) {
				shown(reader, prop);
			}
		}
	}

	/// Decides, once a batch is applied, which frame each prop that follows one takes its length
	/// from, and has each that takes it from none show its own value.
	fn refollow(&mut self) {
		let Self {
			nodes,
			restores,
			trackers,
			followers,
			named,
			sources,
			outer_follows,
			values,
			..
		} = self;
		if trackers.is_empty() && followers.is_empty() && values.ranges_mut().is_empty() {
			outer_follows.clear();
			return;
		}
		named.clear();
		for &id in &*trackers {
			let frame = nodes.live(id).tracks.expect("each tracker tracks a frame");
			match named.entry((nodes.laid_out_in(id), frame)) {
				Entry::Vacant(entry) => {
					entry.insert(id);
				}
				Entry::Occupied(mut entry) => {
					if nodes.precedes(*entry.get(), id) {
						entry.insert(id);
					}
				}
			}
		}
		sources.clear();
		for &reader in &*followers {
			for (index, followed) in nodes.live(reader).frame_props.follows().iter().enumerate() {
				sources.push((
					reader,
					index,
					nodes.followed_source(named, reader, followed),
				));
			}
		}
		outer_follows.clear();
		for &(reader, index, source) in &*sources {
			if source.is_some_and(|source| nodes.laid_out_in(source) != nodes.laid_out_in(reader)) {
				outer_follows.push((reader, index));
			}
			if let Some(own) = nodes
				.live_mut(reader)
				.frame_props
				.follow_source(index, source)
			{
				restores.push((reader, own));
			}
		}
		values.refollow(|reader, from| {
			nodes
				.named_source(named, reader, from)
				.map(|(source, _)| source)
		});
	}

	/// Resolves the length that the range of each driven value that follows a frame goes to, from
	/// the frame of the node that its id names for the node whose scrolls move the value, as
	/// [`resolve_frame_lengths`](Self::resolve_frame_lengths) has it for a drawn prop of that
	/// node, and passes each value whose length changed to `ranged`, with that node and the length. A value is resolved
	/// only once both nodes are laid out, by the last layout if the frame is in the same root,
	/// overlay or row. A value that follows no frame keeps the length it had.
	///
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn resolve_value_ranges(&mut self, mut ranged: impl FnMut(ValueId, NodeId, f32)) {
		let Self {
			nodes,
			root,
			density,
			laid_out,
			values,
			..
		} = self;
		for range in values.ranges_mut() {
			let (Some(reader), Some(source)) = (range.reader, range.source) else {
				continue;
			};
			let laid_out_now = if nodes.laid_out_in(source) == nodes.laid_out_in(reader) {
				laid_out.contains(&reader)
			} else {
				nodes.is_shown(reader, *root)
			};
			if !laid_out_now {
				continue;
			}
			let length = nodes.followed_length(reader, source, &range.from, *density);
			if range.show(length) {
				ranged(range.value, reader, length);
			}
		}
	}

	fn create(&mut self, id: NodeId, kind: NodeKind) -> Result<(), ApplyError> {
		let index = slot_index(id);
		if index > self.nodes.meta.len() {
			return Err(ApplyError::SparseId { node: id });
		}
		if index < self.nodes.meta.len() && self.nodes.meta[index].is_some() {
			return Err(ApplyError::Exists { node: id });
		}
		let mut style = LayoutStyle::DEFAULT;
		if kind == NodeKind::Overlay {
			style.size = OVERLAY_SIZE;
			self.overlays.push(id);
		}
		let node = Node {
			kind,
			place: Place::Nowhere,
			overlay_children: Vec::new(),
			list: (kind == NodeKind::List).then(|| Box::new(List::new(self.density))),
			image: (kind == NodeKind::Image).then(|| {
				Box::new(Image {
					styled: LayoutStyle::DEFAULT.size,
					loaded: None,
				})
			}),
			padded: None,
			overlaid_border: None,
			tracks: None,
			frame_props: FrameProps::default(),
			content_version: next_version(&mut self.next_measure_version),
		};
		if index == self.nodes.meta.len() {
			self.nodes.meta.push(Some(node));
			self.nodes.styles.push(style);
			self.nodes.caches.push(Cache::new());
			self.nodes.layouts.push(NodeLayout::new());
			self.nodes.children.push(Vec::new());
		} else {
			self.nodes.meta[index] = Some(node);
			self.nodes.styles[index] = style;
			self.nodes.caches[index] = Cache::new();
			self.nodes.layouts[index] = NodeLayout::new();
			self.nodes.children[index].clear();
		}
		self.displaced.push(id);
		Ok(())
	}

	fn delete(&mut self, id: NodeId) -> Result<(), ApplyError> {
		let index = slot_index(id);
		let slot = self.nodes.meta.get_mut(index);
		let node = slot
			.and_then(Option::take)
			.ok_or(ApplyError::Missing { node: id })?;
		if !matches!(node.place, Place::Nowhere | Place::OverTree) || self.root == Some(id) {
			return Err(ApplyError::DeletedInUse { node: id });
		}
		if self.nodes.layouts[index].has_hoisted {
			self.nodes.layouts[index].has_hoisted = false;
			self.nodes.hoisted.remove(&id);
		}
		if !self.nodes.detailed.is_empty() {
			self.nodes.detailed.remove(&id);
		}
		let rows = node.list.iter().flat_map(|list| list.rows.iter());
		let inside = self.nodes.children[index]
			.iter()
			.copied()
			.chain(node.overlay_children.iter().copied())
			.chain(rows.map(|(_, row)| row));
		for inside in inside {
			self.nodes.meta[slot_index(inside)]
				.as_mut()
				.expect("the tree links only to nodes that exist")
				.place = Place::Nowhere;
			self.displaced.push(inside);
		}
		self.nodes.children[index].clear();
		if node.kind == NodeKind::Overlay {
			self.overlays.retain(|&overlay| overlay != id);
		}
		self.restores.retain(|&(restored, _)| restored != id);
		list(&mut self.trackers, id, false);
		list(&mut self.followers, id, false);
		list(&mut self.inferring, id, false);
		list(&mut self.nodes.unmeasured, id, false);
		self.values.forget(id);
		Ok(())
	}

	fn set_props(&mut self, id: NodeId, props: Props<'_>) -> Result<(), ApplyError> {
		let kind = self.nodes.get(id)?.kind;
		let mut state = RestyleState::new();
		for change in props {
			match change {
				PropChange::Set(prop) => self.apply_set_prop(id, kind, prop, &mut state)?,
				PropChange::Reset(prop_id) => {
					self.values.clear_prop(id, prop_id);
					self.apply_non_value_prop(id, prop_id.default_value(), &mut state)?;
				}
				PropChange::Bind(binding) => {
					self.values.bind(id, binding.prop(), binding.value)?;
				}
			}
		}
		self.finish_set_props(id, &state);
		Ok(())
	}

	fn set_props_stream(
		&mut self, id: NodeId, props: &mut PropReader<'_, '_>,
	) -> Result<(), ApplyStreamError> {
		let kind = self.nodes.get(id)?.kind;
		let index = slot_index(id);
		let mut state = RestyleState::new();
		while let Some(header) = props.next_header()? {
			match header {
				PropHeader::Set(prop_id) => match style::classify(prop_id) {
					StreamProp::Skip => {
						self.values.clear_prop(id, prop_id);
					}
					StreamProp::SkipContent => {
						self.values.clear_prop(id, prop_id);
						state.content_changed = true;
					}
					StreamProp::SkipImage => {
						self.values.clear_prop(id, prop_id);
						let (node, style) = self.nodes.live_and_style_mut(index);
						if node.image.is_some() {
							state.begin_style_edit(node, style);
							if let Some(image) = &mut node.image {
								image.loaded = None;
							}
						}
					}
					StreamProp::DecodeStyle => {
						let prop = props.read_value()?;
						self.values.clear_prop(id, prop_id);
						let density = self.density;
						let (node, style) = self.nodes.live_and_style_mut(index);
						if matches!(
							prop_id,
							PropId::Width
								| PropId::Height
								| PropId::PaddingTop
								| PropId::PaddingRight
								| PropId::PaddingBottom
								| PropId::PaddingLeft
						) {
							node.frame_props.change(
								id,
								PropChange::Set(prop),
								&mut self.restores,
							)?;
						}
						state.begin_style_edit(node, style);
						let effect = style::apply(style, prop, density);
						debug_assert_eq!(effect, Effect::Style);
					}
					StreamProp::Decode => {
						let prop = props.read_value()?;
						self.apply_set_prop(id, kind, prop, &mut state)?;
					}
				},
				PropHeader::Reset(prop_id) => {
					self.values.clear_prop(id, prop_id);
					match style::classify(prop_id) {
						StreamProp::Skip => {}
						StreamProp::SkipContent => {
							state.content_changed = true;
						}
						StreamProp::SkipImage => {
							let (node, style) = self.nodes.live_and_style_mut(index);
							if node.image.is_some() {
								state.begin_style_edit(node, style);
								if let Some(image) = &mut node.image {
									image.loaded = None;
								}
							}
						}
						StreamProp::DecodeStyle | StreamProp::Decode => {
							self.apply_non_value_prop(id, prop_id.default_value(), &mut state)?;
						}
					}
				}
				PropHeader::Bind { prop, value } => {
					self.values.bind(id, prop, value)?;
				}
			}
		}
		self.finish_set_props(id, &state);
		Ok(())
	}

	fn apply_set_prop(
		&mut self, id: NodeId, kind: NodeKind, prop: Prop<'_>, state: &mut RestyleState,
	) -> Result<(), ApplyError> {
		match prop {
			Prop::Drag(Some(drag)) | Prop::DragAcross(Some(drag)) => {
				if !drag.scrolls_content_at.allowed_on(kind) {
					return Err(ApplyError::ContentBoundOnScroll { node: id, kind });
				}
				self.values.change(id, PropChange::Set(prop))?;
				return Ok(());
			}
			Prop::Drag(None)
			| Prop::DragAcross(None)
			| Prop::ScrollValues(_)
			| Prop::PressValues(_)
			| Prop::Pinch(_)
			| Prop::BackValue(_) => {
				self.values.change(id, PropChange::Set(prop))?;
				return Ok(());
			}
			_ => self.values.clear_prop(id, prop.id()),
		}
		self.apply_non_value_prop(id, prop, state)
	}

	fn apply_non_value_prop(
		&mut self, id: NodeId, prop: Prop<'_>, state: &mut RestyleState,
	) -> Result<(), ApplyError> {
		match prop {
			Prop::TrackedFrame(frame) => {
				self.nodes.live_mut(id).tracks = frame;
				state.tracks_changed = true;
				return Ok(());
			}
			Prop::FrameLengths(_) => {
				self.nodes.live_mut(id).frame_props.change(
					id,
					PropChange::Set(prop),
					&mut self.restores,
				)?;
				state.follows_changed = true;
				return Ok(());
			}
			Prop::Width(_)
			| Prop::Height(_)
			| Prop::PaddingTop(_)
			| Prop::PaddingRight(_)
			| Prop::PaddingBottom(_)
			| Prop::PaddingLeft(_)
			| Prop::TranslateX(_)
			| Prop::TranslateY(_)
			| Prop::TranslateXRelativeTo(_)
			| Prop::TranslateYRelativeTo(_)
			| Prop::BorderGapLength(_)
			| Prop::ListRefreshOffset(_) => {
				self.nodes.live_mut(id).frame_props.change(
					id,
					PropChange::Set(prop),
					&mut self.restores,
				)?;
			}
			_ => {}
		}
		self.apply_style_prop(id, prop, state);
		Ok(())
	}

	fn apply_style_prop(&mut self, id: NodeId, prop: Prop<'_>, state: &mut RestyleState) {
		let density = self.density;
		let (node, style) = self.nodes.live_and_style_mut(slot_index(id));
		match prop {
			Prop::ListAxis(axis) => {
				if let Some(list) = &mut node.list {
					list.horizontal = axis == Axis::Horizontal;
				}
				return;
			}
			Prop::ListPaged(paged) => {
				if let Some(list) = &mut node.list {
					list.paged = paged;
				}
				return;
			}
			Prop::RowHeightEstimate(_)
			| Prop::ListContentPaddingStart(_)
			| Prop::ListContentPaddingEnd(_)
			| Prop::ListContentPaddingAlongStart(_)
			| Prop::ListContentPaddingAlongEnd(_)
			| Prop::ListItemGap(_) => {
				if let Some(list) = &mut node.list {
					list.lengths.set(&prop, density);
				}
				return;
			}
			Prop::SafeAreaPadding(pads) => {
				state.begin_style_edit(node, style).pads_safe_area = pads;
				return;
			}
			Prop::AvoidKeyboard(avoids) => {
				state.begin_style_edit(node, style).avoids_keyboard = avoids;
				return;
			}
			Prop::BorderOverlay(overlays) => {
				state.begin_style_edit(node, style).overlays_border = overlays;
				return;
			}
			Prop::ImageSource(_) => {
				if node.image.is_some() {
					state.begin_style_edit(node, style);
					if let Some(image) = &mut node.image {
						image.loaded = None;
					}
				}
				return;
			}
			_ => {}
		}
		match style::classify(prop.id()) {
			StreamProp::DecodeStyle => {
				state.begin_style_edit(node, style);
				let effect = style::apply(style, prop, density);
				debug_assert_eq!(effect, Effect::Style);
			}
			StreamProp::SkipContent => {
				state.content_changed = true;
			}
			StreamProp::Decode | StreamProp::SkipImage | StreamProp::Skip => {}
		}
	}

	fn finish_set_props(&mut self, id: NodeId, state: &RestyleState) {
		if state.tracks_changed {
			let tracks = self.nodes.live(id).tracks.is_some();
			list(&mut self.trackers, id, tracks);
		}
		if state.follows_changed {
			let follows = !self.nodes.live(id).frame_props.follows().is_empty();
			list(&mut self.followers, id, follows);
		}
		self.finish_restyle(id, state);
	}

	fn finish_restyle(&mut self, id: NodeId, state: &RestyleState) {
		let mut dirty = false;
		if let Some(edit) = &state.style_edit {
			let safe_area = self.safe_area;
			let keyboard = self.keyboard;
			let (node, style) = self.nodes.live_and_style_mut(slot_index(id));
			if let Some(image) = &mut node.image {
				image.styled = style.size;
				style.size = image.size();
			}
			if !edit.pads_safe_area.is_empty() || edit.avoids_keyboard {
				let next_padded = Padded {
					own: style.padding,
					safe_area: edit.pads_safe_area,
					keyboard: edit.avoids_keyboard,
				};
				style.padding = padding(next_padded, safe_area, keyboard);
				if let Some(padded) = &mut node.padded {
					**padded = next_padded;
				} else {
					node.padded = Some(Box::new(next_padded));
				}
			} else {
				node.padded = None;
			}
			if edit.overlays_border {
				let border = style.border;
				style.border = Rect::zero();
				if let Some(overlaid) = &mut node.overlaid_border {
					**overlaid = border;
				} else {
					node.overlaid_border = Some(Box::new(border));
				}
			} else {
				node.overlaid_border = None;
			}
			if node.kind == NodeKind::Overlay {
				style.size = OVERLAY_SIZE;
			}
			if style.infers_length != edit.old_style.infers_length {
				list(&mut self.inferring, id, style.infers_length);
			}
			if *style != edit.old_style {
				dirty = true;
			}
		}
		if state.content_changed {
			self.nodes.live_mut(id).content_version = next_version(&mut self.next_measure_version);
			dirty = true;
		}
		if dirty {
			self.nodes.mark_dirty(id);
		}
	}

	fn set_children(&mut self, id: NodeId, children: NodeIds<'_>) -> Result<(), ApplyError> {
		let Self {
			nodes,
			root,
			displaced,
			..
		} = self;
		let parent_index = slot_index(id);
		let parent = nodes.get_mut(id)?;
		if matches!(
			parent.kind,
			NodeKind::Text
				| NodeKind::List
				| NodeKind::Svg
				| NodeKind::NativeView
				| NodeKind::TextInput
		) {
			return Err(ApplyError::NotAContainer {
				node: id,
				kind: parent.kind,
			});
		}
		// The node's child lists are empty while the new ones are built in the old buffers.
		// Nothing reads them meanwhile: the loops below only follow the nodes' places.
		let mut overlay_list = mem::take(&mut parent.overlay_children);
		let mut layout_list = mem::take(&mut nodes.children[parent_index]);
		for &child in layout_list.iter().chain(&overlay_list) {
			nodes.live_mut(child).place = Place::Nowhere;
		}
		displaced.append(&mut layout_list);
		displaced.append(&mut overlay_list);

		let top = nodes.top(id);
		for child in children {
			let overlay = nodes.get(child)?.kind == NodeKind::Overlay;
			let place = if overlay {
				Place::OverlayOf
			} else {
				Place::ChildOf
			};
			let _ = nodes.put(*root, top, id, child, place)?;
			let layout = &mut nodes.layouts[slot_index(child)];
			layout.self_round_dirty = true;
			layout.subtree_round_dirty = true;
			if overlay {
				overlay_list.push(child);
			} else {
				layout_list.push(child);
			}
		}
		nodes.children[parent_index] = layout_list;
		nodes.live_mut(id).overlay_children = overlay_list;
		nodes.mark_dirty(id);
		Ok(())
	}

	fn set_root(&mut self, id: NodeId) -> Result<(), ApplyError> {
		let node = self.nodes.get_mut(id)?;
		if node.place != Place::Nowhere {
			return Err(ApplyError::RootHasParent { node: id });
		}
		let layout = &mut self.nodes.layouts[slot_index(id)];
		layout.self_round_dirty = true;
		layout.subtree_round_dirty = true;
		self.displaced.extend(self.root.replace(id));
		Ok(())
	}

	fn show_overlay(&mut self, id: NodeId) -> Result<(), ApplyError> {
		let node = self.nodes.get_mut(id)?;
		if node.kind != NodeKind::Overlay {
			return Err(ApplyError::NotAnOverlay {
				node: id,
				kind: node.kind,
			});
		}
		if node.place != Place::Nowhere || self.root == Some(id) {
			return Err(ApplyError::ShownOverlayInUse { node: id });
		}
		node.place = Place::OverTree;
		Ok(())
	}

	fn list_splice(
		&mut self, id: NodeId, start: u32, removed: u32, inserted: u32,
	) -> Result<(), ApplyError> {
		let Self {
			nodes, displaced, ..
		} = self;
		let list = nodes.list_mut(id)?;
		let out_of_range = ApplyError::RowsOutOfRange { node: id };
		let kept_after = start
			.checked_add(removed)
			.and_then(|end| list.count.checked_sub(end))
			.ok_or(out_of_range)?;
		let count = (start + kept_after).checked_add(inserted);
		list.count = count.ok_or(out_of_range)?;

		let first = displaced.len();
		displaced.extend(list.rows.splice(start, removed, inserted));
		for &row in &displaced[first..] {
			nodes.live_mut(row).place = Place::Nowhere;
		}
		Ok(())
	}

	fn list_rows(&mut self, id: NodeId, start: u32, rows: NodeIds<'_>) -> Result<(), ApplyError> {
		let Self {
			nodes,
			root,
			displaced,
			..
		} = self;
		let count = nodes.list_mut(id)?.count;
		let given = u32::try_from(rows.len()).ok();
		let end = given.and_then(|given| start.checked_add(given));
		if end.is_none_or(|end| end > count) {
			return Err(ApplyError::RowsOutOfRange { node: id });
		}

		let top = nodes.top(id);
		for (row, index) in rows.zip(start..) {
			nodes.put(*root, top, id, row, Place::RowOf)?;
			let before = nodes.list_mut(id)?.rows.set(index, row);
			if let Some(before) = before {
				nodes.live_mut(before).place = Place::Nowhere;
				displaced.push(before);
			}
		}
		Ok(())
	}
}

impl Image {
	/// The width and the height of the node's style: what the node's props give it, with the
	/// image's own for each that is auto once the host has loaded the image.
	fn size(&self) -> taffy::Size<Dimension> {
		let styled = self.styled;
		let Some(loaded) = self.loaded else {
			return styled;
		};
		taffy::Size {
			width: fitted(styled.width, styled.height, loaded.width, loaded.height),
			height: fitted(styled.height, styled.width, loaded.height, loaded.width),
		}
	}
}

/// `styled`, the length of an image node along one axis, or what takes its place if it is auto:
/// the length `loaded` of the image along that axis, at the ratio that `styled_across` has to
/// `loaded_across` along the other axis if `styled_across` is a length in pixels.
fn fitted(
	styled: Dimension, styled_across: Dimension, loaded: f32, loaded_across: f32,
) -> Dimension {
	match (styled.expand(), styled_across.expand()) {
		(ExpandedDimension::Auto, ExpandedDimension::Length(across)) => {
			Dimension::length(loaded * across / loaded_across)
		}
		(ExpandedDimension::Auto, _) => Dimension::length(loaded),
		_ => styled,
	}
}

impl Nodes {
	fn slot(&self, id: NodeId) -> Option<&Node> {
		self.meta.get(slot_index(id))?.as_ref()
	}

	fn slot_mut(&mut self, id: NodeId) -> Option<&mut Node> {
		self.meta.get_mut(slot_index(id))?.as_mut()
	}

	fn get(&self, id: NodeId) -> Result<&Node, ApplyError> {
		self.slot(id).ok_or(ApplyError::Missing { node: id })
	}

	fn get_mut(&mut self, id: NodeId) -> Result<&mut Node, ApplyError> {
		let slot = self.meta.get_mut(slot_index(id)).and_then(Option::as_mut);
		slot.ok_or(ApplyError::Missing { node: id })
	}

	fn list_mut(&mut self, id: NodeId) -> Result<&mut List, ApplyError> {
		let node = self.get_mut(id)?;
		let kind = node.kind;
		node.list
			.as_deref_mut()
			.ok_or(ApplyError::NotAList { node: id, kind })
	}

	#[inline]
	pub(crate) fn live(&self, id: NodeId) -> &Node {
		self.meta[slot_index(id)]
			.as_ref()
			.expect("the tree links only to nodes that exist")
	}

	#[inline]
	pub(crate) fn live_mut(&mut self, id: NodeId) -> &mut Node {
		self.meta[slot_index(id)]
			.as_mut()
			.expect("the tree links only to nodes that exist")
	}

	#[inline]
	fn live_and_style_mut(&mut self, index: usize) -> (&mut Node, &mut LayoutStyle) {
		let node = self.meta[index]
			.as_mut()
			.expect("the tree links only to nodes that exist");
		(node, &mut self.styles[index])
	}

	#[inline]
	pub(crate) fn clear_hoisted(&mut self, id: NodeId) {
		self.layouts[slot_index(id)].has_hoisted = false;
		if let Some(hoisted) = self.hoisted.get_mut(&id) {
			hoisted.clear();
		}
	}

	fn list(&self, id: NodeId) -> &List {
		let list = self.live(id).list.as_deref();
		list.expect("the node is a list")
	}

	/// The size in `space` of `id`, a list that is as long as its rows: as long as they are, or as
	/// the space if that is shorter, and as wide as the space, as they are as wide as the list.
	pub(crate) fn rows_size(
		&self, id: NodeId, space: taffy::Size<AvailableSpace>,
	) -> taffy::Size<f32> {
		let &List {
			horizontal,
			rows_length,
			..
		} = self.list(id);
		let along = |space: AvailableSpace| {
			let space = space.into_option();
			space.map_or(rows_length, |space| rows_length.min(space))
		};
		let across = |space: AvailableSpace| space.into_option().unwrap_or(0.);
		if horizontal {
			taffy::Size {
				width: along(space.width),
				height: across(space.height),
			}
		} else {
			taffy::Size {
				width: across(space.width),
				height: along(space.height),
			}
		}
	}

	/// Clears `id`'s layout cache and marks its ancestor chain dirty for layout and rounding.
	fn mark_dirty(&mut self, mut id: NodeId) {
		loop {
			let index = slot_index(id);
			let clear = self.caches[index].clear();
			let was_round_dirty = mem::replace(&mut self.layouts[index].subtree_round_dirty, true);
			if matches!(clear, ClearState::AlreadyEmpty) && was_round_dirty {
				break;
			}
			match self.live(id).place {
				Place::ChildOf(parent) => id = parent,
				Place::Nowhere | Place::RowOf(_) | Place::OverlayOf(_) | Place::OverTree => break,
			}
		}
	}

	fn parent(&self, id: NodeId) -> Option<NodeId> {
		match self.live(id).place {
			Place::ChildOf(parent) | Place::RowOf(parent) | Place::OverlayOf(parent) => {
				Some(parent)
			}
			Place::Nowhere | Place::OverTree => None,
		}
	}

	/// `id` and each node around it that is laid out with it, `id` first: out to the root, or to
	/// the overlay or the node of a row that it is inside of.
	fn laid_out_with(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
		iter::successors(Some(id), |&id| match self.live(id).place {
			Place::ChildOf(parent) => Some(parent),
			Place::Nowhere | Place::RowOf(_) | Place::OverlayOf(_) | Place::OverTree => None,
		})
	}

	/// Whether the length of `row` is yet to be known, as a native view in it could not be measured.
	fn is_unmeasured(&self, row: NodeId) -> bool {
		self.unmeasured
			.iter()
			.any(|&view| self.laid_out_in(view) == row)
	}

	fn laid_out_in(&self, id: NodeId) -> NodeId {
		let mut top = id;
		while let Place::ChildOf(parent) = self.live(top).place {
			top = parent;
		}
		top
	}

	/// Whether `a` comes before `b` in tree order: `a` holds `b`, or the child of the node that
	/// holds both that `a` is inside of comes before the one `b` is inside of.
	fn precedes(&self, a: NodeId, b: NodeId) -> bool {
		let path = |id| {
			let mut path: Vec<_> = iter::successors(Some(id), |&id| self.parent(id)).collect();
			path.reverse();
			path
		};
		let (a, b) = (path(a), path(b));
		let Some(apart) = a.iter().zip(&b).position(|(a, b)| a != b) else {
			return a.len() < b.len();
		};
		let Some(&holder) = apart.checked_sub(1).and_then(|at| a.get(at)) else {
			return a[0].0 < b[0].0;
		};
		// A row is not a child of its list: rows come in the order of their nodes.
		let at = |id| {
			self.children[slot_index(holder)]
				.iter()
				.position(|&child| child == id)
		};
		(at(a[apart]), a[apart].0) < (at(b[apart]), b[apart].0)
	}

	/// The node whose frame `followed`, a prop of `reader`, follows, if it can follow one, as
	/// [`LayoutTree::resolve_frame_lengths`] says: `named` holds the node that each id names, by
	/// the root, overlay or row it is laid out in and the id.
	fn followed_source(
		&self, named: &HashMap<(NodeId, FrameId), NodeId>, reader: NodeId, followed: &Followed,
	) -> Option<NodeId> {
		let row = self.laid_out_in(reader);
		let (source, scope) = self.named_source(named, reader, &followed.from)?;
		if followed.lays_out() {
			let absolute =
				|id: NodeId| self.styles[slot_index(id)].position == taffy::Position::Absolute;
			let outer = scope != row;
			let out_of_flow = self
				.laid_out_with(reader)
				.find(|&id| absolute(id) || (outer && id == row))?;
			if named
				.values()
				.any(|&named| self.laid_out_with(named).any(|id| id == out_of_flow))
			{
				return None;
			}
		}
		Some(source)
	}

	/// The node whose frame `from`, a length of `reader`, takes its length from, if a node's
	/// frame is named for it, and the root, overlay or row that the node is laid out in.
	fn named_source(
		&self, named: &HashMap<(NodeId, FrameId), NodeId>, reader: NodeId, from: &FromFrame,
	) -> Option<(NodeId, NodeId)> {
		let mut scope = self.laid_out_in(reader);
		loop {
			if let Some(&source) = named.get(&(scope, from.frame)) {
				return Some((source, scope));
			}
			let (Place::RowOf(around) | Place::OverlayOf(around)) = self.live(scope).place else {
				return None;
			};
			// A row is laid out apart from its list, and an overlay apart from the node it is a
			// child of, so their left edges are not compared.
			if from.quantity == FrameQuantity::Left {
				return None;
			}
			scope = self.laid_out_in(around);
		}
	}

	/// The length, in dp, that `from`, a length of `reader`, takes from the frame of `source`, a
	/// node laid out with it or outside its row or overlay, both laid out with `density` device
	/// pixels to the dp.
	fn followed_length(
		&self, reader: NodeId, source: NodeId, from: &FromFrame, density: f32,
	) -> f32 {
		let layout = |id: NodeId| &self.layouts[slot_index(id)].final_layout;
		let pixels = match from.quantity {
			FrameQuantity::Width => layout(source).size.width,
			FrameQuantity::Height => layout(source).size.height,
			FrameQuantity::Left => {
				let left = |id| {
					self.laid_out_with(id)
						.map(|id| layout(id).location.x)
						.sum::<f32>()
				};
				left(source) - left(reader)
			}
		};
		from.length(pixels, density)
	}

	/// Whether `id` is in the tree under `root` or in an overlay over it.
	fn is_shown(&self, id: NodeId, root: Option<NodeId>) -> bool {
		let top = self.top(id);
		Some(top) == root || self.live(top).place == Place::OverTree
	}

	fn top(&self, id: NodeId) -> NodeId {
		let mut top = id;
		while let Place::ChildOf(around) | Place::RowOf(around) | Place::OverlayOf(around) =
			self.live(top).place
		{
			top = around;
		}
		top
	}

	fn put(
		&mut self, root: Option<NodeId>, top: NodeId, parent: NodeId, id: NodeId,
		place: fn(NodeId) -> Place,
	) -> Result<&mut Node, ApplyError> {
		let node = self.get_mut(id)?;
		// A node that is put somewhere is nowhere, so the only node above `parent` that could
		// be named is the one at the top.
		if id == top {
			return Err(ApplyError::Cycle { parent, child: id });
		}
		if node.place != Place::Nowhere {
			return Err(ApplyError::ChildHasParent { parent, child: id });
		}
		if root == Some(id) {
			return Err(ApplyError::ChildIsRoot { parent, child: id });
		}
		node.place = place(parent);
		Ok(node)
	}
}

/// How often a tree is laid out again at most for the lengths of its lists' rows. A list has the
/// length of its rows after one time. Only one that its length makes wider or narrower, where they
/// are other lengths, takes more, and it might never settle.
const RESIZES: usize = 3;

/// Lays out `from` and the nodes inside it in `available`, with each list in it that is as long as
/// its rows as long as they are in it. An overlay is not inside the node it is a child of: it is
/// laid out on its own.
fn lay_out<F>(
	nodes: &mut Nodes, inferring: &[NodeId], from: NodeId, available: taffy::Size<AvailableSpace>,
	measure: &mut F,
) where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	taffy_tree::compute_and_round(nodes, from, available, &mut *measure);
	for _ in 0..RESIZES {
		let mut resized = false;
		for &list in inferring {
			if nodes.laid_out_in(list) == from {
				resized |= measure_rows(nodes, inferring, list, measure);
			}
		}
		if !resized {
			break;
		}
		taffy_tree::compute_and_round(nodes, from, available, &mut *measure);
	}
}

/// Adds `from` and the nodes inside it to `laid_out`, `from` first and each node after the one it
/// is a child of.
fn list_laid_out(nodes: &Nodes, laid_out: &mut Vec<NodeId>, from: NodeId) {
	let mut next = laid_out.len();
	laid_out.push(from);
	while let Some(&id) = laid_out.get(next) {
		next += 1;
		laid_out.extend_from_slice(&nodes.children[slot_index(id)]);
	}
}

/// Lays out `row` as [`LayoutTree::compute_row`] says, and returns the length that it takes along
/// its list.
fn lay_out_row<F>(
	nodes: &mut Nodes, inferring: &[NodeId], row: NodeId, across: f32, measure: &mut F,
) -> f32
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	let Place::RowOf(list) = nodes.live(row).place else {
		panic!("a host lays out on its own only a node that shows a row");
	};
	let &List {
		horizontal, paged, ..
	} = nodes.list(list);
	let along = if paged {
		let size = nodes.layouts[slot_index(list)].final_layout.size;
		AvailableSpace::Definite(if horizontal { size.width } else { size.height })
	} else {
		AvailableSpace::MaxContent
	};
	let available = if horizontal {
		taffy::Size {
			width: along,
			height: AvailableSpace::Definite(across),
		}
	} else {
		taffy::Size {
			width: AvailableSpace::Definite(across),
			height: along,
		}
	};
	lay_out(nodes, inferring, row, available, measure);
	let row_index = slot_index(row);
	// taffy resolves the margins of a root that is not displayed.
	if nodes.styles[row_index].display == Display::None {
		return 0.;
	}
	let taffy::Layout { margin, size, .. } = nodes.layouts[row_index].final_layout;
	let along = if horizontal {
		margin.left + size.width + margin.right
	} else {
		margin.top + size.height + margin.bottom
	};
	along.round().max(0.)
}

/// Lays out the rows of `id`, a list that is as long as they are, in the width that the list was
/// just laid out with, or in its height if it lays them out side by side. Returns whether they are
/// another length together than before, which is when the list is to be laid out again.
///
/// The rows that have no node, or whose length is yet to be known, are taken to be as long as the
/// others are on average, or as long as the list's props estimate if there are no others. They are
/// at least a pixel long, as a list with no length asks for no rows. The rows of a list with no room across it have no length to speak of,
/// so the list keeps the length it had.
fn measure_rows<F>(nodes: &mut Nodes, inferring: &[NodeId], id: NodeId, measure: &mut F) -> bool
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	let size = nodes.layouts[slot_index(id)].final_layout.size;
	let List {
		count,
		rows,
		horizontal,
		lengths,
		..
	} = nodes.list(id);
	let across = if *horizontal { size.height } else { size.width };
	if across <= 0. {
		return false;
	}
	let across = (across - lengths.across_start - lengths.across_end).max(0.);
	let padding = lengths.along_start + lengths.along_end;
	let gaps = lengths.gap * pixels(count.saturating_sub(1));
	let estimate = lengths.row_estimate;
	let count = *count;

	let given = rows.iter().len();
	let mut length = 0.;
	let mut known = 0;
	for index in 0..given {
		let row = nodes.list(id).rows.iter().nth(index);
		let (_, row) = row.expect("laying a row out gives no row to a list and takes none from it");
		let along = lay_out_row(nodes, inferring, row, across, measure);
		if !nodes.is_unmeasured(row) {
			length += along;
			known += 1;
		}
	}
	let average = if known == 0 {
		estimate
	} else {
		length / pixels(known)
	};
	length += average.max(1.) * pixels(count - known);
	let length = length.round() + padding + gaps;
	let list = nodes.list_mut(id).expect("only a list has rows");
	if list.rows_length.to_bits() == length.to_bits() {
		return false;
	}
	list.rows_length = length;
	nodes.mark_dirty(id);
	true
}

/// `count` as a factor of a length in pixels.
#[expect(
	clippy::cast_precision_loss,
	reason = "a length of more than 2^24 pixels has no whole pixels either"
)]
fn pixels(count: u32) -> f32 {
	count as f32
}

fn next_version(next_measure_version: &mut u64) -> u64 {
	*next_measure_version = next_measure_version
		.checked_add(1)
		.expect("fewer than 2^64 content updates happen in the life of a tree");
	*next_measure_version
}

const OVERLAY_SIZE: taffy::Size<Dimension> = taffy::Size {
	width: Dimension::percent(1.),
	height: Dimension::percent(1.),
};

#[inline]
pub(crate) fn slot_index(id: NodeId) -> usize {
	usize::try_from(id.0).expect("a `u32` fits in `usize` on every supported target")
}

pub(crate) fn list(nodes: &mut Vec<NodeId>, id: NodeId, listed: bool) {
	let at = nodes.iter().position(|&node| node == id);
	match (at, listed) {
		(None, true) => nodes.push(id),
		(Some(at), false) => {
			nodes.swap_remove(at);
		}
		_ => {}
	}
}

fn padding(padded: Padded, safe_area: Insets, keyboard: f32) -> Rect<LengthPercentage> {
	let at = |side: Sides, inset: f32| {
		if padded.safe_area.contains(side) {
			inset
		} else {
			0.
		}
	};
	let mut insets = Insets {
		top: at(Sides::TOP, safe_area.top),
		right: at(Sides::RIGHT, safe_area.right),
		bottom: at(Sides::BOTTOM, safe_area.bottom),
		left: at(Sides::LEFT, safe_area.left),
	};
	if padded.keyboard {
		insets.bottom = insets.bottom.max(keyboard);
	}
	with_insets(padded.own, insets)
}

/// `own` padding with `insets` added at each edge. A fraction of the parent's width cannot be
/// added to, so an edge padded by such a fraction is padded by the inset alone where that covers
/// it.
fn with_insets(own: Rect<LengthPercentage>, insets: Insets) -> Rect<LengthPercentage> {
	let side = |own: LengthPercentage, inset: f32| match own.expand() {
		ExpandedLengthPercentage::Length(length) => LengthPercentage::length(length + inset),
		ExpandedLengthPercentage::Percent(_) if inset <= 0. => own,
		ExpandedLengthPercentage::Percent(_) => LengthPercentage::length(inset),
	};
	Rect {
		top: side(own.top, insets.top),
		right: side(own.right, insets.right),
		bottom: side(own.bottom, insets.bottom),
		left: side(own.left, insets.left),
	}
}
