//! What a desktop window has none of: hearing when the Activity that shows the window is resumed and
//! paused, started and stopped, and when the user's locales change.

use crate::element::seal::Sealed;
use crate::focus::ActivationObserver;
use crate::subscription::SubscriberSet;
use crate::{Context, Subscription, Window};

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

/// What this engine adds to [`Context`]: the Activity that shows the window and the user's locales.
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
