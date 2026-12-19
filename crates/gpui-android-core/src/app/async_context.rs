// Adapted from gpui 0.3.0, `src/app/async_context.rs`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gpui_util::{Deferred, defer};

use super::{Context, WeakEntity};
use crate::{
	AnyView, AnyWindowHandle, App, AppContext, BackgroundExecutor, BorrowAppContext, Entity,
	EventEmitter, ForegroundExecutor, Global, Result, Subscription, Task, Window,
};

const APP_IN_USE: &str =
	"an `AsyncApp` cannot reach the app from inside a callback that was given the app";
const APP_GONE: &str = "app was released before async operation completed";

/// An async-friendly version of [`App`] with a static lifetime so it can be held across `await`
/// points in async code. You're provided with an instance when calling [`App::spawn`], and you
/// can also create one with [`App::to_async`].
///
/// Internally, this holds a weak reference to an `App`. Methods will panic if the app has been
/// dropped, but this should not happen in practice when using foreground tasks spawned via
/// [`App::spawn`], as the app itself polls them.
///
/// It reaches the app from a future of the foreground executor, which the app polls in a turn of
/// its own. The effects a method leaves are flushed and the window is rendered when that turn
/// ends, which is when the future next waits or returns, and not when the method returns.
///
/// The methods that reach the app also panic when the app is in use already, which it is inside a
/// callback that was given the app: a listener, an observer, or the function of an
/// [`update`](Self::update). Only a read inside a read is let through.
///
/// It stays on the app's thread:
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<gpui::AsyncApp>();
/// ```
#[derive(Clone, Debug)]
pub struct AsyncApp {
	pub(super) app: Weak<RefCell<App>>,
	pub(super) background_executor: BackgroundExecutor,
	pub(super) foreground_executor: ForegroundExecutor,
}

impl AppContext for AsyncApp {
	#[track_caller]
	fn new<T: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
		self.update(|cx| cx.new(build_entity))
	}

	#[track_caller]
	fn update_entity<T: 'static, R>(
		&mut self, handle: &Entity<T>, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> R {
		self.update(|cx| cx.update_entity(handle, update))
	}

	#[track_caller]
	fn read_entity<T, R>(&self, handle: &Entity<T>, read: impl FnOnce(&T, &App) -> R) -> R
	where
		T: 'static,
	{
		self.read(|cx| cx.read_entity(handle, read))
	}

	fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
	where
		R: Send + 'static,
	{
		self.background_executor.spawn(future)
	}

	#[track_caller]
	fn update_window<R>(
		&mut self, window: AnyWindowHandle,
		update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
	) -> Result<R> {
		self.update(|cx| cx.update_window(window, update))
	}
}

impl AsyncApp {
	/// Schedules the windows to be rendered again: every view that they show is rendered when the
	/// turn ends, also the views that nothing has put out of date. No observer is told.
	///
	/// # Panics
	///
	/// Panics as [`update`](Self::update) does.
	#[track_caller]
	pub fn refresh(&self) {
		self.update(App::refresh_windows);
	}

	/// Get an executor which can be used to spawn futures in the background.
	#[must_use]
	pub fn background_executor(&self) -> &BackgroundExecutor {
		&self.background_executor
	}

	/// Get an executor which can be used to spawn futures in the foreground.
	#[must_use]
	pub fn foreground_executor(&self) -> &ForegroundExecutor {
		&self.foreground_executor
	}

	/// Invoke the given function in the context of the app.
	///
	/// The effects it leaves are flushed at the end of the turn, not when this returns.
	///
	/// # Panics
	///
	/// Panics if the app is gone, or if this is called from inside a callback that was given the
	/// app, such as a listener, an observer, or the function of another `update` or of a read.
	#[track_caller]
	pub fn update<R>(&self, f: impl FnOnce(&mut App) -> R) -> R {
		let app = self.app();
		let mut app = app.try_borrow_mut().expect(APP_IN_USE);
		f(&mut app)
	}

	#[track_caller]
	fn read<R>(&self, f: impl FnOnce(&App) -> R) -> R {
		let app = self.app();
		let app = app.try_borrow().expect(APP_IN_USE);
		f(&app)
	}

	#[track_caller]
	fn app(&self) -> Rc<RefCell<App>> {
		self.app.upgrade().expect(APP_GONE)
	}

	/// Arrange for the given callback to be invoked whenever the given entity emits an event of a
	/// given type. The callback is provided a handle to the emitting entity and a reference to the
	/// emitted event.
	///
	/// # Panics
	///
	/// Panics as [`update`](Self::update) does.
	#[track_caller]
	pub fn subscribe<T, Event>(
		&mut self, entity: &Entity<T>, on_event: impl FnMut(Entity<T>, &Event, &mut App) + 'static,
	) -> Subscription
	where
		T: 'static + EventEmitter<Event>,
		Event: 'static,
	{
		self.update(|cx| cx.subscribe(entity, on_event))
	}

	/// Schedule a future to be polled on the app thread.
	///
	/// A future that is spawned once the app is gone is never polled.
	pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
	where
		AsyncFn: AsyncFnOnce(&mut AsyncApp) -> R + 'static,
		R: 'static,
	{
		let mut cx = self.clone();
		self.foreground_executor
			.spawn(async move { f(&mut cx).await })
	}

	/// Determine whether global state of the specified type has been assigned.
	///
	/// # Panics
	///
	/// Panics if the app is gone or is being updated.
	#[track_caller]
	pub fn has_global<G: Global>(&self) -> bool {
		self.read(App::has_global::<G>)
	}

	/// Reads the global state of the specified type, passing it to the given callback.
	///
	/// # Panics
	///
	/// Panics if no global state of the specified type has been assigned, or if the app is gone or
	/// is being updated.
	#[track_caller]
	pub fn read_global<G: Global, R>(&self, read: impl FnOnce(&G, &App) -> R) -> R {
		self.read(|cx| read(cx.global(), cx))
	}

	/// Reads the global state of the specified type, passing it to the given callback.
	///
	/// Similar to [`AsyncApp::read_global`], but returns `None` instead of panicking if no state
	/// of the specified type has been assigned.
	///
	/// # Panics
	///
	/// Panics if the app is gone or is being updated.
	#[track_caller]
	pub fn try_read_global<G: Global, R>(&self, read: impl FnOnce(&G, &App) -> R) -> Option<R> {
		self.read(|cx| Some(read(cx.try_global()?, cx)))
	}

	/// Reads the global state of the specified type, passing it to the given callback.
	/// A default value is assigned if a global of this type has not yet been assigned.
	///
	/// The observers of the global are told, as [`App::default_global`] tells them.
	///
	/// # Panics
	///
	/// Panics as [`update`](Self::update) does.
	#[track_caller]
	pub fn read_default_global<G: Global + Default, R>(
		&self, read: impl FnOnce(&G, &App) -> R,
	) -> R {
		self.update(|cx| {
			cx.default_global::<G>();
			read(cx.global(), cx)
		})
	}

	/// A convenience method for [`App::update_global`](BorrowAppContext::update_global)
	/// for updating the global state of the specified type.
	///
	/// # Panics
	///
	/// Panics if a global for that type has not been assigned or is already being updated, and
	/// as [`update`](Self::update) does.
	#[track_caller]
	pub fn update_global<G: Global, R>(&self, update: impl FnOnce(&mut G, &mut App) -> R) -> R {
		self.update(|cx| cx.update_global(update))
	}

	/// Run something using this entity and cx, when the returned struct is dropped.
	///
	/// Nothing is run if the entity is released or the app is gone by then, or if the struct is
	/// [aborted](Deferred::abort).
	///
	/// # Panics
	///
	/// Dropping the returned struct panics if the app is in use already, as
	/// [`update`](Self::update) does, and if the entity is being updated.
	#[must_use]
	pub fn on_drop<T: 'static, Callback: FnOnce(&mut T, &mut Context<T>) + 'static>(
		&self, entity: &WeakEntity<T>, f: Callback,
	) -> Deferred<impl FnOnce() + use<T, Callback>> {
		let entity = entity.clone();
		let app = Weak::clone(&self.app);
		defer(move || {
			// A task that the app still holds is dropped with it.
			let (Some(app), Some(entity)) = (app.upgrade(), entity.upgrade()) else {
				return;
			};
			let mut app = app.try_borrow_mut().expect(APP_IN_USE);
			entity.update(&mut *app, f);
		})
	}
}
