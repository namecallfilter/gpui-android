//! What an observer of a part of an entity compares each notify of the entity with: the part as it
//! last was.

use crate::{App, Entity};

/// What `select` takes from an entity, as it last took it.
pub(super) struct Selection<F, S> {
	select: F,
	selected: S,
}

impl<F, S: PartialEq> Selection<F, S> {
	/// Takes the part of `entity` as it is now.
	pub(super) fn new<T: 'static>(entity: &Entity<T>, select: F, cx: &App) -> Self
	where
		F: Fn(&T, &App) -> S,
	{
		let selected = select(entity.read(cx), cx);
		Self { select, selected }
	}

	/// Takes the part of `entity` again, and returns it if it differs from what was taken last.
	pub(super) fn changed<T: 'static>(&mut self, entity: &Entity<T>, cx: &App) -> Option<&S>
	where
		F: Fn(&T, &App) -> S,
	{
		let selected = (self.select)(entity.read(cx), cx);
		if selected == self.selected {
			return None;
		}
		self.selected = selected;
		Some(&self.selected)
	}
}
