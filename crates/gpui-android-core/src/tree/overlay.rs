use std::cmp::Reverse;

use gpui_android_wire::NodeId;

use super::{Node, Nodes};
use crate::event_targets::EventTargets;
use crate::{App, FocusHandle, WeakFocusHandle, Window};

/// What the tree keeps of an overlay.
#[derive(Debug)]
pub(super) struct Overlay {
	/// Where the overlay comes in the order the window's overlays were mounted in.
	order: u32,
	/// Present while the overlay is modal.
	modal: Option<Modal>,
}

/// The focus that a modal overlay takes while it is shown.
#[derive(Debug)]
pub(super) struct Modal {
	/// The handle the overlay's node tracks.
	handle: FocusHandle,
	/// Whether the overlay is shown: neither it nor a node it is in is hidden.
	shown: bool,
	/// The handle that had focus when the overlay was shown, which focus returns to.
	return_to: Option<WeakFocusHandle>,
}

/// How an update moves focus as it shows and hides modal overlays, which it does once it has
/// placed every element: an overlay takes focus as the window has it then.
#[derive(Debug, Default)]
pub(super) struct FocusMoves {
	/// The overlays that were shown modal and are gone or are no longer modal, with their order.
	/// Each keeps its handle until the update ends, which the focus of one above it can go back
	/// to on its way down.
	giving_back: Vec<(u32, NodeId, Modal)>,
}

impl Overlay {
	pub(super) fn order(&self) -> u32 {
		self.order
	}

	/// The handle that the overlay's node tracks while it is modal.
	pub(super) fn modal_handle(&self) -> Option<&FocusHandle> {
		self.modal.as_ref().map(|modal| &modal.handle)
	}

	/// Moves `overlay`'s state to what an update gave it: the `order`th mounted if it is new, and
	/// modal with `handle` if it has one. Records in `moves` the focus that it gives back.
	pub(super) fn update(
		overlay: &mut Option<Self>, id: NodeId, order: u32, handle: Option<FocusHandle>,
		moves: &mut FocusMoves,
	) {
		let overlay = overlay.get_or_insert(Self { order, modal: None });
		match (overlay.modal.take(), handle) {
			(Some(mut modal), Some(handle)) => {
				modal.handle = handle;
				overlay.modal = Some(modal);
			}
			(Some(modal), None) => moves.gone(overlay.order, id, modal),
			(None, Some(handle)) => {
				overlay.modal = Some(Modal {
					handle,
					shown: false,
					return_to: None,
				});
			}
			(None, None) => {}
		}
	}

	/// Records in `moves` that the overlay `id` is deleted.
	pub(super) fn deleted(self, id: NodeId, moves: &mut FocusMoves) {
		if let Some(modal) = self.modal {
			moves.gone(self.order, id, modal);
		}
	}
}

impl FocusMoves {
	pub(super) fn is_empty(&self) -> bool {
		self.giving_back.is_empty()
	}

	fn gone(&mut self, order: u32, id: NodeId, modal: Modal) {
		if modal.shown {
			self.giving_back.push((order, id, modal));
		}
	}

	/// Moves focus as the update recorded here does, once it is done, and as it showed and hid
	/// the modal overlays in the tree under `root`: `before` is the event targets of the tree as
	/// it was and `after` those of the tree as it is.
	///
	/// The modal overlays that are shown stack in the order they were mounted: the topmost has
	/// focus, and each returns it to what had it before it, which for all but the lowest is in
	/// the one beneath it. One that goes or is hidden leaves the stack, from the one mounted last
	/// to the one mounted first, and gives focus back if it is the topmost. Then each one that is
	/// shown and was not joins it, again from the one mounted last, and takes focus if it is the
	/// topmost.
	pub(super) fn apply(
		mut self, nodes: &mut Nodes, root: NodeId, before: &EventTargets, after: &EventTargets,
		window: &mut Window, cx: &mut App,
	) {
		// The overlays that stay shown, and those that are shown and were not, with their order.
		let mut stack = Vec::new();
		let mut showing = Vec::new();
		for (id, shown) in modal_overlays(nodes, root) {
			let overlay = nodes.get_mut(id).overlay.as_mut();
			let overlay = overlay.expect("the node of an overlay keeps its state");
			let order = overlay.order;
			let modal = overlay.modal.as_mut();
			let modal = modal.expect("the overlays found are modal");
			match (modal.shown, shown) {
				(true, true) => stack.push((order, id)),
				(false, true) => showing.push((order, id)),
				(true, false) => {
					let hidden = Modal {
						handle: modal.handle.clone(),
						shown: false,
						return_to: modal.return_to.take(),
					};
					self.giving_back.push((order, id, hidden));
				}
				(false, false) => {}
			}
			modal.shown = shown;
		}
		stack.sort_unstable();

		// The handle the host has focused, which it keeps until it is told otherwise, as it is once
		// the overlays that go have given focus back.
		let mut shown = window.focus_state().shown().cloned();
		self.giving_back
			.sort_unstable_by_key(|&(order, ..)| Reverse(order));
		for (order, id, modal) in self.giving_back {
			if let Some(index) = above(&stack, order) {
				modal_mut(nodes, stack[index].1).return_to = modal.return_to;
				continue;
			}
			if is_inside(shown.as_ref(), id, before) {
				shown.clone_from(&modal.return_to);
			}
			if is_inside(window.focus_state().target(), id, before) {
				match modal.return_to.as_ref().and_then(WeakFocusHandle::upgrade) {
					Some(handle) => window.focus(&handle, cx),
					None => window.blur(cx),
				}
			}
		}

		showing.sort_unstable_by_key(|&(order, _)| Reverse(order));
		for (order, id) in showing {
			let index = above(&stack, order);
			if let Some(index) = index {
				let upper = stack[index].1;
				let return_to = modal_mut(nodes, upper).return_to.take();
				let modal = modal_mut(nodes, id);
				modal.return_to = return_to;
				let handle = modal.handle.downgrade();
				modal_mut(nodes, upper).return_to = Some(handle);
			} else {
				let modal = modal_mut(nodes, id);
				let focus = window.focus_state();
				// The app can focus an element inside the overlay in the turn that shows it.
				if is_inside(focus.target(), id, after) {
					modal.return_to = shown.take();
				} else {
					modal.return_to = focus.target().cloned();
					window.focus(&modal.handle, cx);
				}
			}
			stack.insert(index.unwrap_or(stack.len()), (order, id));
		}
	}
}

/// The index in `stack`, which is in mount order, of the overlay just above the one mounted
/// `order`th, if one is.
fn above(stack: &[(u32, NodeId)], order: u32) -> Option<usize> {
	let index = stack.partition_point(|&(other, _)| other < order);
	(index < stack.len()).then_some(index)
}

fn modal_mut(nodes: &mut Nodes, id: NodeId) -> &mut Modal {
	let overlay = nodes.get_mut(id).overlay.as_mut();
	let modal = overlay.and_then(|overlay| overlay.modal.as_mut());
	modal.expect("an overlay in the stack is modal until the update ends")
}

/// Each modal overlay in the tree under `root`, with whether it is shown. The tree is walked only
/// while it has a modal overlay.
fn modal_overlays(nodes: &Nodes, root: NodeId) -> Vec<(NodeId, bool)> {
	let mut found = Vec::new();
	if nodes.overlays.iter().any(|&id| is_modal(nodes.get(id))) {
		walk(nodes, root, false, &mut found);
	}
	found
}

fn is_modal(node: &Node) -> bool {
	node.overlay
		.as_ref()
		.is_some_and(|overlay| overlay.modal.is_some())
}

/// Adds to `found` each modal overlay in the subtree of `id`, which is in a hidden node if
/// `hidden`, with whether it is shown.
fn walk(nodes: &Nodes, id: NodeId, hidden: bool, found: &mut Vec<(NodeId, bool)>) {
	let node = nodes.get(id);
	let hidden = hidden || node.props.hides();
	if is_modal(node) {
		found.push((id, !hidden));
	}
	for inside in node.inside() {
		walk(nodes, inside, hidden, found);
	}
}

fn is_inside(handle: Option<&WeakFocusHandle>, id: NodeId, targets: &EventTargets) -> bool {
	let node = handle.and_then(|handle| targets.node_tracking(handle));
	node.is_some_and(|node| targets.within(node, id))
}

/// The order of an overlay that is mounted now, where `mounted` overlays were before it.
pub(super) fn next_order(mounted: &mut u32) -> u32 {
	*mounted = mounted
		.checked_add(1)
		.expect("an app mounts fewer than 2^32 overlays");
	*mounted
}
