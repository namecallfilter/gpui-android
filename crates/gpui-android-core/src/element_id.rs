// Adapted from gpui 0.3.0, `src/window.rs`.

use std::panic::Location;
use std::sync::Arc;

use crate::{EntityId, SharedString};

/// An identifier for an [`Element`](crate::Element).
///
/// Can be constructed with a string, a number, or both.
///
/// An element with an id is matched with the sibling that had the same id in the last render,
/// wherever it then was among its siblings.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum ElementId {
	/// An integer ID.
	Integer(u64),
	/// A string based ID.
	Name(SharedString),
	/// A combination of a name and an integer.
	NamedInteger(SharedString, u64),
	/// A code location.
	CodeLocation(Location<'static>),
}

impl ElementId {
	/// Constructs an `ElementId::NamedInteger` from a name and `usize`.
	///
	/// # Panics
	///
	/// Panics if a `usize` is wider than 64 bits, which it is on no supported target.
	pub fn named_usize(name: impl Into<SharedString>, integer: usize) -> Self {
		Self::NamedInteger(name.into(), self::integer(integer))
	}
}

fn integer(id: usize) -> u64 {
	u64::try_from(id).expect("a `usize` fits in a `u64` on every supported target")
}

impl From<u64> for ElementId {
	fn from(id: u64) -> Self {
		Self::Integer(id)
	}
}

impl From<usize> for ElementId {
	fn from(id: usize) -> Self {
		Self::Integer(integer(id))
	}
}

impl From<i32> for ElementId {
	fn from(id: i32) -> Self {
		Self::Integer(i64::from(id).cast_unsigned())
	}
}

impl From<SharedString> for ElementId {
	fn from(name: SharedString) -> Self {
		Self::Name(name)
	}
}

impl From<String> for ElementId {
	fn from(name: String) -> Self {
		Self::Name(name.into())
	}
}

impl From<Arc<str>> for ElementId {
	fn from(name: Arc<str>) -> Self {
		Self::Name(name.into())
	}
}

impl From<&'static str> for ElementId {
	fn from(name: &'static str) -> Self {
		Self::Name(SharedString::new_static(name))
	}
}

impl From<(&'static str, EntityId)> for ElementId {
	fn from((name, id): (&'static str, EntityId)) -> Self {
		Self::NamedInteger(SharedString::new_static(name), id.as_u64())
	}
}

impl From<(&'static str, usize)> for ElementId {
	fn from((name, id): (&'static str, usize)) -> Self {
		Self::named_usize(SharedString::new_static(name), id)
	}
}

impl From<(SharedString, usize)> for ElementId {
	fn from((name, id): (SharedString, usize)) -> Self {
		Self::named_usize(name, id)
	}
}

impl From<(&'static str, u64)> for ElementId {
	fn from((name, id): (&'static str, u64)) -> Self {
		Self::NamedInteger(SharedString::new_static(name), id)
	}
}

impl From<(&'static str, u32)> for ElementId {
	fn from((name, id): (&'static str, u32)) -> Self {
		Self::NamedInteger(SharedString::new_static(name), id.into())
	}
}
