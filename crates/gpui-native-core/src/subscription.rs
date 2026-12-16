// `Subscription` is adapted from gpui 0.2.2, `src/subscription.rs`. `SubscriberSet` has the
// interface of the one there and is written for this engine.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};
use std::rc::Rc;

/// The callbacks subscribed to each emitter, in the order they subscribed.
// A `Subscription` removes its callback when it is dropped, wherever that happens, so the set is
// shared between the app and every subscription made in it.
//
// No callback is dropped while the set is borrowed: a callback can own a subscription of this
// set, and dropping that borrows the set.
pub(crate) struct SubscriberSet<EmitterKey, Callback>(
	Rc<RefCell<SubscriberSetState<EmitterKey, Callback>>>,
);

impl<EmitterKey, Callback> Clone for SubscriberSet<EmitterKey, Callback> {
	fn clone(&self) -> Self {
		Self(Rc::clone(&self.0))
	}
}

struct SubscriberSetState<EmitterKey, Callback> {
	subscribers: BTreeMap<(EmitterKey, usize), Subscriber<Callback>>,
	next_subscriber_id: usize,
}

struct Subscriber<Callback> {
	active: bool,
	/// `None` while the callback is being called.
	callback: Option<Callback>,
}

impl<EmitterKey, Callback> SubscriberSet<EmitterKey, Callback>
where
	EmitterKey: 'static + Ord + Copy,
	Callback: 'static,
{
	pub(crate) fn new() -> Self {
		Self(Rc::new(RefCell::new(SubscriberSetState {
			subscribers: BTreeMap::new(),
			next_subscriber_id: 0,
		})))
	}

	/// Inserts an immediately active subscription for the given emitter.
	pub(crate) fn insert(&self, emitter_key: EmitterKey, callback: Callback) -> Subscription {
		let (subscription, activate) = self.insert_pending(emitter_key, callback);
		activate();
		subscription
	}

	/// Inserts a pending subscription and returns its handle and activation function.
	///
	/// Pending callbacks are skipped by `retain` and excluded from `remove` until activated.
	pub(crate) fn insert_pending(
		&self, emitter_key: EmitterKey, callback: Callback,
	) -> (Subscription, impl FnOnce() + use<EmitterKey, Callback>) {
		let mut state = self.0.borrow_mut();
		let key = (emitter_key, state.next_subscriber_id);
		state.next_subscriber_id += 1;
		state.subscribers.insert(key, Subscriber {
			active: false,
			callback: Some(callback),
		});

		let this = Rc::clone(&self.0);
		let subscription = Subscription::new(move || {
			let removed = this.borrow_mut().subscribers.remove(&key);
			drop(removed);
		});
		let this = Rc::clone(&self.0);
		let activate = move || {
			if let Some(subscriber) = this.borrow_mut().subscribers.get_mut(&key) {
				subscriber.active = true;
			}
		};
		(subscription, activate)
	}

	/// Removes the subscribers of `emitter` and returns the callbacks of the active ones.
	pub(crate) fn remove(
		&self, emitter: EmitterKey,
	) -> impl IntoIterator<Item = Callback> + use<EmitterKey, Callback> {
		let removed: Vec<Subscriber<Callback>> = self
			.0
			.borrow_mut()
			.subscribers
			.extract_if((emitter, 0)..=(emitter, usize::MAX), |_, _| true)
			.map(|(_, subscriber)| subscriber)
			.collect();
		removed
			.into_iter()
			.filter(|subscriber| subscriber.active)
			.filter_map(|subscriber| subscriber.callback)
	}

	/// Whether a callback is subscribed to `emitter`.
	pub(crate) fn has_subscribers(&self, emitter: EmitterKey) -> bool {
		let state = self.0.borrow();
		let mut subscribers = state
			.subscribers
			.range((emitter, 0)..=(emitter, usize::MAX));
		subscribers.any(|(_, subscriber)| subscriber.active)
	}

	/// Call the given callback for each subscriber to the given emitter.
	/// If the callback returns false, the subscriber is removed.
	///
	/// The set is not borrowed while `f` runs, so `f` can subscribe and can drop subscriptions,
	/// that of the callback it was given among them. It is not called for what it subscribes.
	pub(crate) fn retain<F>(&self, emitter: EmitterKey, mut f: F)
	where
		F: FnMut(&mut Callback) -> bool,
	{
		let mut next_subscriber_id = 0;
		let end = self.0.borrow().next_subscriber_id;
		loop {
			let next = self
				.0
				.borrow_mut()
				.subscribers
				.range_mut((emitter, next_subscriber_id)..(emitter, end))
				.filter(|(_, subscriber)| subscriber.active)
				.find_map(|(&key, subscriber)| Some((key, subscriber.callback.take()?)));
			let Some((key, mut callback)) = next else {
				break;
			};
			next_subscriber_id = key.1 + 1;

			let keep = f(&mut callback);

			let mut state = self.0.borrow_mut();
			if keep && let Some(subscriber) = state.subscribers.get_mut(&key) {
				subscriber.callback = Some(callback);
			} else {
				state.subscribers.remove(&key);
				drop(state);
				drop(callback);
			}
		}
	}
}

/// A handle to a subscription created by GPUI. When dropped, the subscription
/// is cancelled and the callback will no longer be invoked.
#[must_use]
pub struct Subscription {
	unsubscribe: Option<Box<dyn FnOnce() + 'static>>,
}

impl Subscription {
	/// Creates a new subscription with a callback that gets invoked when
	/// this subscription is dropped.
	pub fn new(unsubscribe: impl 'static + FnOnce()) -> Self {
		Self {
			unsubscribe: Some(Box::new(unsubscribe)),
		}
	}

	/// Detaches the subscription from this handle. The callback will
	/// continue to be invoked until the entities it has been
	/// subscribed to are dropped.
	pub fn detach(mut self) {
		self.unsubscribe.take();
	}

	/// Joins two subscriptions into a single subscription. Detach will
	/// detach both interior subscriptions.
	pub fn join(mut subscription_a: Self, mut subscription_b: Self) -> Self {
		let a_unsubscribe = subscription_a.unsubscribe.take();
		let b_unsubscribe = subscription_b.unsubscribe.take();
		Self {
			unsubscribe: Some(Box::new(move || {
				if let Some(self_unsubscribe) = a_unsubscribe {
					self_unsubscribe();
				}
				if let Some(other_unsubscribe) = b_unsubscribe {
					other_unsubscribe();
				}
			})),
		}
	}
}

impl Drop for Subscription {
	fn drop(&mut self) {
		if let Some(unsubscribe) = self.unsubscribe.take() {
			unsubscribe();
		}
	}
}

impl Debug for Subscription {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Subscription").finish()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_callback_subscribed_while_the_set_is_told_is_first_called_the_next_time() {
		let subscribers = SubscriberSet::new();
		subscribers.insert(1, 10).detach();
		let (second, activate_second) = subscribers.insert_pending(1, 20);
		let mut called = Vec::new();

		subscribers.retain(1, |callback| {
			called.push(*callback);
			subscribers.insert(1, 30).detach();
			true
		});
		activate_second();
		second.detach();

		assert_eq!(called, [10]);
		let left: Vec<i32> = subscribers.remove(1).into_iter().collect();
		assert_eq!(left, [10, 20, 30]);
	}

	#[test]
	fn activating_a_subscription_dropped_while_the_set_is_told_does_not_bring_it_back() {
		let subscribers = SubscriberSet::new();
		subscribers.insert(1, 10).detach();
		let mut second = Some(subscribers.insert_pending(1, 20));
		let mut called = Vec::new();

		subscribers.retain(1, |callback| {
			called.push(*callback);
			let (subscription, activate) = second.take().expect("only the first is active");
			drop(subscription);
			activate();
			true
		});

		assert_eq!(called, [10]);
		let left: Vec<i32> = subscribers.remove(1).into_iter().collect();
		assert_eq!(left, [10]);
	}
}
