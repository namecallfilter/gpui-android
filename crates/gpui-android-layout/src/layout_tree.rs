use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::{iter, mem};

use gpui_android_wire::{
	Axis, Batch, FrameId, FrameQuantity, NodeId, NodeIds, NodeKind, Op, Prop, PropChange, PropId,
	Props, Rows, Sides, ValueId,
};
use taffy::{
	AvailableSpace, Dimension, Display, ExpandedDimension, ExpandedLengthPercentage,
	LengthPercentage, MaybeResolve, Rect, SizingMode, Style, TaffyTree,
};

use crate::apply_error::ApplyError;
use crate::followed::{Followed, FrameProps, FromFrame};
use crate::geometry::{Constraint, Frame, Insets, Size};
use crate::measure_cache::MeasuredNode;
use crate::style::{self, Effect};
use crate::values::Values;

/// The layout of one attachment's node tree, in device pixels.
///
/// It belongs to the thread that lays out views. The pixel density is fixed for the life of the
/// tree: a host whose density changes attaches again and gets a new one.
#[derive(Debug)]
pub struct LayoutTree {
	taffy: TaffyTree<NodeId>,
	nodes: Nodes,
	root: Option<NodeId>,
	density: f32,
	/// How far the system bars and the display cutout cover the host's view at each edge.
	safe_area: Insets,
	/// How far up from the bottom of the host's view the keyboard covers it.
	keyboard: f32,
	/// The style of a new node: every prop at its wire default.
	default_style: Style,
	values: Values,
	/// The nodes the batch being applied created or took out of their place. Each must have a
	/// place again, or be deleted, by the end of the batch.
	displaced: Vec<NodeId>,
	/// Reused by every `SetChildren`.
	taffy_children: Vec<taffy::NodeId>,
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
	/// Reused by each batch: the node whose frame each id names, by the root, overlay or row it
	/// is laid out in and the id.
	named: HashMap<(NodeId, FrameId), NodeId>,
	/// Reused by each batch: each node's props that follow a frame, by their index in its
	/// `follows`, and the node whose frame each follows, if it follows one.
	sources: Vec<(NodeId, usize, Option<NodeId>)>,
	/// The props of nodes in rows that follow the frame of a node outside their row, by node and
	/// index in its `follows`, which each resolution resolves whatever it laid out.
	outer_follows: Vec<(NodeId, usize)>,
	/// Reused by each resolution: each node's props that follow a frame, by their index in its
	/// `follows`, and the length each takes.
	resolved: Vec<(NodeId, usize, f32)>,
	/// Monotonic revision assigned to measured nodes whenever their content changes.
	next_measure_version: u64,
}

/// Indexed by [`NodeId`], as the host's views are.
#[derive(Debug)]
struct Nodes(Vec<Option<Node>>);

#[derive(Debug)]
struct Node {
	kind: NodeKind,
	taffy: taffy::NodeId,
	place: Place,
	children: Vec<NodeId>,
	/// Present on a list.
	list: Option<List>,
	/// Present on an image.
	image: Option<Image>,
	/// What pads the node beyond the padding that its props give it, which its style has added to
	/// that padding.
	padded: Option<Padded>,
	/// The border that the node's props give it, while it is an overlay, which its style gives no
	/// room.
	overlaid_border: Option<Rect<LengthPercentage>>,
	/// The id that names the node's frame, if it has one.
	tracks: Option<FrameId>,
	/// The node's props that can follow a frame.
	frame_props: FrameProps,
	/// Advances whenever content-affecting props, text, or `measure_again` invalidate measurement.
	content_version: u64,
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

impl LayoutTree {
	/// Creates an empty tree for a screen with `density` device pixels to the dp.
	#[must_use]
	pub fn new(density: f32) -> Self {
		let mut default_style = Style::default();
		for prop in PropId::ALL {
			style::apply(&mut default_style, prop.default_value(), density);
		}
		Self {
			taffy: TaffyTree::new(),
			nodes: Nodes(Vec::new()),
			root: None,
			density,
			safe_area: Insets::default(),
			keyboard: 0.,
			default_style,
			values: Values::default(),
			displaced: Vec::new(),
			taffy_children: Vec::new(),
			laid_out: Vec::new(),
			overlays: Vec::new(),
			restores: Vec::new(),
			trackers: Vec::new(),
			followers: Vec::new(),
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
	/// - `Delete` names a node that has no parent, shows no row and is not the root. Its children
	///   and the nodes of its rows are let go, so a host detaches them from the view it drops.
	/// - `ScrollTo` and `AnimateScrollTo` name a node that scrolls, and `SetText` a text input.
	/// - `ListSplice` and `ListRows` name a list, and rows that the list has. A node that showed a
	///   row which `ListSplice` removes, or which `ListRows` gives to another node, is let go.
	///   Each node that `ListRows` gives a row to is one that could be made a child of the list.
	/// - `ListScrollTo` and `ListReveal` name a list, and a row that the list has or the one after
	///   its last.
	///   `ListScrollToStart` names a list, and so does `ListRefreshed`.
	/// - `CreateValue` names a value that does not exist, and the other value ops, each binding,
	///   `ScrollValues`, `PressValues`, `Drag`, `DragAcross` and `Pinch` values that do.
	///   `ScrollValues` names only scroll-linked values, `PressValues` only press-linked ones, and
	///   `Drag`, `DragAcross` and `Pinch` only free ones.
	///   `DeleteValue` names a value that no prop names. A prop names no value once it is set to
	///   another or reset, or its node is deleted.
	///
	/// And at the end of the batch every node is the root, has a parent or shows a row, apart
	/// from the nodes that the host [let go of](Self::release_row).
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
				Op::Focus { node }
				| Op::Blur { node }
				| Op::FinishActivity { node }
				| Op::RequestFrame { node }
				| Op::SetSystemBarIcons { node, .. }
				| Op::Enter { node, .. } => {
					self.nodes.get(node)?;
				}
				Op::ScrollTo { node, .. } | Op::AnimateScrollTo { node, .. } => {
					let kind = self.nodes.get(node)?.kind;
					if !kind.scrolls() {
						return Err(ApplyError::NotAScroll { node, kind });
					}
				}
				Op::SetText { node, .. } => {
					let entry = self.nodes.get_mut(node)?;
					let kind = entry.kind;
					if kind != NodeKind::TextInput {
						return Err(ApplyError::NotATextInput { node, kind });
					}
					entry.content_version = next_version(&mut self.next_measure_version);
					let taffy = entry.taffy;
					self.taffy
						.mark_dirty(taffy)
						.expect("a live node has a taffy node");
				}
				Op::ListSplice {
					node,
					start,
					removed,
					inserted,
					..
				} => self.list_splice(node, start, removed, inserted)?,
				Op::ListRows { node, start, rows } => self.list_rows(node, start, rows)?,
				Op::ListMove { node, from, to, .. } => {
					let list = self.nodes.list_mut(node)?;
					if from >= list.count || to >= list.count {
						return Err(ApplyError::RowsOutOfRange { node });
					}
					list.rows.move_row(from, to);
				}
				Op::ListScrollTo { node, row, .. }
				| Op::ListAnimateScrollTo { node, row, .. }
				| Op::ListReveal { node, row, .. }
				| Op::ListAnimateReveal { node, row, .. } => {
					if row > self.nodes.list_mut(node)?.count {
						return Err(ApplyError::RowsOutOfRange { node });
					}
				}
				Op::ListScrollToStart { node, .. } | Op::ListRefreshed { node } => {
					self.nodes.list_mut(node)?;
				}
				Op::ListWanted { node, start, end } => {
					if start > end || end > self.nodes.list_mut(node)?.count {
						return Err(ApplyError::RowsOutOfRange { node });
					}
				}
				Op::CreateValue { value, source, .. } => self.values.create(value, source)?,
				Op::DeleteValue { value } => self.values.delete(value)?,
				Op::SetValue { value, .. }
				| Op::ObserveValue { value, .. }
				| Op::AnimateValue { value, .. } => {
					self.values.get(value)?;
				}
			}
		}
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
		let node = self.nodes.live_mut(node);
		let image = node.image.as_mut();
		let image = image.expect("a host loads an image only for an image node");
		let loaded = (size.width > 0. && size.height > 0.).then_some(Size {
			width: size.width * self.density,
			height: size.height * self.density,
		});
		let before = image.size();
		image.loaded = loaded;
		let size = image.size();
		if size == before {
			return false;
		}
		let style = self.taffy.style(node.taffy);
		let mut style = style.expect("a live node has a taffy node").clone();
		style.size = size;
		self.taffy
			.set_style(node.taffy, style)
			.expect("a live node has a taffy node");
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
		for node in self.nodes.0.iter().flatten() {
			let Some(padded) = node.padded.filter(|&padded| by(padded)) else {
				continue;
			};
			let style = self.taffy.style(node.taffy);
			let style = style.expect("a live node has a taffy node");
			let padding = padding(padded, self.safe_area, self.keyboard);
			if style.padding == padding {
				continue;
			}
			let mut style = style.clone();
			style.padding = padding;
			self.taffy
				.set_style(node.taffy, style)
				.expect("a live node has a taffy node");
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
			self.restyle(node, [prop]);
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
		let Self {
			taffy,
			nodes,
			next_measure_version,
			..
		} = self;
		if let Some(node) = nodes.slot_mut(node) {
			node.content_version = next_version(next_measure_version);
			taffy
				.mark_dirty(node.taffy)
				.expect("a live node has a taffy node");
		}
	}

	/// Lays the tree out in `available` pixels. An axis with `None` is unbounded, and the tree
	/// takes the size of its content along it. The rows of a list are not laid out with it.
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
	/// # Panics
	///
	/// May panic if an earlier [`apply`](Self::apply) failed.
	pub fn compute_measured(
		&mut self, available: Size<Option<f32>>,
		mut measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
	) {
		let Self {
			taffy,
			nodes,
			root,
			laid_out,
			overlays,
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
		lay_out(taffy, nodes, laid_out, root, available, &mut measure);
		for &overlay in &*overlays {
			if let Place::OverlayOf(_) = nodes.live(overlay).place {
				lay_out(taffy, nodes, laid_out, overlay, available, &mut measure);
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
		measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
	) -> f32 {
		let Place::RowOf(list) = self.nodes.live(row).place else {
			panic!("a host lays out on its own only a node that shows a row");
		};
		let list_node = self.nodes.live(list);
		let &List {
			horizontal, paged, ..
		} = list_node
			.list
			.as_ref()
			.expect("a node that shows a row is in a list");
		let along = if paged {
			let size = self.layout(list_node).size;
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
		self.laid_out.clear();
		lay_out(
			&mut self.taffy,
			&self.nodes,
			&mut self.laid_out,
			row,
			available,
			measure,
		);
		let node = self.nodes.live(row);
		let style = self
			.taffy
			.style(node.taffy)
			.expect("a live node has a taffy node");
		// taffy resolves the margins of a root that is not displayed.
		if style.display == Display::None {
			return 0.;
		}
		let &taffy::Layout { margin, size, .. } = self.layout(node);
		let along = if horizontal {
			margin.left + size.width + margin.right
		} else {
			margin.top + size.height + margin.bottom
		};
		along.round().max(0.)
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
			let layout = self.layout(self.nodes.live(id));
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
		scrolling.map(|(id, node)| {
			let (mut right, mut bottom) = (0_f32, 0_f32);
			for child in self.nodes.held_by(id) {
				let child = self.layout(self.nodes.live(child));
				right = right.max(child.location.x + child.size.width);
				bottom = bottom.max(child.location.y + child.size.height);
			}
			let taffy::Layout {
				padding, border, ..
			} = self.layout(node);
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
		inset.map(|(id, node)| {
			let taffy::Layout {
				padding, border, ..
			} = self.layout(node);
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
	/// row takes from a frame that no node in the row names is of the frame that the id names
	/// where the row's list is laid out, and so on out, as it was last laid out. A layout prop,
	/// `Width`, `Height` or a padding, follows it only where its length can move no frame that an
	/// id names: the prop's node or a node around it is absolutely positioned, or the frame is
	/// outside its row, and the nearest such node, or else the row, neither is nor holds a node
	/// that an id names. A prop that follows no frame shows its own value.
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
			taffy,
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
					let length =
						nodes.followed_length(taffy, reader, source, &followed.from, *density);
					resolved.push((reader, index, length));
				}
			}
		}
		// A row that the host let go of until the next batch is no longer under the root.
		let shown_rows = outer_follows
			.iter()
			.filter(|&&(reader, _)| Some(nodes.top(reader)) == *root);
		for &(reader, index) in shown_rows {
			let followed = &nodes.live(reader).frame_props.follows()[index];
			let source = followed
				.source
				.expect("a prop that follows a frame outside its row follows one");
			let length = nodes.followed_length(taffy, reader, source, &followed.from, *density);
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
			taffy,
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
					nodes.followed_source(taffy, named, reader, followed),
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
			taffy,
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
				Some(nodes.top(reader)) == *root
			};
			if !laid_out_now {
				continue;
			}
			let length = nodes.followed_length(taffy, reader, source, &range.from, *density);
			if range.show(length) {
				ranged(range.value, reader, length);
			}
		}
	}

	fn layout(&self, node: &Node) -> &taffy::Layout {
		self.taffy
			.layout(node.taffy)
			.expect("a live node has a taffy node")
	}

	fn create(&mut self, id: NodeId, kind: NodeKind) -> Result<(), ApplyError> {
		let slots = &mut self.nodes.0;
		let index = slot_index(id);
		if index > slots.len() {
			return Err(ApplyError::SparseId { node: id });
		}
		if index == slots.len() {
			slots.push(None);
		}
		if slots[index].is_some() {
			return Err(ApplyError::Exists { node: id });
		}
		let mut style = self.default_style.clone();
		let taffy = match kind {
			// A list has no children: its rows are laid out on their own.
			NodeKind::Container
			| NodeKind::List
			| NodeKind::Image
			| NodeKind::Svg
			| NodeKind::Canvas
			| NodeKind::ScrollX
			| NodeKind::ScrollY => self.taffy.new_leaf(style),
			// The context marks the node as one the host measures.
			NodeKind::Text | NodeKind::NativeView | NodeKind::TextInput => {
				self.taffy.new_leaf_with_context(style, id)
			}
			NodeKind::Overlay => {
				style.size = OVERLAY_SIZE;
				self.overlays.push(id);
				self.taffy.new_leaf(style)
			}
		};
		slots[index] = Some(Node {
			kind,
			taffy: taffy.expect("taffy creates a leaf without failing"),
			place: Place::Nowhere,
			children: Vec::new(),
			list: (kind == NodeKind::List).then(List::default),
			image: (kind == NodeKind::Image).then_some(Image {
				styled: self.default_style.size,
				loaded: None,
			}),
			padded: None,
			overlaid_border: None,
			tracks: None,
			frame_props: FrameProps::default(),
			content_version: next_version(&mut self.next_measure_version),
		});
		self.displaced.push(id);
		Ok(())
	}

	fn delete(&mut self, id: NodeId) -> Result<(), ApplyError> {
		let slot = self.nodes.0.get_mut(slot_index(id));
		let node = slot
			.and_then(Option::take)
			.ok_or(ApplyError::Missing { node: id })?;
		if node.place != Place::Nowhere || self.root == Some(id) {
			return Err(ApplyError::DeletedInUse { node: id });
		}
		let rows = node.list.iter().flat_map(|list| list.rows.iter());
		let inside = node
			.children
			.iter()
			.copied()
			.chain(rows.map(|(_, row)| row));
		for inside in inside {
			self.nodes.live_mut(inside).place = Place::Nowhere;
			self.displaced.push(inside);
		}
		if node.kind == NodeKind::Overlay {
			self.overlays.retain(|&overlay| overlay != id);
		}
		self.restores.retain(|&(restored, _)| restored != id);
		list(&mut self.trackers, id, false);
		list(&mut self.followers, id, false);
		self.taffy
			.remove(node.taffy)
			.expect("a live node has a taffy node");
		self.values.forget(id);
		Ok(())
	}

	fn set_props(&mut self, id: NodeId, props: Props<'_>) -> Result<(), ApplyError> {
		let kind = self.nodes.get(id)?.kind;
		for change in props.clone() {
			if let PropChange::Set(Prop::Drag(Some(drag)) | Prop::DragAcross(Some(drag))) = change {
				if !drag.scrolls_content_at.allowed_on(kind) {
					return Err(ApplyError::ContentBoundOnScroll { node: id, kind });
				}
				if !drag.scrolls_content_at.allowed_along(drag.axis) {
					return Err(ApplyError::ContentBoundOnHorizontalDrag { node: id });
				}
			}
			self.values.change(id, change)?;
			let node = self.nodes.live_mut(id);
			match change {
				PropChange::Set(Prop::TrackedFrame(frame)) => node.tracks = frame,
				PropChange::Reset(PropId::TrackedFrame) => node.tracks = None,
				change => node.frame_props.change(id, change, &mut self.restores)?,
			}
		}
		let node = self.nodes.live(id);
		list(&mut self.trackers, id, node.tracks.is_some());
		list(
			&mut self.followers,
			id,
			!node.frame_props.follows().is_empty(),
		);
		self.restyle(
			id,
			props.filter_map(|change| match change {
				PropChange::Set(prop) => Some(prop),
				PropChange::Reset(prop) => Some(prop.default_value()),
				// A bound prop is drawn, or shown by the host as its value moves.
				PropChange::Bind(_) => None,
			}),
		);
		Ok(())
	}

	/// Gives the live node `id` each of `props` in turn.
	fn restyle<'prop>(&mut self, id: NodeId, props: impl IntoIterator<Item = Prop<'prop>>) {
		let node = self.nodes.live_mut(id);
		let taffy = node.taffy;
		let style = self.taffy.style(taffy);
		let mut style = style.expect("a live node has a taffy node").clone();
		if let Some(image) = &node.image {
			style.size = image.styled;
		}
		if let Some(padded) = node.padded {
			style.padding = padded.own;
		}
		if let Some(border) = node.overlaid_border {
			style.border = border;
		}
		let mut overlays_border = node.overlaid_border.is_some();
		let mut pads_safe_area = node.padded.map_or(Sides::NONE, |padded| padded.safe_area);
		let mut avoids_keyboard = node.padded.is_some_and(|padded| padded.keyboard);
		let (mut style_changed, mut content_changed) = (false, false);
		for prop in props {
			match style::apply(&mut style, prop, self.density) {
				Effect::None => {}
				Effect::Style => style_changed = true,
				Effect::Content => content_changed = true,
				Effect::Image => {
					if let Some(image) = &mut node.image {
						image.loaded = None;
						style_changed = true;
					}
				}
				Effect::SafeArea(pads) => {
					pads_safe_area = pads;
					style_changed = true;
				}
				Effect::Keyboard(avoids) => {
					avoids_keyboard = avoids;
					style_changed = true;
				}
				Effect::BorderOverlay(overlays) => {
					overlays_border = overlays;
					style_changed = true;
				}
				Effect::ListAxis(axis) => {
					if let Some(list) = &mut node.list {
						list.horizontal = axis == Axis::Horizontal;
					}
				}
				Effect::ListPaged(paged) => {
					if let Some(list) = &mut node.list {
						list.paged = paged;
					}
				}
			}
		}
		if let Some(image) = &mut node.image {
			image.styled = style.size;
			style.size = image.size();
		}
		node.padded = (!pads_safe_area.is_empty() || avoids_keyboard).then_some(Padded {
			own: style.padding,
			safe_area: pads_safe_area,
			keyboard: avoids_keyboard,
		});
		if let Some(padded) = node.padded {
			style.padding = padding(padded, self.safe_area, self.keyboard);
		}
		node.overlaid_border = overlays_border.then_some(style.border);
		if overlays_border {
			style.border = Rect::zero();
		}
		if node.kind == NodeKind::Overlay {
			style.size = OVERLAY_SIZE;
		}
		if content_changed {
			node.content_version = next_version(&mut self.next_measure_version);
		}
		if style_changed {
			self.taffy.set_style(taffy, style)
		} else if content_changed {
			self.taffy.mark_dirty(taffy)
		} else {
			Ok(())
		}
		.expect("a live node has a taffy node");
	}

	fn set_children(&mut self, id: NodeId, children: NodeIds<'_>) -> Result<(), ApplyError> {
		let Self {
			taffy,
			nodes,
			root,
			displaced,
			taffy_children,
			..
		} = self;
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
		let taffy_parent = parent.taffy;
		// The node's child list is empty while the new one is built in the old one's buffer.
		// Nothing reads it meanwhile: the loops below only follow the nodes' places.
		let mut list = mem::take(&mut parent.children);
		for &child in &list {
			nodes.live_mut(child).place = Place::Nowhere;
		}
		displaced.append(&mut list);

		let top = nodes.top(id);
		taffy_children.clear();
		for child in children {
			let overlay = nodes.get(child)?.kind == NodeKind::Overlay;
			let place = if overlay {
				Place::OverlayOf
			} else {
				Place::ChildOf
			};
			let node = nodes.put(*root, top, id, child, place)?;
			if !overlay {
				taffy_children.push(node.taffy);
			}
			list.push(child);
		}
		nodes.live_mut(id).children = list;
		taffy
			.set_children(taffy_parent, taffy_children)
			.expect("live nodes have taffy nodes");
		nodes.renew_stale_taffy(taffy, id);
		Ok(())
	}

	fn set_root(&mut self, id: NodeId) -> Result<(), ApplyError> {
		if self.nodes.get(id)?.place != Place::Nowhere {
			return Err(ApplyError::RootHasParent { node: id });
		}
		self.displaced.extend(self.root.replace(id));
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
		self.0.get(slot_index(id))?.as_ref()
	}

	fn slot_mut(&mut self, id: NodeId) -> Option<&mut Node> {
		self.0.get_mut(slot_index(id))?.as_mut()
	}

	fn get(&self, id: NodeId) -> Result<&Node, ApplyError> {
		self.slot(id).ok_or(ApplyError::Missing { node: id })
	}

	fn get_mut(&mut self, id: NodeId) -> Result<&mut Node, ApplyError> {
		let slot = self.0.get_mut(slot_index(id)).and_then(Option::as_mut);
		slot.ok_or(ApplyError::Missing { node: id })
	}

	fn list_mut(&mut self, id: NodeId) -> Result<&mut List, ApplyError> {
		let node = self.get_mut(id)?;
		let kind = node.kind;
		node.list
			.as_mut()
			.ok_or(ApplyError::NotAList { node: id, kind })
	}

	fn live(&self, id: NodeId) -> &Node {
		self.slot(id)
			.expect("the tree links only to nodes that exist")
	}

	fn live_mut(&mut self, id: NodeId) -> &mut Node {
		self.0[slot_index(id)]
			.as_mut()
			.expect("the tree links only to nodes that exist")
	}

	fn parent(&self, id: NodeId) -> Option<NodeId> {
		match self.live(id).place {
			Place::ChildOf(parent) | Place::RowOf(parent) | Place::OverlayOf(parent) => {
				Some(parent)
			}
			Place::Nowhere => None,
		}
	}

	/// `id` and each node around it that is laid out with it, `id` first: out to the root, or to
	/// the overlay or the node of a row that it is inside of.
	fn laid_out_with(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
		iter::successors(Some(id), |&id| match self.live(id).place {
			Place::ChildOf(parent) => Some(parent),
			Place::Nowhere | Place::RowOf(_) | Place::OverlayOf(_) => None,
		})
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
			self.live(holder)
				.children
				.iter()
				.position(|&child| child == id)
		};
		(at(a[apart]), a[apart].0) < (at(b[apart]), b[apart].0)
	}

	/// The node whose frame `followed`, a prop of `reader`, follows, if it can follow one, as
	/// [`LayoutTree::resolve_frame_lengths`] says: `named` holds the node that each id names, by
	/// the root, overlay or row it is laid out in and the id.
	fn followed_source(
		&self, taffy: &TaffyTree<NodeId>, named: &HashMap<(NodeId, FrameId), NodeId>,
		reader: NodeId, followed: &Followed,
	) -> Option<NodeId> {
		let row = self.laid_out_in(reader);
		let (source, scope) = self.named_source(named, reader, &followed.from)?;
		if followed.lays_out() {
			let style = |id: NodeId| {
				taffy
					.style(self.live(id).taffy)
					.expect("a live node has a taffy node")
			};
			let absolute = |id: NodeId| style(id).position == taffy::Position::Absolute;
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
			let Place::RowOf(list) = self.live(scope).place else {
				return None;
			};
			// A row is laid out apart from its list, so their left edges are not compared.
			if from.quantity == FrameQuantity::Left {
				return None;
			}
			scope = self.laid_out_in(list);
		}
	}

	/// The length, in dp, that `from`, a length of `reader`, takes from the frame of `source`, a
	/// node laid out with it or outside its row, both laid out with `density` device pixels to the
	/// dp.
	fn followed_length(
		&self, taffy: &TaffyTree<NodeId>, reader: NodeId, source: NodeId, from: &FromFrame,
		density: f32,
	) -> f32 {
		let layout = |id: NodeId| {
			taffy
				.layout(self.live(id).taffy)
				.expect("a live node has a taffy node")
		};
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

	/// Gives `id` a fresh taffy node if taffy's list of the out-of-flow nodes it last laid out in
	/// `id` names one that `id` no longer holds. taffy rounds the nodes on that list even when it
	/// next lays `id` out without making the list again, as a leaf or a node that is not displayed,
	/// so it would read a deleted node or round a moved one from the wrong place
	/// (<https://github.com/DioxusLabs/taffy/issues/1354>). The node around `id` then gets one too
	/// if its own list names the taffy node that `id` had. This goes once a taffy release clears
	/// the list on those paths.
	fn renew_stale_taffy(&mut self, taffy: &mut TaffyTree<NodeId>, mut id: NodeId) {
		loop {
			let old = self.live(id).taffy;
			let hoisted = taffy
				.hoisted_children(old)
				.expect("a live node has a taffy node");
			let held = |node: &taffy::NodeId| {
				self.held_by(id)
					.any(|child| self.live(child).taffy == *node)
			};
			if hoisted.iter().all(held) {
				return;
			}
			let style = taffy
				.style(old)
				.expect("a live node has a taffy node")
				.clone();
			let children = taffy.children(old).expect("a live node has a taffy node");
			taffy
				.set_children(old, &[])
				.expect("a live node has a taffy node");
			let fresh = taffy
				.new_with_children(style, &children)
				.expect("taffy creates a node without failing");
			let node = self.live_mut(id);
			node.taffy = fresh;
			let Place::ChildOf(parent) = node.place else {
				taffy.remove(old).expect("a live node has a taffy node");
				return;
			};
			let parent_taffy = self.live(parent).taffy;
			let siblings = taffy
				.children(parent_taffy)
				.expect("a live node has a taffy node");
			let index = siblings.iter().position(|&sibling| sibling == old);
			let index = index.expect("a child's taffy node is among its parent's");
			taffy
				.replace_child_at_index(parent_taffy, index, fresh)
				.expect("the index is of a child");
			taffy.remove(old).expect("a live node has a taffy node");
			id = parent;
		}
	}

	fn held_by(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
		let children = self.live(id).children.iter().copied();
		children.filter(|&child| !matches!(self.live(child).place, Place::OverlayOf(_)))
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

/// Lays out `from` and the nodes inside it in `available`, and adds them to `laid_out`, `from`
/// first and each node after the one it is a child of. An overlay is not inside the node it is a
/// child of: it is laid out on its own.
fn lay_out(
	taffy: &mut TaffyTree<NodeId>, nodes: &Nodes, laid_out: &mut Vec<NodeId>, from: NodeId,
	available: taffy::Size<AvailableSpace>,
	mut measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
) {
	let taffy_node = nodes.live(from).taffy;
	taffy
		.compute_layout_with_measure(taffy_node, available, |inputs, _, node, style| {
			// The lengths that `compute_leaf_layout` takes as the node's own and passes, less the
			// padding, as the space available.
			let decided = match inputs.sizing_mode {
				SizingMode::ContentSize => inputs.known_dimensions,
				SizingMode::InherentSize => inputs.known_dimensions.or(style
					.size
					.maybe_resolve(inputs.parent_size, |_, _| 0.)
					.maybe_apply_aspect_ratio(style.aspect_ratio)),
			};
			taffy::compute_leaf_layout(
				inputs,
				style,
				|_, _| 0.,
				|_, space| {
					let Some(&mut node) = node else {
						return taffy::Size::ZERO;
					};
					let constraints = Size {
						width: constraint(space.width, decided.width.is_some()),
						height: constraint(space.height, decided.height.is_some()),
					};
					// taffy keeps the decided lengths whatever the node measures.
					let Size { width, height } = if let Size {
						width: Constraint::Exactly(width),
						height: Constraint::Exactly(height),
					} = constraints
					{
						Size { width, height }
					} else {
						let entry = nodes.live(node);
						measure(
							MeasuredNode {
								id: node,
								kind: entry.kind,
								version: entry.content_version,
							},
							constraints,
						)
					};
					taffy::Size { width, height }
				},
			)
		})
		.expect("a live node has a taffy node");

	let mut next = laid_out.len();
	laid_out.push(from);
	while let Some(&id) = laid_out.get(next) {
		next += 1;
		laid_out.extend(nodes.held_by(id));
	}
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

fn slot_index(id: NodeId) -> usize {
	usize::try_from(id.0).expect("a `u32` fits in `usize` on every supported target")
}

fn list(nodes: &mut Vec<NodeId>, id: NodeId, listed: bool) {
	let at = nodes.iter().position(|&node| node == id);
	match (at, listed) {
		(None, true) => nodes.push(id),
		(Some(at), false) => {
			nodes.swap_remove(at);
		}
		_ => {}
	}
}

/// `compute_leaf_layout` has already set a length taffy knows as the space available, and taken
/// the node's padding off. The length is the node's own if the layout has `decided` it.
fn constraint(space: AvailableSpace, decided: bool) -> Constraint {
	match space {
		AvailableSpace::Definite(length) if decided => Constraint::Exactly(length.max(0.)),
		AvailableSpace::Definite(length) => Constraint::AtMost(length.max(0.)),
		AvailableSpace::MinContent => Constraint::MinContent,
		AvailableSpace::MaxContent => Constraint::MaxContent,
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
