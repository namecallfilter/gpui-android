// Adapted from gpui 0.3.0, `src/gpui.rs`: `VisualContext`.

use crate::{AnyWindowHandle, AppContext, Context, Entity, Focusable, Window};

/// This trait is used for the different visual contexts in GPUI that
/// require a window to be present.
pub trait VisualContext: AppContext {
	/// The result type for window operations.
	type Result<T>;

	/// Returns the handle of the window associated with this context.
	fn window_handle(&self) -> AnyWindowHandle;

	/// Update a view with the given callback.
	fn update_window_entity<T: 'static, R>(
		&mut self, entity: &Entity<T>,
		update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
	) -> Self::Result<R>;

	/// Create a new entity, with access to `Window`.
	fn new_window_entity<T: 'static>(
		&mut self, build_entity: impl FnOnce(&mut Window, &mut Context<T>) -> T,
	) -> Self::Result<Entity<T>>;

	/// Focus a entity in the window, if it implements the [`Focusable`] trait.
	fn focus<V>(&mut self, entity: &Entity<V>) -> Self::Result<()>
	where
		V: Focusable;
}
