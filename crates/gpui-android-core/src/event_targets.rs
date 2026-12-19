use std::iter;
use std::rc::Rc;

use gpui_android_wire::{NodeId, PointerEvents};
use gpui_util::collections::{FxBuildHasher, FxHashMap};
use indexmap::IndexMap;

use crate::android::{RefreshEvent, ReorderEvent};
use crate::focus::Focusable;
use crate::listeners::{ElementListener, KeyListeners, LayoutSpace, Listeners};
use crate::{KeyContext, WeakFocusHandle};

/// The nodes of one tree that the host reports events on: those with listeners; those that are
/// clickable only to be shown pressed, which have none; those that track a focus handle; those with
/// a key context; and overlays and elements that occlude, which hold the events in them.
///
/// A table is the listeners of one render. The host reports an event on the views it had when
/// the event happened, so the table of the tree those views show is kept until the host shows the
/// next one. A target of a view that a render kept is in the table of that render and in the one
/// before it, which share it.
///
/// The targets are kept in the order they were inserted, which is the order their views are
/// painted: an element before those in it and those after it.
#[derive(Debug, Default, Clone)]
pub(crate) struct EventTargets {
	entries: IndexMap<NodeId, Entry, FxBuildHasher>,
	mouse_up_out_count: u32,
}

#[derive(Debug)]
struct Entry {
	target: Rc<EventTarget>,
	/// The nearest node around this one that is a target too.
	parent: Option<NodeId>,
}

impl Clone for Entry {
	fn clone(&self) -> Self {
		Self {
			target: Rc::clone(&self.target),
			parent: self.parent,
		}
	}
}

/// What was removed from an [`EventTargets`] table.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RemovedTarget {
	pub(crate) had_focus: bool,
	pub(crate) had_keys: bool,
}

/// Whether targets appended since a recorded length tracked focus handles, and whether any
/// duplicated a handle already tracked earlier in the table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum AddedFocus {
	#[default]
	None,
	Unique,
	Duplicate,
}

/// Summary of targets appended to an [`EventTargets`] table since a recorded length.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AddedTargets {
	pub(crate) has_mouse_up_out: bool,
	pub(crate) focus: AddedFocus,
	pub(crate) has_keys: bool,
}

/// One node that the host reports events on.
#[derive(Debug)]
pub(crate) struct EventTarget {
	pub(crate) listeners: Listeners,
	/// Whether the host reports clicks on the node.
	pub(crate) clickable: bool,
	/// The handle the node's element tracks, which is focused while the node's view has focus.
	pub(crate) focus: Option<WeakFocusHandle>,
	/// What the key bindings whose context it is are looked up by.
	pub(crate) key_context: Option<KeyContext>,
	/// Whether no event goes out of the node to the targets around it, though it is inside them,
	/// as out of an overlay and out of an element that occludes.
	pub(crate) holds_events: bool,
}

impl Entry {
	/// The target that an event on this one goes on to.
	fn next_out(&self) -> Option<NodeId> {
		if self.target.holds_events {
			None
		} else {
			self.parent
		}
	}
}

impl EventTargets {
	/// Makes `node` a target inside `parent`, the nearest target around it.
	pub(crate) fn insert(&mut self, node: NodeId, target: EventTarget, parent: Option<NodeId>) {
		let adds_mouse_up_out = !target.listeners.mouse_up_out.is_empty();
		let target = Rc::new(target);
		if let Some(previous) = self.entries.insert(node, Entry { target, parent })
			&& !previous.target.listeners.mouse_up_out.is_empty()
		{
			self.mouse_up_out_count -= 1;
		}
		if adds_mouse_up_out {
			self.mouse_up_out_count += 1;
		}
	}

	/// Makes `node` the target that `source` is in `table`, now inside `parent`, the nearest
	/// target around it. Returns whether `source` is a target there: if not, nothing is inserted.
	pub(crate) fn insert_shared(
		&mut self, node: NodeId, table: &Self, source: NodeId, parent: Option<NodeId>,
	) -> bool {
		let Some(entry) = table.entries.get(&source) else {
			return false;
		};
		let adds_mouse_up_out = !entry.target.listeners.mouse_up_out.is_empty();
		let target = Rc::clone(&entry.target);
		if let Some(previous) = self.entries.insert(node, Entry { target, parent })
			&& !previous.target.listeners.mouse_up_out.is_empty()
		{
			self.mouse_up_out_count -= 1;
		}
		if adds_mouse_up_out {
			self.mouse_up_out_count += 1;
		}
		true
	}

	pub(crate) fn len(&self) -> usize {
		self.entries.len()
	}

	pub(crate) fn has_mouse_up_out(&self) -> bool {
		self.mouse_up_out_count > 0
	}

	/// Removes `node` while preserving paint order of remaining targets.
	pub(crate) fn remove(&mut self, node: NodeId) -> Option<RemovedTarget> {
		let entry = self.entries.shift_remove(&node)?;
		if !entry.target.listeners.mouse_up_out.is_empty() {
			self.mouse_up_out_count -= 1;
		}
		let had_focus = entry.target.focus.is_some();
		let had_keys = entry
			.target
			.listeners
			.keys
			.as_deref()
			.is_some_and(KeyListeners::listen_to_keys);
		Some(RemovedTarget {
			had_focus,
			had_keys,
		})
	}

	/// Summarizes the targets appended at indices `from..`.
	pub(crate) fn tail_summary(&self, from: usize) -> AddedTargets {
		let mut summary = AddedTargets::default();
		for index in from..self.entries.len() {
			let (_, entry) = self
				.entries
				.get_index(index)
				.expect("index is within entries");
			if !entry.target.listeners.mouse_up_out.is_empty() {
				summary.has_mouse_up_out = true;
			}
			if let Some(handle) = &entry.target.focus {
				if summary.focus == AddedFocus::None {
					summary.focus = AddedFocus::Unique;
				}
				if summary.focus != AddedFocus::Duplicate
					&& self.entries.get_range(..from).is_some_and(|prefix| {
						prefix
							.values()
							.any(|existing| existing.target.focus.as_ref() == Some(handle))
					}) {
					summary.focus = AddedFocus::Duplicate;
				}
			}
			if entry
				.target
				.listeners
				.keys
				.as_deref()
				.is_some_and(KeyListeners::listen_to_keys)
			{
				summary.has_keys = true;
			}
		}
		summary
	}

	/// Clones only the first `len` entries, representing the table before entries were appended.
	pub(crate) fn clone_prefix(&self, len: usize) -> Self {
		let mut entries = IndexMap::with_capacity_and_hasher(len, FxBuildHasher);
		let mut mouse_up_out_count = 0;
		for (&node, entry) in self.entries.iter().take(len) {
			if !entry.target.listeners.mouse_up_out.is_empty() {
				mouse_up_out_count += 1;
			}
			entries.insert(node, entry.clone());
		}
		Self {
			entries,
			mouse_up_out_count,
		}
	}

	/// Reorders existing entries to match `order`.
	pub(crate) fn reorder(&mut self, order: impl Iterator<Item = NodeId>) {
		let mut reordered = IndexMap::with_capacity_and_hasher(self.entries.len(), FxBuildHasher);
		for id in order {
			if let Some(entry) = self.entries.swap_remove(&id) {
				reordered.insert(id, entry);
			}
		}
		debug_assert!(
			self.entries.is_empty(),
			"every event target belongs to a live node in the tree"
		);
		self.entries = reordered;
	}

	/// Whether a click that goes on to `node`, the nearest target around where it is made, reaches
	/// a click listener there or around it.
	pub(crate) fn clicked(&self, node: Option<NodeId>) -> bool {
		self.path(node).any(|listeners| !listeners.click.is_empty())
	}

	/// The listeners a click on `node` reaches, in the order it reaches them: the node's own,
	/// then those of each target around it, from the nearest out.
	///
	/// # Panics
	///
	/// Panics if `node` is not clickable. A host reports clicks only on the nodes it was told
	/// are clickable, so that is a bug in the host.
	pub(crate) fn click_path(&self, node: NodeId) -> impl Iterator<Item = &Listeners> {
		assert!(
			self.entries
				.get(&node)
				.is_some_and(|entry| entry.target.clickable),
			"the host reported a click on a node that was not clickable then"
		);
		self.path(Some(node))
	}

	/// The listeners that a long press on `node`, which the host reported, reaches: the node's
	/// own if it has any, and else those of the nearest target around it that has some.
	///
	/// # Panics
	///
	/// Panics if neither `node` nor a target around it has a listener for one. A host reports a
	/// long press only on the nodes it was told are long pressable, so that is a bug in the host.
	pub(crate) fn long_pressed(&self, node: NodeId) -> &Listeners {
		self.path(self.entries.contains_key(&node).then_some(node))
			.find(|listeners| !listeners.long_press.is_empty())
			.expect("the host reported a long press on a node that had no listener for it then")
	}

	/// The listeners of `node`, which the host reported a double tap on.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host reports a double tap only on the nodes it
	/// was told are double tappable, so that is a bug in the host.
	pub(crate) fn double_tapped(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.double_tap.is_empty())
			.expect("the host reported a double tap on a node that had no listener for it then")
	}

	/// The listener of the text `node`, which the host reported a tap on a range of.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host reports a tap on a range only of the texts
	/// it was given ranges of, so that is a bug in the host.
	pub(crate) fn text_clicked(&self, node: NodeId) -> &ElementListener<usize> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.text_click.as_ref())
			.expect("the host reported a tap on a range of a text that had no listener for it then")
	}

	/// The long press listener of the text `node`, which the host reported a long press on a range
	/// of.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host reports a long press on a range only of the
	/// texts it was given ranges of, so that is a bug in the host.
	pub(crate) fn text_long_pressed(&self, node: NodeId) -> &ElementListener<usize> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.text_long_press.as_ref())
			.expect(
				"the host reported a long press on a range of a text that had no listener for it then",
			)
	}

	/// The refresh listener of the list `node`, which the host reported a pull of.
	///
	/// # Panics
	///
	/// Panics if `node` has none. A host reports a pull only of the lists it was told the user can
	/// pull, so that is a bug in the host.
	pub(crate) fn pulled_to_refresh(&self, node: NodeId) -> &ElementListener<RefreshEvent> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.list.as_deref()?.refresh.as_ref())
			.expect("the host reported a pull of a list that had no refresh listener then")
	}

	/// The reorder listener of the list `node`, which the host reported a drag of an item of.
	///
	/// # Panics
	///
	/// Panics if `node` has none. A host reports a drag only of the lists it was told the user can
	/// reorder, so that is a bug in the host.
	pub(crate) fn reordered(&self, node: NodeId) -> &ElementListener<ReorderEvent> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.list.as_deref()?.reorder.as_ref())
			.expect("the host reported a drag in a list that had no reorder listener then")
	}

	/// The listeners of `node`, which the host reported that a mouse hovers over, or no longer does.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it. A host reports the hover only of the nodes it was
	/// told to, so that is a bug in the host.
	pub(crate) fn hovered(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.hover.is_empty())
			.expect("the host reported the hover of a node that had no listener for it then")
	}

	/// The listeners of `node`, whose range an accessibility service asked for an action on.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host reports a range action only on the nodes
	/// it was told are adjustable, so that is a bug in the host.
	pub(crate) fn adjusted(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.range_action.is_empty())
			.expect("the host reported a range action on a node that was not adjustable then")
	}

	/// The listeners of `node`, which an accessibility service asked to dismiss.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it. A host reports a dismiss only on the nodes it was
	/// told are dismissable, so that is a bug in the host.
	pub(crate) fn dismissed(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.dismiss_action.is_empty())
			.expect("the host reported a dismiss on a node that was not dismissable then")
	}

	/// The listeners of `node`, whose frame in `space` the host reported.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for its frame in `space`. A host reports the frame only of
	/// the nodes it was told to, so that is a bug in the host.
	pub(crate) fn laid_out(&self, node: NodeId, space: LayoutSpace) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.layout(space).is_empty())
			.expect("the host reported the frame of a node that had no listener for it then")
	}

	/// The listeners of `node`, which the host reported back on.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for back. A host reports back only on the nodes it was
	/// told have back listeners, so that is a bug in the host.
	pub(crate) fn backed(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.back.is_empty())
			.expect("the host reported back on a node that had no listener for it then")
	}

	/// The listeners of the overlay `node`, which the host reported a touch outside of, if it has
	/// any for that. A host reports it on any overlay, whatever its listeners.
	pub(crate) fn clicked_outside(&self, node: NodeId) -> Option<&Listeners> {
		self.listeners_with(node, |listeners| !listeners.click_outside.is_empty())
	}

	/// Whether `node` is the target `around` or a target inside it.
	pub(crate) fn within(&self, node: NodeId, around: NodeId) -> bool {
		let mut next = Some(node);
		while let Some(id) = next {
			if id == around {
				return true;
			}
			let Some(entry) = self.entries.get(&id) else {
				return false;
			};
			next = entry.parent;
		}
		false
	}

	/// The listeners an event of a pointer over `node` reaches, in the order it reaches them:
	/// the node's own, then those of each target around it, from the nearest out. A pointer over
	/// no target reaches none.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for a pointer. A host reports a pointer only on the
	/// nodes it was told to, so that is a bug in the host.
	pub(crate) fn pointer_path(&self, node: Option<NodeId>) -> impl Iterator<Item = &Listeners> {
		let has_pointer_listeners = |node| {
			self.entries
				.get(&node)
				.is_some_and(|entry| entry.target.listeners.pointer_events() != PointerEvents::None)
		};
		assert!(
			node.is_none_or(has_pointer_listeners),
			"the host reported a pointer on a node that had no listener for one then"
		);
		self.path(node)
	}

	/// The listeners of every target that a pointer over `node` is not over: all but those of
	/// the node and of the targets around it, in the order the targets were inserted.
	pub(crate) fn outside(&self, node: Option<NodeId>) -> impl Iterator<Item = &Listeners> {
		let mut over = Vec::new();
		let mut next = node;
		while let Some(id) = next {
			over.push(id);
			next = self.entry(id).next_out();
		}
		self.entries
			.iter()
			.filter(move |(id, _)| !over.contains(id))
			.map(|(_, entry)| &entry.target.listeners)
	}

	/// The targets that a key reaches while `node` has focus, from the outermost in: those around it,
	/// even from within one that holds its events, and its own. There are none if `node` is no target.
	pub(crate) fn key_path(&self, node: Option<NodeId>) -> Vec<&EventTarget> {
		let entry = |node| self.entries.get(&node);
		let outwards = iter::successors(node.and_then(entry), |at| at.parent.and_then(entry));
		let mut path: Vec<_> = outwards.map(|entry| &*entry.target).collect();
		path.reverse();
		path
	}

	/// The targets with focus-within listeners that input focus is inside while `node` has it,
	/// from the innermost out: `node` and those around it, even from within one that holds its
	/// events, as for a key.
	pub(crate) fn focus_within(&self, node: Option<NodeId>) -> Vec<NodeId> {
		let entry = |node| self.entries.get(&node).map(|entry| (node, entry));
		let outwards = iter::successors(node.and_then(entry), |(_, at)| at.parent.and_then(entry));
		let within = outwards.filter(|(_, entry)| !entry.target.listeners.focus_within.is_empty());
		within.map(|(id, _)| id).collect()
	}

	/// The listeners of `node` for input focus that moves into it or out of it, if it is a target
	/// that has any.
	pub(crate) fn focused_within(&self, node: NodeId) -> Option<&Listeners> {
		self.listeners_with(node, |listeners| !listeners.focus_within.is_empty())
	}

	pub(crate) fn contains(&self, node: NodeId) -> bool {
		self.entries.contains_key(&node)
	}

	/// Whether a target has a listener for keys.
	pub(crate) fn listen_to_keys(&self) -> bool {
		let mut targets = self.entries.values();
		targets.any(|entry| {
			let keys = entry.target.listeners.keys.as_deref();
			keys.is_some_and(KeyListeners::listen_to_keys)
		})
	}

	/// The node whose element tracks `handle`, or the last inserted of them if more than one
	/// does.
	pub(crate) fn node_tracking(&self, handle: &WeakFocusHandle) -> Option<NodeId> {
		let tracks = |entry: &Entry| entry.target.focus.as_ref() == Some(handle);
		let mut targets = self.entries.iter().rev();
		targets.find(|(_, entry)| tracks(entry)).map(|(&id, _)| id)
	}

	/// The handle that the element of `node` tracks, if `node` is a target that tracks one.
	pub(crate) fn focus_handle(&self, node: NodeId) -> Option<WeakFocusHandle> {
		self.entries.get(&node)?.target.focus.clone()
	}

	/// The targets that track a focus handle, in the order they were inserted.
	pub(crate) fn focusables(&self) -> Vec<Focusable> {
		let mut focusables = Vec::new();
		// For each target, the index in `focusables` of the target or of the nearest one around
		// it that tracks a handle. A target is inserted after those around it.
		let mut nearest: FxHashMap<NodeId, Option<usize>> = FxHashMap::default();
		for (&id, entry) in &self.entries {
			let around = entry.parent.and_then(|parent| nearest[&parent]);
			let at = match &entry.target.focus {
				Some(handle) => {
					focusables.push(Focusable {
						handle: handle.clone(),
						parent: around,
					});
					Some(focusables.len() - 1)
				}
				None => around,
			};
			nearest.insert(id, at);
		}
		focusables
	}

	fn listeners_with(
		&self, node: NodeId, wanted: impl FnOnce(&Listeners) -> bool,
	) -> Option<&Listeners> {
		let listeners = &self.entries.get(&node)?.target.listeners;
		wanted(listeners).then_some(listeners)
	}

	fn path(&self, node: Option<NodeId>) -> impl Iterator<Item = &Listeners> {
		let mut next = node;
		iter::from_fn(move || {
			let entry = self.entry(next?);
			next = entry.next_out();
			Some(&entry.target.listeners)
		})
	}

	fn entry(&self, node: NodeId) -> &Entry {
		self.entries
			.get(&node)
			.expect("a pointer is over a target, and a target is inside targets of its table")
	}
}
