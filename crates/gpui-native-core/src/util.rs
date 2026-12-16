// Adapted from gpui 0.2.2, `src/util.rs`.

//! What GPUI takes from its `util` crate and hands to an app, and the [`FluentBuilder`] of the
//! [prelude](crate::prelude).

#![expect(
	clippy::pedantic,
	reason = "vendored from GPUI; kept close to upstream"
)]

pub use gpui_util::Deferred;

/// A helper trait for building complex objects with imperative conditionals in a fluent style.
pub trait FluentBuilder {
	/// Imperatively modify self with the given closure.
	fn map<U>(self, f: impl FnOnce(Self) -> U) -> U
	where
		Self: Sized,
	{
		f(self)
	}

	/// Conditionally modify self with the given closure.
	fn when(self, condition: bool, then: impl FnOnce(Self) -> Self) -> Self
	where
		Self: Sized,
	{
		self.map(|this| if condition { then(this) } else { this })
	}

	/// Conditionally modify self with the given closure.
	fn when_else(
		self, condition: bool, then: impl FnOnce(Self) -> Self, else_fn: impl FnOnce(Self) -> Self,
	) -> Self
	where
		Self: Sized,
	{
		self.map(|this| if condition { then(this) } else { else_fn(this) })
	}

	/// Conditionally unwrap and modify self with the given closure, if the given option is Some.
	fn when_some<T>(self, option: Option<T>, then: impl FnOnce(Self, T) -> Self) -> Self
	where
		Self: Sized,
	{
		self.map(|this| {
			if let Some(value) = option {
				then(this, value)
			} else {
				this
			}
		})
	}
	/// Conditionally unwrap and modify self with the given closure, if the given option is None.
	fn when_none<T>(self, option: &Option<T>, then: impl FnOnce(Self) -> Self) -> Self
	where
		Self: Sized,
	{
		self.map(|this| if option.is_some() { this } else { then(this) })
	}
}
