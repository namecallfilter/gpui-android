use std::mem;

use gpui_android_wire::{NodeId, NodeKind};

use super::{Node, Nodes};
use crate::event_targets::EventTargets;
use crate::tab_order::{AmongEquals, Stacking, TabNode, TabOrder, TabPath, TabStep};

/// The walk of a tree that finds the elements that track a focus handle.
struct Walk<'tree> {
	nodes: &'tree Nodes,
	targets: &'tree EventTargets,
	found: Vec<TabNode>,
	/// Where the topmost overlay that traps focus found so far is stacked, if one is found.
	trap: Option<Stacking>,
	/// The overlay, the groups and the lists around the node that the walk is at.
	around: TabPath,
}

/// The tab order of the trees under `roots`, which are walked only while they have a tab stop. What is
/// hidden is not in it, nor what is beneath an overlay that traps focus.
pub(super) fn tab_order(
	nodes: &Nodes, roots: impl Iterator<Item = NodeId>, targets: &EventTargets,
) -> TabOrder {
	if nodes.tab_stops == 0 {
		return TabOrder::default();
	}
	let mut walk = Walk {
		nodes,
		targets,
		found: Vec::new(),
		trap: None,
		around: TabPath::default(),
	};
	for root in roots {
		walk.add(root);
	}
	let trap = walk.trap;
	walk.found.retain(|node| node.path.overlay >= trap);
	TabOrder::new(walk.found)
}

fn is_stop(node: &Node) -> bool {
	node.props.tab_place().stop == Some(true)
}

impl Walk<'_> {
	fn add(&mut self, id: NodeId) {
		let node = self.nodes.get(id);
		if node.props.hides() {
			return;
		}
		let Some(overlay) = &node.overlay else {
			self.add_shown(id, node);
			return;
		};
		if overlay.trap_handle().is_some() {
			self.trap = self.trap.max(Some(overlay.stacking()));
		}
		let inside = TabPath {
			overlay: Some(overlay.stacking()),
			steps: Vec::new(),
		};
		let around = mem::replace(&mut self.around, inside);
		self.add_shown(id, node);
		self.around = around;
	}

	fn add_shown(&mut self, id: NodeId, node: &Node) {
		let place = node.props.tab_place();
		let step = |among_equals| TabStep {
			index: place.index(),
			among_equals,
		};
		let painted = step(AmongEquals::Painted(self.found.len()));
		if let Some(handle) = self.targets.focus_handle(id) {
			let mut path = self.around.clone();
			path.steps.push(painted);
			self.found.push(TabNode {
				path,
				handle,
				is_stop: is_stop(node),
			});
		}
		let around = self.around.steps.len();
		if place.group {
			self.around.steps.push(step(AmongEquals::Group));
		} else if node.kind == NodeKind::List {
			self.around.steps.push(painted);
		}
		for inside in node.inside() {
			self.add(inside);
		}
		self.around.steps.truncate(around);
	}
}
