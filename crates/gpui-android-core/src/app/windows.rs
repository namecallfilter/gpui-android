use std::ops::{Index, IndexMut};

use gpui_android_wire::NodeId;
use gpui_util::collections::{FxHashMap, FxHashSet};

use crate::android::{ActivityState, Environment, NotifySource};
use crate::window::Presentation;
use crate::{AnyWindowHandle, EntityId, SharedString};

/// The windows that the app has opened or that a host was attached for, by the order they came in.
#[derive(Default)]
pub(crate) struct Windows(Vec<AppWindow>);

/// Which of the app's windows is meant: the one with a name, which stays the same as the app removes
/// that window and opens it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(usize);

/// What the app keeps of a window beside the [`Window`](crate::Window) itself: what a host told
/// before the app opened it, which it then starts with, and what puts it out of date, which a
/// `notify` reaches while the window is with an event listener.
pub(crate) struct AppWindow {
	pub(crate) name: Option<SharedString>,
	pub(super) slot: WindowSlot,
	/// The handle of the window as the app last opened it, or `None` while it is closed.
	pub(super) handle: Option<AnyWindowHandle>,
	/// How many times the app has opened the window.
	pub(super) opened: u32,
	/// Whether an element of the window had focus when the code that had it last returned.
	has_focus: bool,
	/// The root of the tree that the host shows of a window that the app removed, until the host is
	/// sent the batch that has it attach again.
	pub(super) removed_root: Option<NodeId>,
	/// Whether the Android window that shows it has input focus.
	pub(super) active: bool,
	/// What the host last told of its view and its screen.
	pub(super) environment: Environment,
	/// Where the Activity that shows the window is in its lifecycle.
	pub(super) activity: ActivityState,
	pub(crate) render_state: RenderState,
	/// The entities that the render of a view of the window has read or updated, and that are not
	/// released. A `notify` of any other entity leaves the window as it is.
	tracked_entities: FxHashSet<EntityId>,
	/// The entities that the views the window shows read in their last renders, which the app
	/// observes.
	read_entities: FxHashSet<EntityId>,
	/// Those of `tracked_entities` that notified since the window was last rendered, and what
	/// notified each first. The next render is of the views that read or updated one of them when
	/// they were last rendered.
	pub(crate) notified: FxHashMap<EntityId, NotifySource>,
}

/// How a window as it was last rendered stands to the state of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RenderState {
	UpToDate,
	/// Only host state reports (such as scrolls) invalidated views since the last render.
	InvalidatedByHost,
	/// The views that are out of date are rendered again at the end of a turn, once the host is
	/// ready for a batch.
	Invalidated,
	Rendering,
}

impl RenderState {
	pub(crate) fn is_invalidated(self) -> bool {
		matches!(self, Self::InvalidatedByHost | Self::Invalidated)
	}
}

pub(super) enum WindowSlot {
	/// `open_window` has not been called for it, or the app removed it since.
	Closed,
	Open(Box<Presentation>),
	/// The window is with the code that is building its root view, rendering it or handling one
	/// of its events.
	Leased,
}

impl Windows {
	/// The window called `name`, which is added closed if there is none yet.
	pub(crate) fn named(&mut self, name: Option<&SharedString>) -> WindowId {
		let found = self
			.0
			.iter()
			.position(|window| window.name.as_ref() == name);
		WindowId(found.unwrap_or_else(|| {
			self.0.push(AppWindow::new(name.cloned()));
			self.0.len() - 1
		}))
	}

	pub(super) fn ids(&self) -> impl Iterator<Item = WindowId> + use<> {
		(0..self.0.len()).map(WindowId)
	}

	pub(super) fn iter(&self) -> impl DoubleEndedIterator<Item = &AppWindow> {
		self.0.iter()
	}

	pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut AppWindow> {
		self.0.iter_mut()
	}

	/// The open window that has input focus: the one with a focused element in an Android window that
	/// has it, or else the first that is in such a window, or else the first.
	pub(super) fn active(&self) -> Option<WindowId> {
		let open = self.ids().filter(|id| self[*id].handle.is_some());
		open.min_by_key(|id| (!self[*id].active, !self[*id].has_focus))
	}

	/// The first open window that has rendered a view that accessed `entity`.
	pub(super) fn tracking(&self, entity: EntityId) -> Option<AnyWindowHandle> {
		let mut windows = self.iter();
		windows
			.find(|window| window.tracked_entities.contains(&entity))?
			.handle
	}
}

impl Index<WindowId> for Windows {
	type Output = AppWindow;

	fn index(&self, id: WindowId) -> &AppWindow {
		&self.0[id.0]
	}
}

impl IndexMut<WindowId> for Windows {
	fn index_mut(&mut self, id: WindowId) -> &mut AppWindow {
		&mut self.0[id.0]
	}
}

impl AppWindow {
	fn new(name: Option<SharedString>) -> Self {
		Self {
			name,
			slot: WindowSlot::Closed,
			handle: None,
			opened: 0,
			has_focus: false,
			removed_root: None,
			active: false,
			environment: Environment::default(),
			activity: ActivityState::Stopped,
			render_state: RenderState::UpToDate,
			tracked_entities: FxHashSet::default(),
			read_entities: FxHashSet::default(),
			notified: FxHashMap::default(),
		}
	}

	/// Records that the code that had the window returned it.
	pub(super) fn put_back(&mut self, presentation: Box<Presentation>) {
		self.has_focus = presentation.has_focus();
		self.slot = WindowSlot::Open(presentation);
	}

	/// Records that the app removed the window, whose host shows the tree whose root is `shown`.
	pub(super) fn removed(&mut self, shown: Option<NodeId>) {
		self.slot = WindowSlot::Closed;
		self.handle = None;
		self.has_focus = false;
		// A window opened since an earlier removal has not been sent to its host yet if it has no tree.
		self.removed_root = shown.or(self.removed_root);
		self.render_state = RenderState::UpToDate;
		self.tracked_entities.clear();
		self.read_entities.clear();
		self.notified.clear();
	}

	/// Puts the views that read or updated `entity` when they were last rendered out of date, as
	/// `source` notified it. A render in progress reaches only those it has yet to come to.
	pub(super) fn notify(&mut self, entity: EntityId, source: NotifySource) {
		if !self.tracked_entities.contains(&entity) {
			return;
		}
		self.notified.entry(entity).or_insert(source);
		match self.render_state {
			RenderState::UpToDate => {
				self.render_state = if source == NotifySource::Host {
					RenderState::InvalidatedByHost
				} else {
					RenderState::Invalidated
				};
			}
			RenderState::InvalidatedByHost if source != NotifySource::Host => {
				self.render_state = RenderState::Invalidated;
			}
			RenderState::InvalidatedByHost | RenderState::Invalidated | RenderState::Rendering => {}
		}
	}

	/// Puts every view out of date.
	pub(crate) fn refresh(&mut self) {
		for &entity in &self.tracked_entities {
			self.notified.entry(entity).or_insert(NotifySource::Refresh);
		}
		self.render_state = RenderState::Invalidated;
	}

	/// Whether a view that the window shows read `entity` in its last render.
	pub(super) fn reads(&self, entity: EntityId) -> bool {
		self.read_entities.contains(&entity)
	}

	/// Makes `read` the entities that the views the window shows read in their last renders.
	pub(crate) fn set_read_entities(&mut self, read: impl IntoIterator<Item = EntityId>) {
		self.read_entities.clear();
		self.read_entities.extend(read);
	}

	/// Adds `read` to the entities that the views the window shows read.
	pub(crate) fn extend_read_entities(&mut self, read: impl IntoIterator<Item = EntityId>) {
		self.read_entities.extend(read);
	}

	/// Has a `notify` of one of `entities`, which a view of the window accessed, invalidate it.
	pub(super) fn track(&mut self, entities: impl IntoIterator<Item = EntityId>) {
		self.tracked_entities.extend(entities);
	}

	pub(super) fn released(&mut self, entity: EntityId) {
		self.tracked_entities.remove(&entity);
	}
}
