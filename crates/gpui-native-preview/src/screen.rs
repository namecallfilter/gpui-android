use gpui_native_wire::{NodeId, NodeKind};

use crate::view_node::ViewNode;

/// What the screen shows, as one layout left it.
pub(crate) struct Screen {
	pub(crate) tree: ViewNode,
	/// The overlays that are shown, from the bottom one to the top one.
	pub(crate) overlays: Vec<Overlay>,
	pub(crate) back_handlers: Vec<BackHandler>,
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

/// What a host reports of a touch.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Touch {
	Click(NodeId),
	/// A touch outside the overlay.
	Outside(NodeId),
}

impl Screen {
	/// What a tap at (`x`, `y`) has the host report, in order: as it goes down, a touch outside
	/// each overlay that is not modal and that it is not on, and as it ends, a click on the node it
	/// reaches, or a touch outside the modal overlay that it is beneath.
	///
	/// A tap is on an overlay where one of the overlay's children is, and on the window's content
	/// where it is on no overlay. It reaches the top node there that is clickable, as Android hands
	/// a touch to the views under it from the top one down.
	pub(crate) fn touches(&self, x: f32, y: f32) -> Vec<Touch> {
		let layers: Vec<&ViewNode> = self
			.overlays
			.iter()
			.map(|overlay| self.node(overlay.node))
			.collect();
		let on = layers.iter().rposition(|layer| {
			let mut children = layer.children.iter();
			children.any(|child| child.kind != NodeKind::Overlay && child.bounds.contains(x, y))
		});
		let mut touches = Vec::new();
		for (index, overlay) in self.overlays.iter().enumerate() {
			if !overlay.modal && on != Some(index) {
				touches.push(Touch::Outside(overlay.node));
			}
		}
		let modal = self.overlays.iter().rposition(|overlay| overlay.modal);
		if let Some(modal) = modal.filter(|&modal| on.is_none_or(|on| on < modal)) {
			touches.push(Touch::Outside(self.overlays[modal].node));
		} else {
			let layer = on.map_or(&self.tree, |on| layers[on]);
			touches.extend(clicked(layer, x, y).map(Touch::Click));
		}
		touches
	}

	/// The node that back goes to: of those shown with a back handler and beneath no modal
	/// overlay, the one whose handler was given last.
	pub(crate) fn back_handler(&self) -> Option<NodeId> {
		let modal = self.overlays.iter().rposition(|overlay| overlay.modal);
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

	/// Whether the node `inner` is the node `outer` or is shown in it.
	pub(crate) fn holds(&self, outer: NodeId, inner: NodeId) -> bool {
		let outer = self.tree.find(|node| node.id == outer);
		outer.is_some_and(|outer| outer.find(|node| node.id == inner).is_some())
	}

	fn node(&self, id: NodeId) -> &ViewNode {
		self.tree
			.find(|node| node.id == id)
			.expect("a node that is shown is in the tree")
	}
}

/// The top node at (`x`, `y`) that is clickable, of `node` and those shown in it but in its
/// overlays.
fn clicked(node: &ViewNode, x: f32, y: f32) -> Option<NodeId> {
	if !node.bounds.contains(x, y) {
		return None;
	}
	let children = node.children.iter().rev();
	let child = children
		.filter(|child| child.kind != NodeKind::Overlay)
		.find_map(|child| clicked(child, x, y));
	child.or(node.clickable.then_some(node.id))
}
