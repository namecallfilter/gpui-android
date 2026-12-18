use std::fmt::{self, Display, Formatter};
use std::panic::Location;

use crate::EntityId;

/// A view that a render of the window rendered, and why.
///
/// [`AppExt::last_renders`](super::AppExt::last_renders) gives those of the last render, and
/// [`AppExt::log_renders`](super::AppExt::log_renders) logs each as it is rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewRender {
	/// The view's entity.
	pub view: EntityId,
	/// The name of the view's type, as [`type_name`](std::any::type_name) gives it.
	pub view_type: &'static str,
	/// Why the view was rendered.
	pub cause: RenderCause,
}

/// Why a view was rendered. A view that more than one of these holds for has the first of them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenderCause {
	/// The view was not shown in its place: it is new there, or another view was there.
	Mounted,
	/// Entities that the view's last render read or updated were notified, ordered by id. A view's
	/// own entity is one that its render updates.
	Notified(Vec<Notification>),
	/// Focus moved or the window's activation changed, and the view's last render asked about
	/// them.
	FocusChanged,
	/// What the view takes from the elements around it changed: the text style it inherits, the
	/// group that Android presses or focuses its elements with, or whether an element around it
	/// takes long presses.
	Inherited,
}

/// An entity that was notified, and what notified it first in the turns since the window was last
/// rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notification {
	/// The entity.
	pub entity: EntityId,
	/// What notified it.
	pub source: NotifySource,
}

/// What notified an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotifySource {
	/// `notify` was called at `location` by code that no other entity or global set off: an event
	/// listener, an action handler, a task or a deferred callback.
	Called {
		/// Where `notify` was called.
		location: &'static Location<'static>,
	},
	/// `notify` was called at `location` by an observer of `entity`, which had notified.
	Observer {
		/// The entity that the observer observes.
		entity: EntityId,
		/// Where `notify` was called.
		location: &'static Location<'static>,
	},
	/// `notify` was called at `location` by a subscriber to an event that `entity` emitted.
	Subscriber {
		/// The entity that emitted the event.
		entity: EntityId,
		/// Where `notify` was called.
		location: &'static Location<'static>,
	},
	/// `notify` was called at `location` by an observer of the global whose type is named
	/// `global`, which was set or updated.
	GlobalObserver {
		/// The name of the global's type, as [`type_name`](std::any::type_name) gives it.
		global: &'static str,
		/// Where `notify` was called.
		location: &'static Location<'static>,
	},
	/// The host drew the frame that the view asked for, with
	/// [`Window::request_animation_frame`](crate::Window::request_animation_frame) or an
	/// animation.
	AnimationFrame,
	/// Every view was put out of date: the app called
	/// [`App::refresh_windows`](crate::App::refresh_windows), or the host told of a new size,
	/// density, appearance, inset or other part of the window's environment.
	Refresh,
	/// The host told of a layout, a size or a load that an element of the view asked to hear of.
	Host,
	/// A list state or a scroll handle that the view gave its elements was spliced or given a
	/// value, which a render writes for the host.
	ListOrScroll,
}

/// The effect whose handlers are running, which is what sets off a `notify` that they call.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) enum Notifier {
	#[default]
	Code,
	Observers(EntityId),
	Subscribers(EntityId),
	GlobalObservers(&'static str),
}

impl Notifier {
	/// What a `notify` called at `location` while this runs is set off by.
	pub(crate) fn source(self, location: &'static Location<'static>) -> NotifySource {
		match self {
			Self::Code => NotifySource::Called { location },
			Self::Observers(entity) => NotifySource::Observer { entity, location },
			Self::Subscribers(entity) => NotifySource::Subscriber { entity, location },
			Self::GlobalObservers(global) => NotifySource::GlobalObserver { global, location },
		}
	}
}

impl Display for ViewRender {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let Self {
			view,
			view_type,
			cause,
		} = self;
		write!(f, "{view_type} (entity {view}) rendered: ")?;
		let notifications = match cause {
			RenderCause::Mounted => return f.write_str("mounted"),
			RenderCause::FocusChanged => return f.write_str("focus changed"),
			RenderCause::Inherited => return f.write_str("what it inherits changed"),
			RenderCause::Notified(notifications) => notifications,
		};
		for (index, Notification { entity, source }) in notifications.iter().enumerate() {
			if index > 0 {
				f.write_str("; ")?;
			}
			write!(f, "entity {entity} notified ")?;
			match source {
				NotifySource::Called { location } => write!(f, "at {location}"),
				NotifySource::Observer { entity, location } => {
					write!(f, "at {location} by an observer of entity {entity}")
				}
				NotifySource::Subscriber { entity, location } => {
					write!(f, "at {location} by a subscriber to entity {entity}")
				}
				NotifySource::GlobalObserver { global, location } => {
					write!(f, "at {location} by an observer of global {global}")
				}
				NotifySource::AnimationFrame => f.write_str("by an animation frame"),
				NotifySource::Refresh => f.write_str("by a refresh"),
				NotifySource::Host => f.write_str("by the host"),
				NotifySource::ListOrScroll => f.write_str("by a list or scroll change"),
			}?;
		}
		Ok(())
	}
}
