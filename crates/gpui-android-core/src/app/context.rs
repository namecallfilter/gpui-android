// Adapted from gpui 0.3.0, `src/app/context.rs`.

use std::any::TypeId;
use std::borrow::{Borrow, BorrowMut};
use std::fmt::{self, Debug, Formatter};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::panic::Location;

use super::Effect;
use crate::focus::FocusEvent;
use crate::{
	AnyView, AnyWindowHandle, App, AppContext, AsyncApp, AsyncWindowContext, Entity, EntityId,
	EventEmitter, FocusHandle, Global, Result, Subscription, Task, WeakEntity, Window,
};

/// The app context, with specialized behavior for the given entity.
pub struct Context<'app, T> {
	app: &'app mut App,
	entity_id: EntityId,
	entity_type: PhantomData<fn(T) -> T>,
}

impl<T> Deref for Context<'_, T> {
	type Target = App;

	fn deref(&self) -> &Self::Target {
		self.app
	}
}

impl<T> DerefMut for Context<'_, T> {
	fn deref_mut(&mut self) -> &mut Self::Target {
		self.app
	}
}

impl<'app, T: 'static> Context<'app, T> {
	pub(crate) fn new_context(app: &'app mut App, entity_id: EntityId) -> Self {
		Self {
			app,
			entity_id,
			entity_type: PhantomData,
		}
	}

	/// The entity id of the entity backing this context.
	#[must_use]
	pub fn entity_id(&self) -> EntityId {
		self.entity_id
	}

	/// Returns a handle to the entity belonging to this context.
	///
	/// # Panics
	///
	/// Panics if the entity was released, which cannot happen while a context for it exists.
	#[must_use]
	pub fn entity(&self) -> Entity<T> {
		self.weak_entity()
			.upgrade()
			.expect("The entity must be alive if we have a entity context")
	}

	/// Returns a weak handle to the entity belonging to this context.
	#[must_use]
	pub fn weak_entity(&self) -> WeakEntity<T> {
		self.app.entities.weak(self.entity_id)
	}

	/// Arranges for the given function to be called whenever [`Context::notify`] is
	/// called with the given entity.
	pub fn observe<W>(
		&mut self, entity: &Entity<W>,
		mut on_notify: impl FnMut(&mut T, Entity<W>, &mut Context<T>) + 'static,
	) -> Subscription
	where
		W: 'static,
	{
		let this = self.weak_entity();
		self.app.observe_internal(entity, move |e, cx| {
			if let Some(this) = this.upgrade() {
				this.update(cx, |this, cx| on_notify(this, e, cx));
				true
			} else {
				false
			}
		})
	}

	/// Observe another entity for changes to its state, as tracked by [`Context::notify`].
	///
	/// The callback is given this entity's current window, which [`App::with_window`] says the
	/// meaning of, and which is `window` until another renders the entity. It is not called while the
	/// app has that window removed.
	pub fn observe_in<V2>(
		&mut self, observed: &Entity<V2>, window: &mut Window,
		mut on_notify: impl FnMut(&mut T, Entity<V2>, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription
	where
		V2: 'static,
	{
		let this = self.weak_entity();
		self.app
			.ensure_window(self.entity_id, window.window_handle());
		self.app.observe_internal(observed, move |observed, cx| {
			let Some(this) = this.upgrade() else {
				return false;
			};
			cx.with_window(this.entity_id(), |window, cx| {
				this.update(cx, |this, cx| on_notify(this, observed, window, cx));
			});
			true
		})
	}

	/// Observe changes to ourselves.
	pub fn observe_self(
		&mut self, mut on_event: impl FnMut(&mut T, &mut Context<T>) + 'static,
	) -> Subscription {
		let this = self.entity();
		self.app.observe(&this, move |this, cx| {
			this.update(cx, |this, cx| on_event(this, cx));
		})
	}

	/// Subscribe to an event type from another entity.
	pub fn subscribe<T2, Evt>(
		&mut self, entity: &Entity<T2>,
		mut on_event: impl FnMut(&mut T, Entity<T2>, &Evt, &mut Context<T>) + 'static,
	) -> Subscription
	where
		T2: 'static + EventEmitter<Evt>,
		Evt: 'static,
	{
		let this = self.weak_entity();
		self.app.subscribe_internal(entity, move |e, event, cx| {
			if let Some(this) = this.upgrade() {
				this.update(cx, |this, cx| on_event(this, e, event, cx));
				true
			} else {
				false
			}
		})
	}

	/// Subscribe to events emitted by another entity.
	///
	/// The callback is invoked with a reference to the current view, a handle to the emitting
	/// entity, the event, this entity's current window and the context for the entity. That window,
	/// which [`App::with_window`] says the meaning of, is `window` until another renders the entity.
	/// The callback is not invoked while the app has it removed.
	pub fn subscribe_in<Emitter, Evt>(
		&mut self, emitter: &Entity<Emitter>, window: &Window,
		mut on_event: impl FnMut(&mut T, &Entity<Emitter>, &Evt, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription
	where
		Emitter: EventEmitter<Evt>,
		Evt: 'static,
	{
		let this = self.weak_entity();
		self.app
			.ensure_window(self.entity_id, window.window_handle());
		self.app
			.subscribe_internal(emitter, move |emitter, event, cx| {
				let Some(this) = this.upgrade() else {
					return false;
				};
				cx.with_window(this.entity_id(), |window, cx| {
					this.update(cx, |this, cx| on_event(this, &emitter, event, window, cx));
				});
				true
			})
	}

	/// Subscribe to an event type from ourself.
	pub fn subscribe_self<Evt>(
		&mut self, mut on_event: impl FnMut(&mut T, &Evt, &mut Context<T>) + 'static,
	) -> Subscription
	where
		T: EventEmitter<Evt>,
		Evt: 'static,
	{
		let this = self.entity();
		self.app.subscribe(&this, move |this, evt, cx| {
			this.update(cx, |this, cx| on_event(this, evt, cx));
		})
	}

	/// Register a callback to be invoked when GPUI releases this entity.
	pub fn on_release(&self, on_release: impl FnOnce(&mut T, &mut App) + 'static) -> Subscription {
		self.app.new_release_listener(self.entity_id, on_release)
	}

	/// Register a callback to be run on the release of another entity.
	pub fn observe_release<T2>(
		&self, entity: &Entity<T2>,
		on_release: impl FnOnce(&mut T, &mut T2, &mut Context<T>) + 'static,
	) -> Subscription
	where
		T2: 'static,
	{
		let this = self.weak_entity();
		self.app
			.new_release_listener(entity.entity_id(), move |entity, cx| {
				if let Some(this) = this.upgrade() {
					this.update(cx, |this, cx| on_release(this, entity, cx));
				}
			})
	}

	/// Register a callback to be invoked when the view is released.
	///
	/// It is not invoked if the app has removed the window by then, as when the view is released
	/// with the window.
	pub fn on_release_in(
		&mut self, window: &Window,
		on_release: impl FnOnce(&mut T, &mut Window, &mut App) + 'static,
	) -> Subscription {
		let entity = self.entity();
		self.app.observe_release_in(&entity, window, on_release)
	}

	/// Register a callback to be invoked when the given Entity is released.
	///
	/// It is not invoked if the app has removed the window by then.
	pub fn observe_release_in<T2: 'static>(
		&self, observed: &Entity<T2>, window: &Window,
		mut on_release: impl FnMut(&mut T, &mut T2, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let this = self.weak_entity();
		self.app
			.observe_release_in(observed, window, move |observed, window, cx| {
				if let Some(this) = this.upgrade() {
					this.update(cx, |this, cx| on_release(this, observed, window, cx));
				}
			})
	}

	/// Register a callback to be invoked for updates to the given global.
	pub fn observe_global<G: 'static>(
		&mut self, mut f: impl FnMut(&mut T, &mut Context<T>) + 'static,
	) -> Subscription {
		let this = self.weak_entity();
		self.app.observe_global_internal::<G>(move |cx| {
			if let Some(this) = this.upgrade() {
				this.update(cx, |this, cx| f(this, cx));
				true
			} else {
				false
			}
		})
	}

	/// Register a callback to be invoked when the given global state changes.
	///
	/// It is not invoked once the app has removed the window.
	pub fn observe_global_in<G: Global>(
		&mut self, window: &Window,
		mut f: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let window = window.window_handle();
		let this = self.weak_entity();
		self.app.observe_global_internal::<G>(move |cx| {
			let Some(this) = this.upgrade() else {
				return false;
			};
			_ = window.update(cx, |_, window, cx| {
				this.update(cx, |this, cx| f(this, window, cx));
			});
			cx.has_window(window)
		})
	}

	/// Sets a given callback to be run on the next frame.
	///
	/// See [`Window::on_next_frame`].
	pub fn on_next_frame(
		&self, window: &mut Window, f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static,
	) {
		let view = self.entity();
		window.on_next_frame(move |window, cx| view.update(cx, |view, cx| f(view, window, cx)));
	}

	/// Schedules the given function to be run at the end of the current effect cycle, allowing
	/// entities that are currently on the stack to be returned to the app.
	///
	/// It is given the entity's current window, which [`App::with_window`] says the meaning of, and
	/// is not run if the entity is released or the app has removed that window by then.
	pub fn defer_in(
		&mut self, window: &Window, f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static,
	) {
		let view = self.weak_entity();
		self.app
			.ensure_window(self.entity_id, window.window_handle());
		self.app.defer(move |cx| {
			_ = view.update_in(cx, f);
		});
	}

	/// Register a callback to be invoked when the window is activated or deactivated.
	///
	/// The window is active while the host's window has input focus.
	pub fn observe_window_activation(
		&self, window: &mut Window,
		mut callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let view = self.weak_entity();
		window.focus_state().activation_observers().insert(
			(),
			Box::new(move |window, cx| {
				view.update(cx, |view, cx| callback(view, window, cx))
					.is_ok()
			}),
		)
	}

	/// Register a callback to be invoked when the window's appearance changes.
	///
	/// It changes when the system goes into dark mode or out of it.
	pub fn observe_window_appearance(
		&self, window: &mut Window,
		mut callback: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let view = self.weak_entity();
		window.appearance_observers().insert(
			(),
			Box::new(move |window, cx| {
				view.update(cx, |view, cx| callback(view, window, cx))
					.is_ok()
			}),
		)
	}

	/// Register a listener to be called when the given focus handle receives focus.
	/// Returns a subscription and persists until the subscription is dropped.
	///
	/// It is called at the end of the turn in which the handle was focused. A window that is not
	/// active has nothing focused, so the listener is also called when the window is activated
	/// with the handle focused.
	pub fn on_focus(
		&mut self, handle: &FocusHandle, window: &mut Window,
		mut listener: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let view = self.weak_entity();
		let handle = handle.downgrade();
		let (subscription, activate) = window.focus_state().listeners().insert_pending(
			(),
			Box::new(move |event: &FocusEvent, window, cx| {
				view.update(cx, |view, cx| {
					if event.previous.as_ref() != Some(&handle)
						&& event.current.as_ref() == Some(&handle)
					{
						listener(view, window, cx);
					}
				})
				.is_ok()
			}),
		);
		self.defer(|_| activate());
		subscription
	}

	/// Register a listener to be called when the given focus handle loses focus.
	/// Returns a subscription and persists until the subscription is dropped.
	///
	/// It is called at the end of the turn in which the handle lost focus. A window that is not
	/// active has nothing focused, so the listener is also called when the window is deactivated
	/// with the handle focused.
	pub fn on_blur(
		&mut self, handle: &FocusHandle, window: &mut Window,
		mut listener: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
	) -> Subscription {
		let view = self.weak_entity();
		let handle = handle.downgrade();
		let (subscription, activate) = window.focus_state().listeners().insert_pending(
			(),
			Box::new(move |event: &FocusEvent, window, cx| {
				view.update(cx, |view, cx| {
					if event.previous.as_ref() == Some(&handle)
						&& event.current.as_ref() != Some(&handle)
					{
						listener(view, window, cx);
					}
				})
				.is_ok()
			}),
		);
		self.defer(|_| activate());
		subscription
	}

	/// Tell GPUI that this entity has changed and observers of it should be notified.
	///
	/// The views it puts out of date and what a call made while the window is rendering does are
	/// as for [`App::notify`].
	#[track_caller]
	pub fn notify(&mut self) {
		self.notify_at(Location::caller());
	}

	/// Does what [`notify`](Self::notify) does, as a call at `location` would.
	pub(crate) fn notify_at(&mut self, location: &'static Location<'static>) {
		let source = self.app.notifier.source(location);
		self.app.notify_from(self.entity_id, source);
	}

	/// Emit an event of the specified type, which can be handled by other entities that have
	/// subscribed via `subscribe` methods on their respective contexts.
	pub fn emit<Evt>(&mut self, event: Evt)
	where
		T: EventEmitter<Evt>,
		Evt: 'static,
	{
		self.app.pending_effects.push_back(Effect::Emit {
			emitter: self.entity_id,
			event_type: TypeId::of::<Evt>(),
			event: Box::new(event),
		});
	}

	/// Spawn the future returned by the given function.
	/// The function is provided a weak handle to the entity owned by this context and a context
	/// that can be held across await points.
	/// The returned task must be held or detached.
	pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
	where
		AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static,
		R: 'static,
	{
		let this = self.weak_entity();
		self.app.spawn(async move |cx| f(this, cx).await)
	}

	/// Schedule a future to be run asynchronously.
	/// The given callback is invoked with a [`WeakEntity<T>`] to avoid leaking the entity for a
	/// long-running process. It's also given an [`AsyncWindowContext`], which can be used to access
	/// the state of the entity across await points.
	/// The returned future will be polled on the main thread.
	///
	/// The returned task must be held or detached. It runs on once the app has removed the window.
	pub fn spawn_in<AsyncFn, R>(&self, window: &Window, f: AsyncFn) -> Task<R>
	where
		R: 'static,
		AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncWindowContext) -> R + 'static,
	{
		let view = self.weak_entity();
		window.spawn(self, async move |cx| f(view, cx).await)
	}

	/// Convenience method for accessing view state in an event callback.
	///
	/// Many GPUI callbacks take the form of `Fn(&E, &mut Window, &mut App)`,
	/// but it's often useful to be able to access view state in these
	/// callbacks. This method provides a convenient way to do so.
	///
	/// The callback does nothing once the entity is released.
	pub fn listener<E: ?Sized>(
		&self, f: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
	) -> impl Fn(&E, &mut Window, &mut App) + 'static {
		let view = self.weak_entity();
		move |e: &E, window: &mut Window, cx: &mut App| {
			if let Some(view) = view.upgrade() {
				view.update(cx, |view, cx| f(view, e, window, cx));
			}
		}
	}

	/// Convenience method for producing view state in a closure.
	/// See `listener` for more details.
	pub fn processor<E, R>(
		&self, f: impl Fn(&mut T, E, &mut Window, &mut Context<T>) -> R + 'static,
	) -> impl Fn(E, &mut Window, &mut App) -> R + 'static {
		let view = self.entity();
		move |e: E, window: &mut Window, cx: &mut App| {
			view.update(cx, |view, cx| f(view, e, window, cx))
		}
	}
}

impl<T> AppContext for Context<'_, T> {
	fn new<U: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<U>) -> U) -> Entity<U> {
		self.app.new(build_entity)
	}

	fn update_entity<U: 'static, R>(
		&mut self, handle: &Entity<U>, update: impl FnOnce(&mut U, &mut Context<U>) -> R,
	) -> R {
		self.app.update_entity(handle, update)
	}

	fn read_entity<U: 'static, R>(
		&self, handle: &Entity<U>, read: impl FnOnce(&U, &App) -> R,
	) -> R {
		self.app.read_entity(handle, read)
	}

	fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
	where
		R: Send + 'static,
	{
		self.app.background_executor.spawn(future)
	}

	fn update_window<R>(
		&mut self, window: AnyWindowHandle,
		update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
	) -> Result<R> {
		self.app.update_window(window, update)
	}

	fn with_window<R>(
		&mut self, entity_id: EntityId, f: impl FnOnce(&mut Window, &mut App) -> R,
	) -> Option<R> {
		self.app.with_window(entity_id, f)
	}
}

impl<T> Borrow<App> for Context<'_, T> {
	fn borrow(&self) -> &App {
		self.app
	}
}

impl<T> BorrowMut<App> for Context<'_, T> {
	fn borrow_mut(&mut self) -> &mut App {
		self.app
	}
}

impl<T> Debug for Context<'_, T> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Context")
			.field("entity_id", &self.entity_id)
			.finish_non_exhaustive()
	}
}
