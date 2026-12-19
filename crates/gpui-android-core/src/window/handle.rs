// Adapted from gpui 0.3.0, `src/window.rs`: `WindowHandle` and `AnyWindowHandle`.

use std::any::TypeId;
use std::fmt::{self, Debug, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::{AnyView, App, AppContext, Context, Result, Window, WindowId};

/// A handle to a window with a specific root view type.
/// Note that this does not keep the window alive on its own.
pub struct WindowHandle<V> {
	any: AnyWindowHandle,
	state_type: PhantomData<fn(V) -> V>,
}

impl<V: 'static> WindowHandle<V> {
	pub(crate) fn new(any: AnyWindowHandle) -> Self {
		Self {
			any,
			state_type: PhantomData,
		}
	}

	/// The window that this is a handle of.
	#[must_use]
	pub fn window_id(&self) -> WindowId {
		self.any.id
	}

	/// Updates the window's root view, with the window beside it.
	///
	/// # Errors
	///
	/// Fails if the app has removed the window, or the window is being updated: this is called
	/// from inside its own listener, render or update.
	///
	/// # Panics
	///
	/// Panics if the root view is already being updated, or as
	/// [`AsyncApp::update`](crate::AsyncApp::update) does when `cx` is an
	/// [`AsyncApp`](crate::AsyncApp).
	pub fn update<C: AppContext, R>(
		&self, cx: &mut C, update: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
	) -> Result<R> {
		cx.update_window(self.any, |root, window, cx| {
			let root = root
				.downcast::<V>()
				.expect("a window keeps the root view that its handle was made with");
			root.update(cx, |root, cx| update(root, window, cx))
		})
	}
}

impl<V> Copy for WindowHandle<V> {}

impl<V> Clone for WindowHandle<V> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<V> PartialEq for WindowHandle<V> {
	fn eq(&self, other: &Self) -> bool {
		self.any == other.any
	}
}

impl<V> Eq for WindowHandle<V> {}

impl<V> Hash for WindowHandle<V> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.any.hash(state);
	}
}

impl<V> Debug for WindowHandle<V> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WindowHandle")
			.field("id", &self.any.id)
			.finish()
	}
}

impl<V> From<WindowHandle<V>> for AnyWindowHandle {
	fn from(handle: WindowHandle<V>) -> Self {
		handle.any
	}
}

/// A handle to a window with any root view type, which can be downcast to a window with a specific
/// root view type.
///
/// It is a handle of the window as one call to [`App::open_window`] opened it: once the app
/// removes the window, it reaches no window, not even one that the app opens with the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnyWindowHandle {
	id: WindowId,
	/// How many times the app had opened the window `id`, this time included.
	opened: u32,
	state_type: TypeId,
}

impl AnyWindowHandle {
	/// The handle of the window `id` as the app opened it for the `opened`th time, with a root
	/// view of the type `state_type`.
	pub(crate) fn new(id: WindowId, opened: u32, state_type: TypeId) -> Self {
		Self {
			id,
			opened,
			state_type,
		}
	}

	/// The window that this is a handle of.
	#[must_use]
	pub fn window_id(&self) -> WindowId {
		self.id
	}

	/// This handle as one of a window whose root view is a `T`, or `None` if it is not.
	#[must_use]
	pub fn downcast<T: 'static>(&self) -> Option<WindowHandle<T>> {
		(self.state_type == TypeId::of::<T>()).then(|| WindowHandle::new(*self))
	}

	/// Updates the window, given its root view.
	///
	/// # Errors
	///
	/// Fails as [`WindowHandle::update`] does.
	pub fn update<C: AppContext, R>(
		self, cx: &mut C, update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
	) -> Result<R> {
		cx.update_window(self, update)
	}
}
