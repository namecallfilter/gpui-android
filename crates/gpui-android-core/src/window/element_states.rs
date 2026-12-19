use std::any::{Any, TypeId};
use std::collections::hash_map::Entry;
use std::fmt::{self, Debug, Formatter};
use std::iter;

use gpui_util::collections::FxHashMap;

use crate::{ElementId, EntityId};

/// What tells two states of a view's elements apart: the ids of the elements that a state is in
/// within the view, its own id, and its type.
type Key = (Vec<ElementId>, TypeId);

/// The states that a view's last render kept for its elements: the state of each of their
/// animations, and each state that [`Window::use_keyed_state`](crate::Window::use_keyed_state)
/// gave.
#[derive(Default)]
pub(crate) struct ElementStates(FxHashMap<Key, Box<dyn Any>>);

impl Debug for ElementStates {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_set()
			.entries(self.0.keys().map(|(ids, _)| ids))
			.finish()
	}
}

/// A view that is being rendered, with the states of its last render, which each of its elements
/// takes its state from, and those its elements keep now.
#[derive(Debug)]
pub(super) struct RenderingView {
	pub(super) view: EntityId,
	/// The name of the view's type.
	pub(super) view_type: &'static str,
	before: ElementStates,
	now: ElementStates,
	/// How many elements the view is placed in, which are not the view's own.
	depth: usize,
}

impl RenderingView {
	pub(super) fn new(
		view: EntityId, view_type: &'static str, before: ElementStates, depth: usize,
	) -> Self {
		Self {
			view,
			view_type,
			before,
			now: ElementStates::default(),
			depth,
		}
	}

	/// The states that the render kept. Those of the last render that it did not keep are dropped.
	pub(super) fn finish(self) -> ElementStates {
		self.now
	}

	/// Merges the states kept by a delta render back into the last render's states so elements
	/// outside the delta keep theirs.
	pub(super) fn finish_delta(mut self) -> ElementStates {
		self.before.0.extend(self.now.0);
		self.before
	}

	pub(super) fn depth(&self) -> usize {
		self.depth
	}

	/// The key of the state of type `S` with the id `id`, in the elements with the ids
	/// `element_ids`, from the outermost element that the window places in.
	pub(super) fn key<S: 'static>(&self, element_ids: &[Option<ElementId>], id: ElementId) -> Key {
		let ids = element_ids[self.depth..].iter().flatten().cloned();
		(ids.chain(iter::once(id)).collect(), TypeId::of::<S>())
	}

	/// The state that the render keeps under `key`, which it takes from the last render's if it
	/// does not keep it yet.
	pub(super) fn get<S: 'static>(&mut self, key: &Key) -> Option<&S> {
		if !self.now.0.contains_key(key)
			&& let Some((key, state)) = self.before.0.remove_entry(key)
		{
			self.now.0.insert(key, state);
		}
		let state = self.now.0.get(key)?;
		Some(
			state
				.downcast_ref()
				.expect("a key holds a state of the type it names"),
		)
	}

	/// Keeps `state` under `key` for the render.
	pub(super) fn insert<S: 'static>(&mut self, key: Key, state: S) {
		match self.now.0.entry(key) {
			Entry::Occupied(mut kept) => {
				let kept = kept.get_mut().downcast_mut();
				*kept.expect("a key holds a state of the type it names") = state;
			}
			Entry::Vacant(vacant) => {
				vacant.insert(Box::new(state));
			}
		}
	}
}
