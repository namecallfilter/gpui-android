use std::mem;

use gpui_android_wire::{NodeId, NodeKind};

use super::{Node, Nodes};
use crate::event_targets::EventTargets;
use crate::tab_order::{AmongEquals, TabNode, TabOrder, TabPath, TabStep};

/// The walk of a tree that finds the elements that track a focus handle.
struct Walk<'tree> {
	nodes: &'tree Nodes,
	targets: &'tree EventTargets,
	found: Vec<TabNode>,
	/// The order that the topmost modal overlay found so far was mounted in, or 0 for none.
	modal: u32,
	/// The overlay, the groups and the lists around the node that the walk is at.
	around: TabPath,
}

/// The tab order of the tree under `root`, which is walked only while it has a tab stop. What is
/// hidden is not in it, nor what is beneath a modal overlay, which takes no focus.
pub(super) fn tab_order(nodes: &Nodes, root: NodeId, targets: &EventTargets) -> TabOrder {
	let mut all = nodes.slots.iter().flatten();
	if !all.any(is_stop) {
		return TabOrder::default();
	}
	let mut walk = Walk {
		nodes,
		targets,
		found: Vec::new(),
		modal: 0,
		around: TabPath::default(),
	};
	walk.add(root);
	let modal = walk.modal;
	walk.found.retain(|node| node.path.overlay >= modal);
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
		if overlay.modal_handle().is_some() {
			self.modal = self.modal.max(overlay.order());
		}
		let inside = TabPath {
			overlay: overlay.order(),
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
