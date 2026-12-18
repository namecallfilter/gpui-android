//! How the children that a parent renders are given the nodes it had for them.

use std::iter;

use gpui_android_wire::NodeId;
use gpui_util::collections::FxHashMap;

use super::{Lowered, Nodes};
use crate::{ElementId, EntityId};

/// What matches an element with the node its parent had for it, wherever that node was among its
/// siblings.
#[derive(Clone, Copy)]
pub(super) enum Key<'element> {
	Id(&'element ElementId),
	View(EntityId),
}

/// Where the nodes that have a key were among their siblings.
#[derive(Default)]
struct Keyed {
	by_id: FxHashMap<ElementId, usize>,
	by_view: FxHashMap<EntityId, usize>,
}

/// The nodes that a parent had for its children, which its children are given where they fit.
pub(super) struct OldChildren {
	/// The nodes, in order.
	pub(super) nodes: Vec<NodeId>,
	reused: Vec<bool>,
	/// Built for the first child with a key that is not where it was.
	keyed: Option<Keyed>,
	/// Where the search for the next node without a key starts.
	next_without_key: usize,
}

impl Lowered {
	fn key(&self) -> Option<Key<'_>> {
		match self {
			Self::Node(element) => element.id().map(Key::Id),
			Self::View(view) => Some(Key::View(view.entity_id())),
		}
	}
}

impl Keyed {
	/// Where each of the nodes `old` that has a key and is not reused is among them.
	fn new(nodes: &Nodes, old: &[NodeId], reused: &[bool]) -> Self {
		let mut keyed = Self::default();
		let unused = iter::zip(old, reused)
			.enumerate()
			.filter(|(_, (_, reused))| !**reused);
		for (index, (&id, _)) in unused {
			// An id is copied because the node it is read from changes as the children after
			// this one are reconciled.
			match nodes.get(id).key() {
				Some(Key::Id(element_id)) => {
					keyed.by_id.insert(element_id.clone(), index);
				}
				Some(Key::View(view)) => {
					keyed.by_view.insert(view, index);
				}
				None => {}
			}
		}
		keyed
	}

	fn index_of(&self, key: Key<'_>) -> Option<usize> {
		match key {
			Key::Id(element_id) => self.by_id.get(element_id),
			Key::View(view) => self.by_view.get(&view),
		}
		.copied()
	}
}

impl OldChildren {
	pub(super) fn new(nodes: Vec<NodeId>) -> Self {
		Self {
			reused: vec![false; nodes.len()],
			nodes,
			keyed: None,
			next_without_key: 0,
		}
	}

	/// The node that `child`, the child at `index`, is given, if it fits one.
	pub(super) fn give(&mut self, nodes: &Nodes, index: usize, child: &Lowered) -> Option<NodeId> {
		// A node that was reused is passed over, here and in `keyed`: if its view rendered an
		// element that the node does not fit, the node has lost the key it had.
		let candidate = match child.key() {
			Some(_) if self.can_reuse(nodes, index, child) => Some(index),
			Some(key) => self
				.keyed
				.get_or_insert_with(|| Keyed::new(nodes, &self.nodes, &self.reused))
				.index_of(key),
			None => {
				let has_no_key = |index: usize| {
					!self.reused[index] && nodes.get(self.nodes[index]).key().is_none()
				};
				let found =
					(self.next_without_key..self.nodes.len()).find(|&index| has_no_key(index));
				self.next_without_key = found.map_or(self.nodes.len(), |index| index + 1);
				found
			}
		};
		let index = candidate.filter(|&index| self.can_reuse(nodes, index, child))?;
		self.reused[index] = true;
		Some(self.nodes[index])
	}

	fn can_reuse(&self, nodes: &Nodes, index: usize, child: &Lowered) -> bool {
		self.nodes
			.get(index)
			.is_some_and(|&id| !self.reused[index] && nodes.get(id).shows(child))
	}

	/// The nodes that no child was given.
	pub(super) fn unused(&self) -> impl Iterator<Item = NodeId> {
		let unused = iter::zip(&self.nodes, &self.reused).filter(|(_, reused)| !**reused);
		unused.map(|(&id, _)| id)
	}
}
