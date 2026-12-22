use std::iter;
use std::rc::Rc;

use gpui_android_wire::{NodeId, PointerEvents};
use gpui_util::collections::{FxBuildHasher, FxHashMap, FxHashSet};
use indexmap::IndexMap;
use smallvec::SmallVec;

use crate::android::{
	ChosenAction, ImageLoadEvent, ListScrollState, ReceivedContent, RefreshEvent, ReorderEvent,
	ReportedMetrics, SelectionLayout,
};
use crate::focus::TrackedFocus;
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
	/// Targets with listeners for a mouse outside them in paint order, avoiding full-table scans
	/// on pointer up/cancel.
	outside: Vec<(NodeId, Rc<EventTarget>)>,
	focus_count: u32,
	key_listener_count: u32,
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
	/// Whether any has listeners for a mouse outside it.
	pub(crate) has_outside: bool,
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
	pub(crate) fn with_capacity(capacity: usize) -> Self {
		Self {
			entries: IndexMap::with_capacity_and_hasher(capacity, FxBuildHasher),
			outside: Vec::new(),
			focus_count: 0,
			key_listener_count: 0,
		}
	}

	/// Makes `node` a target inside `parent`, the nearest target around it.
	pub(crate) fn insert(&mut self, node: NodeId, target: EventTarget, parent: Option<NodeId>) {
		self.insert_rc(node, Rc::new(target), parent);
	}

	/// Makes `node` a target backed by an existing shared `EventTarget` inside `parent`.
	pub(crate) fn insert_rc(
		&mut self, node: NodeId, target: Rc<EventTarget>, parent: Option<NodeId>,
	) {
		let adds_outside = target.listeners.listen_outside();
		let adds_focus = target.focus.is_some();
		let adds_keys = target_listens_to_keys(&target);
		let outside_target = adds_outside.then(|| Rc::clone(&target));
		let previous = self.entries.insert(node, Entry { target, parent });
		let had_previous = previous.is_some();
		let (had_outside, had_focus, had_keys) = match previous {
			Some(prev) => (
				prev.target.listeners.listen_outside(),
				prev.target.focus.is_some(),
				target_listens_to_keys(&prev.target),
			),
			None => (false, false, false),
		};
		if adds_focus != had_focus {
			if adds_focus {
				self.focus_count += 1;
			} else {
				self.focus_count -= 1;
			}
		}
		if adds_keys != had_keys {
			if adds_keys {
				self.key_listener_count += 1;
			} else {
				self.key_listener_count -= 1;
			}
		}
		match (had_outside, outside_target) {
			(false, Some(target)) if !had_previous => self.outside.push((node, target)),
			(false, Some(_)) => self.rebuild_outside(),
			(true, None) => self.outside.retain(|(id, _)| *id != node),
			(true, Some(target)) => {
				if let Some((_, slot)) = self.outside.iter_mut().find(|(id, _)| *id == node) {
					*slot = target;
				}
			}
			(false, None) => {}
		}
	}

	fn rebuild_outside(&mut self) {
		self.outside.clear();
		for (&node, entry) in &self.entries {
			if entry.target.listeners.listen_outside() {
				self.outside.push((node, Rc::clone(&entry.target)));
			}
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
		self.insert_rc(node, Rc::clone(&entry.target), parent);
		true
	}

	pub(crate) fn reserve(&mut self, additional: usize) {
		self.entries.reserve(additional);
	}

	pub(crate) fn entries_from(
		&self, from: usize,
	) -> impl Iterator<Item = (NodeId, &Rc<EventTarget>, Option<NodeId>)> {
		self.entries
			.get_range(from..)
			.into_iter()
			.flat_map(|slice| slice.iter())
			.map(|(&node, entry)| (node, &entry.target, entry.parent))
	}

	pub(crate) fn len(&self) -> usize {
		self.entries.len()
	}

	pub(crate) fn has_outside(&self) -> bool {
		!self.outside.is_empty()
	}

	/// Removes `node` while preserving paint order of remaining targets.
	pub(crate) fn remove(&mut self, node: NodeId) -> Option<RemovedTarget> {
		let entry = self.entries.shift_remove(&node)?;
		if entry.target.listeners.listen_outside() {
			self.outside.retain(|(id, _)| *id != node);
		}
		let had_focus = entry.target.focus.is_some();
		let had_keys = target_listens_to_keys(&entry.target);
		if had_focus {
			self.focus_count -= 1;
		}
		if had_keys {
			self.key_listener_count -= 1;
		}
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
			if entry.target.listeners.listen_outside() {
				summary.has_outside = true;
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
		let mut outside = Vec::new();
		let mut focus_count = 0;
		let mut key_listener_count = 0;
		for (&node, entry) in self.entries.iter().take(len) {
			if entry.target.listeners.listen_outside() {
				outside.push((node, Rc::clone(&entry.target)));
			}
			if entry.target.focus.is_some() {
				focus_count += 1;
			}
			if target_listens_to_keys(&entry.target) {
				key_listener_count += 1;
			}
			entries.insert(node, entry.clone());
		}
		Self {
			entries,
			outside,
			focus_count,
			key_listener_count,
		}
	}

	/// Reorders existing entries to match `order`.
	pub(crate) fn reorder(&mut self, order: impl Iterator<Item = NodeId>) {
		let mut reordered = IndexMap::with_capacity_and_hasher(self.entries.len(), FxBuildHasher);
		self.outside.clear();
		for id in order {
			if let Some(entry) = self.entries.swap_remove(&id) {
				if entry.target.listeners.listen_outside() {
					self.outside.push((id, Rc::clone(&entry.target)));
				}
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

	/// The listener of the text input `node` for content that the user gives it, if it still has
	/// one.
	pub(crate) fn content_received(
		&self, node: NodeId,
	) -> Option<&ElementListener<ReceivedContent>> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.receive_content.as_ref())
	}

	/// The listener of the selectable text `node` for the actions of its selection menu, which the
	/// host reported the user chose one of.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for them. A host shows the actions only of the texts it
	/// was given the labels of, so that is a bug in the host.
	pub(crate) fn selection_acted(&self, node: NodeId) -> &ElementListener<ChosenAction> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.selection_action.as_ref())
			.expect(
				"the host reported a selection action of a text that had no listener for it then",
			)
	}

	/// The listener of the text `node` for how it is laid out, which the host reported.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it. A host reports the layout only of the texts it was
	/// told to, so that is a bug in the host.
	pub(crate) fn text_laid_out(&self, node: NodeId) -> &ElementListener<ReportedMetrics> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.text_layout.as_ref())
			.expect("the host reported the layout of a text that had no listener for it then")
	}

	/// The listener of the text input `node` for where its cursor and its selection are drawn, which
	/// the host reported.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it. A host reports them only of the inputs it was told
	/// to, so that is a bug in the host.
	pub(crate) fn selection_laid_out(&self, node: NodeId) -> &ElementListener<SelectionLayout> {
		self.entries
			.get(&node)
			.and_then(|entry| entry.target.listeners.selection_layout.as_ref())
			.expect("the host reported the selection of an input that had no listener for it then")
	}

	/// The listener of the image `node` for the end of a load of its image, if it has one.
	pub(crate) fn image_loaded(&self, node: NodeId) -> Option<&ElementListener<ImageLoadEvent>> {
		self.entries
			.get(&node)?
			.target
			.listeners
			.image_load
			.as_ref()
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

	/// The scroll state listener of the list `node`, which the host reported started or stopped
	/// scrolling.
	///
	/// # Panics
	///
	/// Panics if `node` has none. A host reports the scroll states only of the lists it was told
	/// to, so that is a bug in the host.
	pub(crate) fn scroll_state_changed(&self, node: NodeId) -> &ElementListener<ListScrollState> {
		self.entries
			.get(&node)
			.and_then(|entry| {
				entry
					.target
					.listeners
					.list
					.as_deref()?
					.scroll_state
					.as_ref()
			})
			.expect("the host reported a scroll state of a list that had no listener for it then")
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

	/// The listeners of `node`, which the host reported a raw pointer over.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host reports raw pointers only over the nodes it
	/// was told to, so that is a bug in the host.
	pub(crate) fn pointed(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.pointer.is_empty())
			.expect("the host reported a raw pointer over a node that had no listener for it then")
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

	/// The listeners of `node`, which an accessibility service asked for a custom action of.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for one. A host offers custom actions only on the nodes
	/// it was told have them, so that is a bug in the host.
	pub(crate) fn custom_acted(&self, node: NodeId) -> &Listeners {
		self.listeners_with(node, |listeners| !listeners.custom_action.is_empty())
			.expect("the host reported a custom action on a node that had none then")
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

	/// The listeners of every target with some for a mouse outside it that a pointer over `nodes` is
	/// not over: all but those of the nodes and of the targets around them, in the order the targets
	/// were inserted.
	pub(crate) fn outside(
		&self, nodes: impl IntoIterator<Item = NodeId>,
	) -> impl Iterator<Item = &Listeners> {
		enum Over {
			Empty,
			Small(SmallVec<[NodeId; 16]>),
			Large(FxHashSet<NodeId>),
		}
		impl Over {
			fn contains(&self, id: NodeId) -> bool {
				match self {
					Self::Empty => false,
					Self::Small(nodes) => nodes.contains(&id),
					Self::Large(nodes) => nodes.contains(&id),
				}
			}
		}

		let over = if self.outside.is_empty() {
			Over::Empty
		} else {
			let mut path: SmallVec<[NodeId; 16]> = SmallVec::new();
			for node in nodes {
				let mut next = Some(node);
				while let Some(id) = next.filter(|id| !path.contains(id)) {
					path.push(id);
					next = self.entry(id).next_out();
				}
			}
			if path.is_empty() {
				Over::Empty
			} else if path.len() <= 16 {
				Over::Small(path)
			} else {
				Over::Large(path.into_iter().collect())
			}
		};
		self.outside
			.iter()
			.filter(move |(id, _)| !over.contains(*id))
			.map(|(_, target)| &target.listeners)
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

	/// Whether `node` or a target around it tracks `handle`, even from within one that holds its
	/// events, as for a key.
	pub(crate) fn tracked_around(&self, node: Option<NodeId>, handle: &WeakFocusHandle) -> bool {
		let entry = |node| self.entries.get(&node);
		iter::successors(node.and_then(entry), |at| at.parent.and_then(entry))
			.any(|entry| entry.target.focus.as_ref() == Some(handle))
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
		self.key_listener_count > 0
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
	pub(crate) fn focusables(&self) -> Vec<TrackedFocus> {
		if self.focus_count == 0 {
			return Vec::new();
		}
		let mut focusables = Vec::with_capacity(
			usize::try_from(self.focus_count).expect("a tree has fewer than usize::MAX focusables"),
		);
		// For each target inside a focusable, the index in `focusables` of the target or of the
		// nearest one around it that tracks a handle. A target is inserted after those around it.
		let mut nearest: FxHashMap<NodeId, usize> = FxHashMap::default();
		for (&id, entry) in &self.entries {
			let around = entry
				.parent
				.and_then(|parent| nearest.get(&parent).copied());
			let at = match &entry.target.focus {
				Some(handle) => {
					focusables.push(TrackedFocus {
						handle: handle.clone(),
						parent: around,
					});
					Some(focusables.len() - 1)
				}
				None => around,
			};
			if let Some(index) = at {
				nearest.insert(id, index);
			}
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

fn target_listens_to_keys(target: &EventTarget) -> bool {
	target
		.listeners
		.keys
		.as_deref()
		.is_some_and(KeyListeners::listen_to_keys)
}

#[cfg(test)]
mod tests {
	use std::cell::RefCell;

	use super::*;

	fn mouse_up_out_target(id: u32, log: &Rc<RefCell<Vec<u32>>>) -> EventTarget {
		let log = Rc::clone(log);
		let mut listeners = Listeners::default();
		listeners
			.mouse_up_out
			.push(ElementListener::new(move |_, _, _| {
				log.borrow_mut().push(id);
			}));
		EventTarget {
			listeners,
			clickable: false,
			focus: None,
			key_context: None,
			holds_events: false,
		}
	}

	fn plain_target() -> EventTarget {
		EventTarget {
			listeners: Listeners::default(),
			clickable: true,
			focus: None,
			key_context: None,
			holds_events: false,
		}
	}

	fn key_target() -> EventTarget {
		let mut listeners = Listeners::default();
		listeners
			.keys_mut()
			.down
			.push(ElementListener::new(|_, _, _| {}));
		EventTarget {
			listeners,
			clickable: false,
			focus: None,
			key_context: None,
			holds_events: false,
		}
	}

	#[test]
	fn outside_handles_empty_shallow_and_deep_paths_in_paint_order() {
		let mut targets = EventTargets::default();
		targets.insert(NodeId(0), plain_target(), None);
		assert_eq!(targets.outside(Some(NodeId(0))).count(), 0);

		// Build a chain 20 deep (> 16 SmallVec cutoff) plus two siblings off the chain.
		let log = Rc::new(RefCell::new(Vec::new()));
		let mut targets = EventTargets::default();
		for i in 0..20_u32 {
			let parent = i.checked_sub(1).map(NodeId);
			let target = if i % 4 == 0 {
				mouse_up_out_target(i, &log)
			} else {
				plain_target()
			};
			targets.insert(NodeId(i), target, parent);
		}
		targets.insert(NodeId(100), mouse_up_out_target(100, &log), Some(NodeId(0)));
		targets.insert(NodeId(101), mouse_up_out_target(101, &log), None);

		// Shallow path: NodeId(3) -> 2 -> 1 -> 0 (only 0 is on path; 4, 8, 12, 16, 100, 101 outside)
		assert_eq!(targets.outside(Some(NodeId(3))).count(), 6);
		// Deep path: NodeId(19) -> ... -> 0 (0, 4, 8, 12, 16 on path; only 100, 101 outside)
		assert_eq!(targets.outside(Some(NodeId(19))).count(), 2);
		// None: all 7 mouse_up_out targets outside.
		assert_eq!(targets.outside(None).count(), 7);

		// Removing a mouse_up_out target updates outside and preserves paint order.
		targets.remove(NodeId(100));
		assert_eq!(targets.outside(Some(NodeId(19))).count(), 1);

		// Overwriting a plain target at index 1 with a mouse_up_out target preserves paint order.
		targets.insert(NodeId(1), mouse_up_out_target(1, &log), Some(NodeId(0)));
		assert_eq!(targets.outside(Some(NodeId(19))).count(), 1);
		assert_eq!(targets.outside(None).count(), 7);
		assert_eq!(targets.outside[1].0, NodeId(1));

		// clone_prefix keeps only targets in the prefix and updates counters.
		let prefix = targets.clone_prefix(5);
		assert_eq!(prefix.outside.len(), 3); // 0, 1, 4
	}

	#[test]
	fn key_listener_counter_tracks_insert_overwrite_remove_and_prefix() {
		let mut targets = EventTargets::default();
		assert!(!targets.listen_to_keys());
		assert!(targets.focusables().is_empty());

		targets.insert(NodeId(0), key_target(), None);
		assert!(targets.listen_to_keys());

		targets.insert(NodeId(0), plain_target(), None);
		assert!(!targets.listen_to_keys());

		targets.insert(NodeId(1), key_target(), Some(NodeId(0)));
		assert!(targets.listen_to_keys());
		assert!(!targets.clone_prefix(1).listen_to_keys());
		assert!(targets.clone_prefix(2).listen_to_keys());

		targets.remove(NodeId(1));
		assert!(!targets.listen_to_keys());
	}
}
