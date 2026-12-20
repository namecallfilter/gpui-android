use std::cmp::Reverse;

use gpui_android_wire::NodeId;

use super::{Node, Nodes};
use crate::event_targets::EventTargets;
use crate::tab_order::Stacking;
use crate::{App, FocusHandle, WeakFocusHandle, Window};

/// What the tree keeps of an overlay.
#[derive(Debug)]
pub(super) struct Overlay {
	stacking: Stacking,
	/// Present while the overlay traps focus.
	trap: Option<FocusTrap>,
}

/// The focus that an overlay that traps focus takes while it is shown.
#[derive(Debug)]
pub(super) struct FocusTrap {
	/// The handle the overlay's node tracks.
	handle: FocusHandle,
	/// Whether the overlay is shown: neither it nor a node it is in is hidden.
	shown: bool,
	/// The handle that had focus when the overlay was shown, which focus returns to.
	return_to: Option<WeakFocusHandle>,
}

/// How an update moves focus as it shows and hides overlays that trap focus, which it does once
/// it has placed every element: an overlay takes focus as the window has it then.
#[derive(Debug, Default)]
pub(super) struct FocusMoves {
	/// The overlays that were shown trapping focus and are gone or no longer trap it, with where
	/// they were stacked.
	/// Each keeps its handle until the update ends, which the focus of one above it can go back
	/// to on its way down.
	giving_back: Vec<(Stacking, NodeId, FocusTrap)>,
}

impl Overlay {
	pub(super) fn order(&self) -> u32 {
		self.stacking.order
	}

	pub(super) fn stacking(&self) -> Stacking {
		self.stacking
	}

	/// The handle that the overlay's node tracks while it traps focus.
	pub(super) fn trap_handle(&self) -> Option<&FocusHandle> {
		self.trap.as_ref().map(|trap| &trap.handle)
	}

	/// Moves `overlay`'s state to what an update gave it: stacked as `stacking` says, and trapping
	/// focus with `handle` if it has one. Records in `moves` the focus that it gives back.
	pub(super) fn update(
		overlay: &mut Option<Self>, id: NodeId, stacking: Stacking, handle: Option<FocusHandle>,
		moves: &mut FocusMoves,
	) {
		let overlay = overlay.get_or_insert(Self {
			stacking,
			trap: None,
		});
		overlay.stacking = stacking;
		match (overlay.trap.take(), handle) {
			(Some(mut trap), Some(handle)) => {
				trap.handle = handle;
				overlay.trap = Some(trap);
			}
			(Some(trap), None) => moves.gone(overlay.stacking, id, trap),
			(None, Some(handle)) => {
				overlay.trap = Some(FocusTrap {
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
		if let Some(trap) = self.trap {
			moves.gone(self.stacking, id, trap);
		}
	}
}

impl FocusMoves {
	pub(super) fn is_empty(&self) -> bool {
		self.giving_back.is_empty()
	}

	fn gone(&mut self, stacking: Stacking, id: NodeId, trap: FocusTrap) {
		if trap.shown {
			self.giving_back.push((stacking, id, trap));
		}
	}

	/// Moves focus as the update recorded here does, once it is done, and as it showed and hid
	/// the overlays that trap focus in the tree under `root`: `before` is the event targets of the tree as
	/// it was and `after` those of the tree as it is.
	///
	/// The overlays that trap focus and are shown stack by their z-index, and then in the order
	/// they were mounted: the topmost has focus, and each returns it to what had it before it,
	/// which for all but the lowest is in the one beneath it. One that goes or is hidden leaves
	/// the stack, from the topmost down, and gives focus back if it is the topmost. Then each one
	/// that is shown and was not joins it, again from the topmost down, and takes focus if it is
	/// the topmost. A change of an overlay's z-index alone moves no focus: it restacks the
	/// overlay for those that join or leave the stack after it.
	pub(super) fn apply(
		mut self, nodes: &mut Nodes, root: NodeId, before: &EventTargets, after: &EventTargets,
		window: &mut Window, cx: &mut App,
	) {
		// The overlays that stay shown, and those that are shown and were not, with where they are
		// stacked.
		let mut stack = Vec::new();
		let mut showing = Vec::new();
		for (id, shown) in focus_traps(nodes, root) {
			let overlay = nodes.get_mut(id).overlay.as_mut();
			let overlay = overlay.expect("the node of an overlay keeps its state");
			let stacking = overlay.stacking;
			let trap = overlay.trap.as_mut();
			let trap = trap.expect("the overlays found trap focus");
			match (trap.shown, shown) {
				(true, true) => stack.push((stacking, id)),
				(false, true) => showing.push((stacking, id)),
				(true, false) => {
					let hidden = FocusTrap {
						handle: trap.handle.clone(),
						shown: false,
						return_to: trap.return_to.take(),
					};
					self.giving_back.push((stacking, id, hidden));
				}
				(false, false) => {}
			}
			trap.shown = shown;
		}
		stack.sort_unstable();

		// The handle the host has focused, which it keeps until it is told otherwise, as it is once
		// the overlays that go have given focus back.
		let mut shown = window.focus_state().shown().cloned();
		self.giving_back
			.sort_unstable_by_key(|&(stacking, ..)| Reverse(stacking));
		for (stacking, id, trap) in self.giving_back {
			if let Some(index) = above(&stack, stacking) {
				trap_mut(nodes, stack[index].1).return_to = trap.return_to;
				continue;
			}
			if is_inside(shown.as_ref(), id, before) {
				shown.clone_from(&trap.return_to);
			}
			if is_inside(window.focus_state().target(), id, before) {
				match trap.return_to.as_ref().and_then(WeakFocusHandle::upgrade) {
					Some(handle) => window.focus(&handle, cx),
					None => window.blur(cx),
				}
			}
		}

		showing.sort_unstable_by_key(|&(stacking, _)| Reverse(stacking));
		for (stacking, id) in showing {
			let index = above(&stack, stacking);
			if let Some(index) = index {
				let upper = stack[index].1;
				let return_to = trap_mut(nodes, upper).return_to.take();
				let trap = trap_mut(nodes, id);
				trap.return_to = return_to;
				let handle = trap.handle.downgrade();
				trap_mut(nodes, upper).return_to = Some(handle);
			} else {
				let trap = trap_mut(nodes, id);
				let focus = window.focus_state();
				// The app can focus an element inside the overlay in the turn that shows it.
				if is_inside(focus.target(), id, after) {
					trap.return_to = shown.take();
				} else {
					trap.return_to = focus.target().cloned();
					window.focus(&trap.handle, cx);
				}
			}
			stack.insert(index.unwrap_or(stack.len()), (stacking, id));
		}
	}
}

/// The index in `stack`, which is in the order the overlays are stacked in, of the overlay just
/// above one stacked as `stacking` says, if one is.
fn above(stack: &[(Stacking, NodeId)], stacking: Stacking) -> Option<usize> {
	let index = stack.partition_point(|&(other, _)| other < stacking);
	(index < stack.len()).then_some(index)
}

fn trap_mut(nodes: &mut Nodes, id: NodeId) -> &mut FocusTrap {
	let overlay = nodes.get_mut(id).overlay.as_mut();
	let trap = overlay.and_then(|overlay| overlay.trap.as_mut());
	trap.expect("an overlay in the stack traps focus until the update ends")
}

/// Each overlay that traps focus in the tree under `root`, with whether it is shown. The tree is
/// walked only while it has one.
fn focus_traps(nodes: &Nodes, root: NodeId) -> Vec<(NodeId, bool)> {
	let mut found = Vec::new();
	if nodes.overlays.iter().any(|&id| traps_focus(nodes.get(id))) {
		walk(nodes, root, false, &mut found);
	}
	found
}

fn traps_focus(node: &Node) -> bool {
	node.overlay
		.as_ref()
		.is_some_and(|overlay| overlay.trap.is_some())
}

/// Adds to `found` each overlay that traps focus in the subtree of `id`, which is in a hidden node if
/// `hidden`, with whether it is shown.
fn walk(nodes: &Nodes, id: NodeId, hidden: bool, found: &mut Vec<(NodeId, bool)>) {
	let node = nodes.get(id);
	let hidden = hidden || node.props.hides();
	if traps_focus(node) {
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
