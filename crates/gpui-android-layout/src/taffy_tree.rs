use std::slice;

use gpui_android_wire::NodeId;
use taffy::{
	AvailableSpace, BlockContext, CacheTree, DetailedGridInfo, DetailedLayoutInfo, Display, Layout,
	LayoutBlockContainer, LayoutContainingBlock, LayoutFlexboxContainer, LayoutGridContainer,
	LayoutInput, LayoutOutput, LayoutPartialTree, MaybeResolve, RunMode, SizingMode,
	TraversePartialTree, TraverseTree, compute_block_layout, compute_cached_layout,
	compute_flexbox_layout, compute_grid_layout, compute_hidden_layout, compute_leaf_layout,
	compute_oof_layout, compute_root_layout,
};

use crate::geometry::{Constraint, Size};
use crate::layout_tree::{Nodes, list, slot_index};
use crate::measure_cache::MeasuredNode;
use crate::style::LayoutStyle;

const NO_DETAILED: DetailedLayoutInfo<String> = DetailedLayoutInfo::None;

/// Compact per-node layout geometry and dirty-rounding state stored in a dense array on [`Nodes`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct NodeLayout {
	pub(crate) unrounded_layout: Layout,
	pub(crate) final_layout: Layout,
	/// Cumulative unrounded origin passed from the parent or containing block on the last rounding
	/// pass; `(NaN, NaN)` until rounded so the first visible pass always rounds.
	pub(crate) rounded_parent_origin: (f32, f32),
	/// Whether this node's own `unrounded_layout` changed since `final_layout` was computed.
	pub(crate) self_round_dirty: bool,
	/// Whether this node or any descendant (in-flow or hoisted) may need re-rounding.
	pub(crate) subtree_round_dirty: bool,
	/// Whether `Nodes::hoisted` currently holds any out-of-flow children for this node.
	pub(crate) has_hoisted: bool,
}

impl NodeLayout {
	#[inline]
	pub(crate) fn new() -> Self {
		Self {
			unrounded_layout: Layout::new(),
			final_layout: Layout::new(),
			rounded_parent_origin: (f32::NAN, f32::NAN),
			self_round_dirty: true,
			subtree_round_dirty: true,
			has_hoisted: false,
		}
	}
}

/// Computes layout and dirty-only rounding for `root` directly over `nodes`.
pub(crate) fn compute_and_round(
	nodes: &mut Nodes, root: NodeId, available: taffy::Size<AvailableSpace>,
	measure: impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
) {
	let mut view = LayoutView { nodes, measure };
	compute_root_layout(&mut view, to_taffy(root), available);
	round_dirty(view.nodes, root, 0.0, 0.0);
}

struct LayoutView<'a, F> {
	nodes: &'a mut Nodes,
	measure: F,
}

pub(crate) struct ChildIter<'a>(slice::Iter<'a, NodeId>);

impl Iterator for ChildIter<'_> {
	type Item = taffy::NodeId;

	#[inline]
	fn next(&mut self) -> Option<Self::Item> {
		self.0.next().copied().map(to_taffy)
	}
}

impl<F> TraversePartialTree for LayoutView<'_, F> {
	type ChildIter<'a>
		= ChildIter<'a>
	where
		Self: 'a;

	#[inline]
	fn child_ids(&self, parent_node_id: taffy::NodeId) -> Self::ChildIter<'_> {
		ChildIter(self.nodes.children[slot_index(from_taffy(parent_node_id))].iter())
	}

	#[inline]
	fn child_count(&self, parent_node_id: taffy::NodeId) -> usize {
		self.nodes.children[slot_index(from_taffy(parent_node_id))].len()
	}

	#[inline]
	fn get_child_id(&self, parent_node_id: taffy::NodeId, child_index: usize) -> taffy::NodeId {
		to_taffy(self.nodes.children[slot_index(from_taffy(parent_node_id))][child_index])
	}
}

impl<F> TraverseTree for LayoutView<'_, F> {}

impl<F> CacheTree for LayoutView<'_, F> {
	#[inline]
	fn cache_get(&self, node_id: taffy::NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
		self.nodes.caches[slot_index(from_taffy(node_id))].get(input)
	}

	#[inline]
	fn cache_store(
		&mut self, node_id: taffy::NodeId, input: &LayoutInput, layout_output: LayoutOutput,
	) {
		self.nodes.caches[slot_index(from_taffy(node_id))].store(input, layout_output);
	}

	#[inline]
	fn cache_clear(&mut self, node_id: taffy::NodeId) {
		self.nodes.caches[slot_index(from_taffy(node_id))].clear();
	}
}

impl<F> LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	#[inline]
	fn compute_child(
		&mut self, taffy_id: taffy::NodeId, inputs: LayoutInput,
		block_ctx: Option<&mut BlockContext<'_>>,
	) -> LayoutOutput {
		let id = from_taffy(taffy_id);
		let index = slot_index(id);
		if inputs.run_mode == RunMode::PerformHiddenLayout {
			let layout = &mut self.nodes.layouts[index];
			layout.final_layout = Layout::with_order(0);
			layout.unrounded_layout = Layout::with_order(0);
			layout.rounded_parent_origin = (f32::NAN, f32::NAN);
			layout.self_round_dirty = false;
			layout.subtree_round_dirty = false;
			if layout.has_hoisted {
				self.nodes.clear_hoisted(id);
			}
			return compute_hidden_layout(self, taffy_id);
		}

		compute_cached_layout(self, taffy_id, inputs, |tree, taffy_id, inputs| {
			let id = from_taffy(taffy_id);
			let index = slot_index(id);
			tree.nodes.layouts[index].subtree_round_dirty = true;
			if inputs.run_mode == RunMode::PerformLayout && tree.nodes.layouts[index].has_hoisted {
				// Always clear stale hoisted children before computing OOF boxes, even if the
				// node is now a leaf or has no OOF candidates (avoids Taffy #1354 natively).
				tree.nodes.clear_hoisted(id);
			}
			let display_mode = tree.nodes.styles[index].display;
			let has_children = !tree.nodes.children[index].is_empty();

			let mut output = match (display_mode, has_children) {
				(Display::None, _) => {
					if tree.nodes.layouts[index].has_hoisted {
						tree.nodes.clear_hoisted(id);
					}
					let out = compute_hidden_layout(tree, taffy_id);
					let layout = &mut tree.nodes.layouts[index];
					layout.self_round_dirty = true;
					layout.subtree_round_dirty = true;
					out
				}
				(Display::Block, true) => compute_block_layout(tree, taffy_id, inputs, block_ctx),
				(Display::FlowRoot, true) => compute_block_layout(tree, taffy_id, inputs, None),
				(Display::Flex, true) => compute_flexbox_layout(tree, taffy_id, inputs),
				(Display::Grid, true) => compute_grid_layout(tree, taffy_id, inputs),
				(_, false) => {
					let LayoutView { nodes, measure } = tree;
					let style = &nodes.styles[index];
					if nodes.live(id).is_measured() {
						compute_measured_leaf(nodes, id, inputs, measure)
					} else if style.infers_length {
						let rows = |_, space| nodes.rows_size(id, space);
						compute_leaf_layout(inputs, style, |_, _| 0., rows)
					} else {
						compute_leaf_layout(inputs, style, |_, _| 0., |_, _| taffy::Size::ZERO)
					}
				}
			};

			if inputs.run_mode == RunMode::PerformLayout {
				compute_oof_layout(tree, taffy_id, &mut output);
			}

			output
		})
	}
}

impl<F> LayoutPartialTree for LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	type CoreContainerStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;
	type CustomIdent = String;

	#[inline]
	fn get_core_container_style(&self, node_id: taffy::NodeId) -> Self::CoreContainerStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(node_id))]
	}

	#[inline]
	fn set_unrounded_layout(&mut self, node_id: taffy::NodeId, layout: &Layout) {
		let slot = &mut self.nodes.layouts[slot_index(from_taffy(node_id))];
		if slot.unrounded_layout != *layout {
			slot.unrounded_layout = *layout;
			slot.self_round_dirty = true;
			slot.subtree_round_dirty = true;
		}
	}

	#[inline]
	fn compute_child_layout(
		&mut self, node_id: taffy::NodeId, inputs: LayoutInput,
	) -> LayoutOutput {
		self.compute_child(node_id, inputs, None)
	}
}

impl<F> LayoutContainingBlock for LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	type OofItemStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;

	#[inline]
	fn get_oof_item_style(&self, node_id: taffy::NodeId) -> Self::OofItemStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(node_id))]
	}

	#[inline]
	fn clear_hoisted_children(&mut self, node_id: taffy::NodeId) {
		let id = from_taffy(node_id);
		if self.nodes.layouts[slot_index(id)].has_hoisted {
			self.nodes.clear_hoisted(id);
			self.nodes.layouts[slot_index(id)].subtree_round_dirty = true;
		}
	}

	#[inline]
	fn add_hoisted_children(&mut self, node_id: taffy::NodeId, hoisted: &[taffy::NodeId]) {
		if hoisted.is_empty() {
			return;
		}
		let id = from_taffy(node_id);
		let layout = &mut self.nodes.layouts[slot_index(id)];
		layout.has_hoisted = true;
		layout.subtree_round_dirty = true;
		self.nodes
			.hoisted
			.entry(id)
			.or_default()
			.extend(hoisted.iter().copied().map(from_taffy));
	}

	#[inline]
	fn get_detailed_layout_info(
		&self, node_id: taffy::NodeId,
	) -> &DetailedLayoutInfo<Self::CustomIdent> {
		if self.nodes.detailed.is_empty() {
			return &NO_DETAILED;
		}
		self.nodes
			.detailed
			.get(&from_taffy(node_id))
			.unwrap_or(&NO_DETAILED)
	}
}

impl<F> LayoutBlockContainer for LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	type BlockContainerStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;
	type BlockItemStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;

	#[inline]
	fn get_block_container_style(&self, node_id: taffy::NodeId) -> Self::BlockContainerStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(node_id))]
	}

	#[inline]
	fn get_block_child_style(&self, child_node_id: taffy::NodeId) -> Self::BlockItemStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(child_node_id))]
	}

	#[inline]
	fn compute_block_child_layout(
		&mut self, node_id: taffy::NodeId, inputs: LayoutInput,
		block_ctx: Option<&mut BlockContext<'_>>,
	) -> LayoutOutput {
		self.compute_child(node_id, inputs, block_ctx)
	}
}

impl<F> LayoutFlexboxContainer for LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	type FlexboxContainerStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;
	type FlexboxItemStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;

	#[inline]
	fn get_flexbox_container_style(
		&self, node_id: taffy::NodeId,
	) -> Self::FlexboxContainerStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(node_id))]
	}

	#[inline]
	fn get_flexbox_child_style(&self, child_node_id: taffy::NodeId) -> Self::FlexboxItemStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(child_node_id))]
	}
}

impl<F> LayoutGridContainer for LayoutView<'_, F>
where
	F: FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
{
	type GridContainerStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;
	type GridItemStyle<'a>
		= &'a LayoutStyle
	where
		Self: 'a;

	#[inline]
	fn get_grid_container_style(&self, node_id: taffy::NodeId) -> Self::GridContainerStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(node_id))]
	}

	#[inline]
	fn get_grid_child_style(&self, child_node_id: taffy::NodeId) -> Self::GridItemStyle<'_> {
		&self.nodes.styles[slot_index(from_taffy(child_node_id))]
	}

	#[inline]
	fn set_detailed_grid_info(
		&mut self, node_id: taffy::NodeId, detailed_grid_info: DetailedGridInfo<Self::CustomIdent>,
	) {
		self.nodes.detailed.insert(
			from_taffy(node_id),
			DetailedLayoutInfo::Grid(Box::new(detailed_grid_info)),
		);
	}
}

/// Rounds only dirty subtrees and subtrees whose cumulative unrounded origin changed, matching
/// `taffy::round_layout` bit-for-bit while skipping clean subtrees in O(1).
fn round_dirty(nodes: &mut Nodes, id: NodeId, parent_x: f32, parent_y: f32) {
	let index = slot_index(id);
	let layout = &mut nodes.layouts[index];
	let origin_changed = parent_x.to_bits() != layout.rounded_parent_origin.0.to_bits()
		|| parent_y.to_bits() != layout.rounded_parent_origin.1.to_bits();
	if !layout.subtree_round_dirty && !layout.self_round_dirty && !origin_changed {
		return;
	}
	let unrounded = layout.unrounded_layout;
	let cumulative_x = parent_x + unrounded.location.x;
	let cumulative_y = parent_y + unrounded.location.y;
	if layout.self_round_dirty || origin_changed {
		layout.final_layout = round_one(unrounded, parent_x, parent_y, cumulative_x, cumulative_y);
		layout.rounded_parent_origin = (parent_x, parent_y);
		layout.self_round_dirty = false;
	}
	layout.subtree_round_dirty = false;
	let has_hoisted = layout.has_hoisted;
	if nodes.styles[index].display == Display::None {
		return;
	}

	let child_count = nodes.children[index].len();
	for child_index in 0..child_count {
		let child = nodes.children[index][child_index];
		let child_style = &nodes.styles[slot_index(child)];
		let is_oof = child_style.position.is_out_of_flow() && child_style.display != Display::None;
		if !is_oof {
			round_dirty(nodes, child, cumulative_x, cumulative_y);
		}
	}
	if has_hoisted {
		let hoisted_count = nodes.hoisted.get(&id).map_or(0, Vec::len);
		for hoisted_index in 0..hoisted_count {
			let child = nodes.hoisted[&id][hoisted_index];
			round_dirty(nodes, child, cumulative_x, cumulative_y);
		}
	}
}

#[inline]
fn round_one(
	unrounded: Layout, parent_x: f32, parent_y: f32, cumulative_x: f32, cumulative_y: f32,
) -> Layout {
	let mut layout = unrounded;
	let round_parent_x = parent_x.round();
	let round_parent_y = parent_y.round();
	let round_cum_x = cumulative_x.round();
	let round_cum_y = cumulative_y.round();
	let round_right = (cumulative_x + unrounded.size.width).round();
	let round_bottom = (cumulative_y + unrounded.size.height).round();

	layout.location.x = round_cum_x - round_parent_x;
	layout.location.y = round_cum_y - round_parent_y;
	layout.size.width = round_right - round_cum_x;
	layout.size.height = round_bottom - round_cum_y;
	layout.scrollbar_size.width = unrounded.scrollbar_size.width.round();
	layout.scrollbar_size.height = unrounded.scrollbar_size.height.round();
	layout.border.left = (cumulative_x + unrounded.border.left).round() - round_cum_x;
	layout.border.right =
		round_right - (cumulative_x + unrounded.size.width - unrounded.border.right).round();
	layout.border.top = (cumulative_y + unrounded.border.top).round() - round_cum_y;
	layout.border.bottom =
		round_bottom - (cumulative_y + unrounded.size.height - unrounded.border.bottom).round();
	layout.padding.left = (cumulative_x + unrounded.padding.left).round() - round_cum_x;
	layout.padding.right =
		round_right - (cumulative_x + unrounded.size.width - unrounded.padding.right).round();
	layout.padding.top = (cumulative_y + unrounded.padding.top).round() - round_cum_y;
	layout.padding.bottom =
		round_bottom - (cumulative_y + unrounded.size.height - unrounded.padding.bottom).round();
	layout
}

#[inline]
fn to_taffy(id: NodeId) -> taffy::NodeId {
	taffy::NodeId::from(u64::from(id.0))
}

#[inline]
fn from_taffy(id: taffy::NodeId) -> NodeId {
	NodeId(u32::try_from(u64::from(id)).expect("taffy NodeId originated from wire NodeId"))
}

/// Lays out `id`, a node that the host measures, and notes whether it could.
fn compute_measured_leaf(
	nodes: &mut Nodes, id: NodeId, inputs: LayoutInput,
	measure: &mut impl FnMut(MeasuredNode, Size<Constraint>) -> Size<f32>,
) -> LayoutOutput {
	let style = &nodes.styles[slot_index(id)];
	let meta = nodes.live(id);
	let node = MeasuredNode {
		id,
		kind: meta.kind,
		version: meta.content_version,
	};
	// The lengths that `compute_leaf_layout` takes as the node's own and passes, less the padding,
	// as the space available.
	let decided = match inputs.sizing_mode {
		SizingMode::ContentSize => inputs.known_dimensions,
		SizingMode::InherentSize => inputs.known_dimensions.or(style
			.size
			.maybe_resolve(inputs.parent_size, |_, _| 0.)
			.maybe_apply_aspect_ratio(style.aspect_ratio)),
	};
	let mut unmeasured = None;
	let size = |_, space: taffy::Size<AvailableSpace>| {
		let constraints = Size {
			width: constraint(space.width, decided.width.is_some()),
			height: constraint(space.height, decided.height.is_some()),
		};
		// taffy keeps the decided lengths whatever the node measures.
		if let Size {
			width: Constraint::Exactly(width),
			height: Constraint::Exactly(height),
		} = constraints
		{
			return taffy::Size { width, height };
		}
		let Size { width, height } = measure(node, constraints);
		unmeasured = Some(height.is_nan());
		if height.is_nan() {
			taffy::Size::ZERO
		} else {
			taffy::Size { width, height }
		}
	};
	let output = compute_leaf_layout(inputs, style, |_, _| 0., size);
	if let Some(unmeasured) = unmeasured {
		list(&mut nodes.unmeasured, id, unmeasured);
	}
	output
}

/// `compute_leaf_layout` has already set a length taffy knows as the space available, and taken
/// the node's padding off. The length is the node's own if the layout has `decided` it.
#[inline]
fn constraint(space: AvailableSpace, decided: bool) -> Constraint {
	match space {
		AvailableSpace::Definite(length) if decided => Constraint::Exactly(length.max(0.)),
		AvailableSpace::Definite(length) => Constraint::AtMost(length.max(0.)),
		AvailableSpace::MinContent => Constraint::MinContent,
		AvailableSpace::MaxContent => Constraint::MaxContent,
	}
}
