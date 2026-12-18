use std::collections::HashMap;

use gpui_android_wire::{NodeId, NodeKind};

use crate::view_node::ViewNode;

/// What the screen shows, as one layout left it.
pub(crate) struct Screen {
	pub(crate) tree: ViewNode,
	/// The overlays that are shown, from the bottom one to the top one.
	pub(crate) overlays: Vec<Overlay>,
	pub(crate) back_handlers: Vec<BackHandler>,
	/// What each node shown that takes a touch does with it.
	pub(crate) takes: HashMap<NodeId, Takes>,
}

pub(crate) struct Overlay {
	pub(crate) node: NodeId,
	pub(crate) modal: bool,
}

/// A node shown with a back handler.
pub(crate) struct BackHandler {
	pub(crate) node: NodeId,
	/// Where the handler comes in the order the window's back handlers were given in.
	pub(crate) order: u32,
	/// The overlay that the node is in, or `None` if it is in the window's content.
	pub(crate) overlay: Option<NodeId>,
}

/// What a node that takes a touch, and so keeps it from what is beneath, has the host report.
#[derive(Clone, Copy)]
pub(crate) enum Takes {
	Click,
	/// Input focus on the node, as a text input takes it.
	Focus,
	/// Nothing, as a node that scrolls or occludes what is beneath it, or a text that is
	/// selectable, reports nothing of a tap.
	Nothing,
}

/// What a tap has the host report.
pub(crate) struct Tap {
	/// The overlays that are not modal that the tap goes down outside of.
	pub(crate) outside: Vec<NodeId>,
	pub(crate) end: Option<End>,
}

/// What a host reports as a tap ends.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
	Click(NodeId),
	Focus(NodeId),
	/// A touch outside the modal overlay.
	Outside(NodeId),
}

impl Screen {
	/// What a tap at (`x`, `y`) has the host report: as it goes down, a touch outside each overlay
	/// that is not modal and that it is not on, and as it ends, what the node it reaches reports,
	/// or a touch outside the modal overlay that it is beneath.
	///
	/// A tap is on the overlay above the topmost modal one where one of the overlay's children is,
	/// or else on that modal one, or, with no modal overlay, on the window's content. It reaches
	/// the top node there that takes a touch, as Android hands a touch to the views under it from
	/// the top one down.
	pub(crate) fn tap(&self, x: f32, y: f32) -> Tap {
		let modal = self.modal();
		let is_on = |overlay: &Overlay| {
			let children = &self.node(overlay.node).children;
			let mut drawn = children
				.iter()
				.filter(|child| child.kind != NodeKind::Overlay);
			drawn.any(|child| child.bounds.contains(x, y))
		};
		let reachable = &self.overlays[modal.unwrap_or(0)..];
		let on = reachable.iter().rposition(is_on);
		let on = on.map(|on| on + modal.unwrap_or(0)).or(modal);
		let outside = self.overlays.iter().enumerate();
		let outside = outside.filter(|&(index, overlay)| !overlay.modal && on != Some(index));
		let end = match on {
			Some(on) if self.overlays[on].modal && !is_on(&self.overlays[on]) => {
				Some(End::Outside(self.overlays[on].node))
			}
			Some(on) => self.end(self.node(self.overlays[on].node), x, y),
			None => self.end(&self.tree, x, y),
		};
		Tap {
			outside: outside.map(|(_, overlay)| overlay.node).collect(),
			end,
		}
	}

	/// The node that back goes to: of those shown with a back handler and beneath no modal
	/// overlay, the one whose handler was given last.
	pub(crate) fn back_handler(&self) -> Option<NodeId> {
		let modal = self.modal();
		let layer = |overlay: Option<NodeId>| {
			let mut overlays = self.overlays.iter();
			overlays.position(|shown| Some(shown.node) == overlay)
		};
		let taking = self.back_handlers.iter().filter(|handler| {
			modal.is_none_or(|modal| layer(handler.overlay).is_some_and(|layer| layer >= modal))
		});
		taking
			.max_by_key(|handler| handler.order)
			.map(|handler| handler.node)
	}

	/// The first node that `matches` of those beneath no modal overlay: in the overlays from the
	/// top one down to the topmost modal one, or to the window's content if none is modal, each
	/// depth first.
	pub(crate) fn find(&self, mut matches: impl FnMut(&ViewNode) -> bool) -> Option<&ViewNode> {
		let modal = self.modal();
		let overlays = self.overlays[modal.unwrap_or(0)..].iter().rev();
		let content = modal.is_none().then_some(&self.tree);
		let mut layers = overlays
			.map(|overlay| self.node(overlay.node))
			.chain(content);
		layers.find_map(|layer| layer.find(&mut matches))
	}

	/// Whether the node `inner` is the node `outer` or is shown in it.
	pub(crate) fn holds(&self, outer: NodeId, inner: NodeId) -> bool {
		let outer = self.tree.find(|node| node.id == outer);
		outer.is_some_and(|outer| outer.find(|node| node.id == inner).is_some())
	}

	/// The index of the topmost modal overlay, if one is shown.
	fn modal(&self) -> Option<usize> {
		self.overlays.iter().rposition(|overlay| overlay.modal)
	}

	/// What a tap at (`x`, `y`) on `node` has the host report as it ends: what the top node there
	/// that takes a touch reports, of `node` and those shown in it but in its overlays.
	fn end(&self, node: &ViewNode, x: f32, y: f32) -> Option<End> {
		let (reached, takes) = self.taker(node, x, y)?;
		match takes {
			Takes::Click => Some(End::Click(reached)),
			Takes::Focus => Some(End::Focus(reached)),
			Takes::Nothing => None,
		}
	}

	fn taker(&self, node: &ViewNode, x: f32, y: f32) -> Option<(NodeId, Takes)> {
		if !node.bounds.contains(x, y) {
			return None;
		}
		let children = node.children.iter().rev();
		let child = children
			.filter(|child| child.kind != NodeKind::Overlay)
			.find_map(|child| self.taker(child, x, y));
		child.or_else(|| Some((node.id, *self.takes.get(&node.id)?)))
	}

	fn node(&self, id: NodeId) -> &ViewNode {
		self.tree
			.find(|node| node.id == id)
			.expect("a node that is shown is in the tree")
	}
}
