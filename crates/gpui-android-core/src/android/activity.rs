//! What a desktop window has none of: hearing when the Activity that shows the window is resumed and
//! paused, started and stopped, and when the user's locales change.

use super::selection::Selection;
use crate::element::seal::Sealed;
use crate::focus::ActivationObserver;
use crate::subscription::SubscriberSet;
use crate::{App, Context, Entity, Subscription, Window};

/// Where the Activity that shows the window is in its lifecycle, as the host last said, from the
/// least to the most in front of the user. A window that no Activity shows is stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ActivityState {
	/// Before Android's `onStart`, or since its `onStop`.
	Stopped,
	/// Since Android's `onStart` and before its `onResume`, or since its `onPause`.
	Started,
	/// Since Android's `onResume`.
	Resumed,
}

impl ActivityState {
	pub(crate) fn is_started(self) -> bool {
		self >= Self::Started
	}

	pub(crate) fn is_resumed(self) -> bool {
		self == Self::Resumed
	}
}

/// What this engine adds to [`Context`]: the Activity that shows the window, the user's locales, and
/// observers of a part of an entity.
pub trait ContextExt<T>: Sealed {
	/// Register a callback to be invoked when the Activity that shows the window is resumed or
	/// paused, which [`WindowExt::is_activity_resumed`](super::WindowExt::is_activity_resumed)
	/// then says. Returns a subscription and persists until the subscription is dropped.
	///
	/// The window is paused when no Activity shows it, so an Activity that is destroyed while it
	/// is resumed pauses it as well.
	fn observe_activity_resumption(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription;

	/// Register a callback to be invoked when the Activity that shows the window is started or
	/// stopped, which [`WindowExt::is_activity_started`](super::WindowExt::is_activity_started)
	/// then says. Returns a subscription and persists until the subscription is dropped.
	///
	/// The window is stopped when no Activity shows it, so an Activity that is destroyed while it
	/// is started stops it as well.
	fn observe_activity_start(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription;

	/// Register a callback to be invoked when the user's locales change, which
	/// [`WindowExt::locales`](super::WindowExt::locales) then gives. Returns a subscription and
	/// persists until the subscription is dropped.
	///
	/// It is called before the views are rendered in the new locales. Locales that change while no
	/// Activity shows the window are told of once one does.
	fn observe_locales(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription;

	/// Observe the part of `entity` that `select` takes from it: at each notify of `entity`, as
	/// [`Context::observe`] is, `on_change` is called with the part if it differs from what
	/// `select` took the time before. Returns a subscription and persists until the subscription
	/// is dropped or this entity is released.
	///
	/// The part is first taken now, so `on_change` is not called for it. The notifies of a turn are
	/// told of once, after it, so a turn that changes the part and changes it back calls nothing.
	///
	/// A render tracks the entities it reads: a view whose `render` calls `entity.read(cx)` is
	/// rendered again at each notify of `entity`, with no `observe` of its own and whatever
	/// `select` takes. So a view that is to be rendered only for the part keeps the part in its
	/// own state, notifies itself from `on_change`, and does not read `entity` in `render`, as the
	/// badge below does.
	///
	/// # Panics
	///
	/// Panics if `entity` is being updated.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::ContextExt;
	/// use gpui::prelude::*;
	/// use gpui::{App, Entity, SharedString, Subscription, Window, div};
	///
	/// struct Inbox {
	/// 	unread: usize,
	/// 	messages: Vec<SharedString>,
	/// }
	///
	/// /// Shows how many messages are unread, and is not rendered for a change to the messages
	/// /// that leaves that as it was.
	/// struct UnreadBadge {
	/// 	unread: usize,
	/// 	_inbox: Subscription,
	/// }
	///
	/// impl UnreadBadge {
	/// 	fn new(inbox: &Entity<Inbox>, cx: &mut Context<Self>) -> Self {
	/// 		let unread = |inbox: &Inbox, _: &App| inbox.unread;
	/// 		Self {
	/// 			unread: inbox.read(cx).unread,
	/// 			_inbox: cx.observe_selected(inbox, unread, |badge, _, unread, cx| {
	/// 				badge.unread = *unread;
	/// 				cx.notify();
	/// 			}),
	/// 		}
	/// 	}
	/// }
	///
	/// impl Render for UnreadBadge {
	/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
	/// 		div().child(self.unread.to_string())
	/// 	}
	/// }
	/// ```
	fn observe_selected<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, select: impl Fn(&W, &App) -> S + 'static,
		on_change: impl FnMut(&mut T, Entity<W>, &S, &mut Context<T>) + 'static,
	) -> Subscription;

	/// Observe the part of `entity` that `select` takes from it, as
	/// [`observe_selected`](Self::observe_selected) does, with `on_change` given `window` as
	/// [`Context::observe_in`] gives it.
	///
	/// As there, a view whose `render` reads `entity` is rendered again at each notify of it, so a
	/// view that is to be rendered only for the part keeps the part in its own state and does not
	/// read `entity` in `render`.
	///
	/// # Panics
	///
	/// Panics if `entity` is being updated.
	fn observe_selected_in<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, window: &mut Window,
		select: impl Fn(&W, &App) -> S + 'static,
		on_change: impl FnMut(&mut T, Entity<W>, &S, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription;
}

impl<T> Sealed for Context<'_, T> {}

impl<T: 'static> ContextExt<T> for Context<'_, T> {
	fn observe_activity_resumption(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		observe(self, &window.resumption_observers, callback)
	}

	fn observe_activity_start(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		observe(self, &window.start_observers, callback)
	}

	fn observe_locales(
		&self, window: &mut Window,
		callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		observe(self, &window.locale_observers, callback)
	}

	fn observe_selected<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, select: impl Fn(&W, &App) -> S + 'static,
		mut on_change: impl FnMut(&mut T, Entity<W>, &S, &mut Context<T>) + 'static,
	) -> Subscription {
		let mut selection = Selection::new(entity, select, self);
		self.observe(entity, move |this, entity, cx| {
			if let Some(selected) = selection.changed(&entity, cx) {
				on_change(this, entity, selected, cx);
			}
		})
	}

	fn observe_selected_in<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, window: &mut Window,
		select: impl Fn(&W, &App) -> S + 'static,
		mut on_change: impl FnMut(&mut T, Entity<W>, &S, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let mut selection = Selection::new(entity, select, self);
		self.observe_in(entity, window, move |this, entity, window, cx| {
			if let Some(selected) = selection.changed(&entity, cx) {
				on_change(this, entity, selected, window, cx);
			}
		})
	}
}

/// Adds to `observers` one that calls `callback` with the entity of `cx` for as long as it lives.
fn observe<T: 'static>(
	cx: &Context<'_, T>, observers: &SubscriberSet<(), ActivationObserver>,
	mut callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Subscription {
	let view = cx.weak_entity();
	observers.insert(
		(),
		Box::new(move |window, cx| {
			view.update(cx, |view, cx| callback(view, window, cx))
				.is_ok()
		}),
	)
}
