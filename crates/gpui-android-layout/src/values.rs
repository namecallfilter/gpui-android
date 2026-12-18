use std::collections::HashMap;
use std::collections::hash_map::Entry;

use gpui_android_wire::{NodeId, Pinch, Prop, PropChange, PropId, ValueId, ValueIds, ValueSource};

use crate::apply_error::ApplyError;

/// The driven values that a host has, and the props of each node that name one: the props bound
/// to a value, the values that its scrolls move and that it presses, the values that it drags and
/// pinches, and the value that its back gesture moves.
#[derive(Debug, Default)]
pub(crate) struct Values {
	values: HashMap<ValueId, Value>,
	/// The props of each node that name a value, once for each value they name.
	uses: HashMap<NodeId, Vec<(PropId, ValueId)>>,
}

#[derive(Debug)]
struct Value {
	/// How many times the props of nodes name the value.
	uses: u32,
	source: ValueSource,
}

impl Values {
	pub(crate) fn create(&mut self, value: ValueId, source: ValueSource) -> Result<(), ApplyError> {
		match self.values.entry(value) {
			Entry::Occupied(_) => Err(ApplyError::ValueReused { value }),
			Entry::Vacant(entry) => {
				entry.insert(Value { uses: 0, source });
				Ok(())
			}
		}
	}

	pub(crate) fn delete(&mut self, value: ValueId) -> Result<(), ApplyError> {
		match self.values.remove(&value) {
			None => Err(ApplyError::ValueMissing { value }),
			Some(Value { uses: 0, .. }) => Ok(()),
			Some(_) => Err(ApplyError::ValueDeletedInUse { value }),
		}
	}

	pub(crate) fn get(&self, value: ValueId) -> Result<(), ApplyError> {
		self.value(value).map(|_| ())
	}

	/// Records what `change` does to the props of `node` that name a value: a binding binds its
	/// prop to a value that exists, `ScrollValues` names values that exist and are scroll-linked,
	/// `PressValues` values that exist and are press-linked, `Drag` and `DragAcross` a value that
	/// exists and is free, `Pinch` values that exist and are free, `BackValue` a value that exists
	/// and is back-linked, and any other set or a reset leaves its prop naming none.
	pub(crate) fn change(
		&mut self, node: NodeId, change: PropChange<'_>,
	) -> Result<(), ApplyError> {
		let (prop, single, linked) = match change {
			PropChange::Set(Prop::ScrollValues(linked)) => (PropId::ScrollValues, None, linked),
			PropChange::Set(Prop::PressValues(pressed)) => (PropId::PressValues, None, pressed),
			PropChange::Set(prop @ (Prop::Drag(Some(drag)) | Prop::DragAcross(Some(drag)))) => {
				self.free(drag.value)?;
				(prop.id(), Some(drag.value), ValueIds::NONE)
			}
			PropChange::Set(Prop::BackValue(Some(value))) => {
				if !matches!(self.value(value)?.source, ValueSource::Back { .. }) {
					return Err(ApplyError::ValueNotBackLinked { value });
				}
				(PropId::BackValue, Some(value), ValueIds::NONE)
			}
			PropChange::Set(prop) => (prop.id(), None, ValueIds::NONE),
			PropChange::Reset(prop) => (prop, None, ValueIds::NONE),
			PropChange::Bind(binding) => {
				self.get(binding.value)?;
				(binding.prop(), Some(binding.value), ValueIds::NONE)
			}
		};
		for value in linked.iter() {
			match (prop, self.value(value)?.source) {
				(
					PropId::ScrollValues,
					ValueSource::ScrollOffset { .. } | ValueSource::ScrollMovement { .. },
				)
				| (PropId::PressValues, ValueSource::Pressed { .. }) => {}
				(PropId::ScrollValues, _) => {
					return Err(ApplyError::ValueNotScrollLinked { value });
				}
				_ => return Err(ApplyError::ValueNotPressLinked { value }),
			}
		}
		let pinch = match change {
			PropChange::Set(Prop::Pinch(pinch)) => pinch,
			_ => None,
		};
		let pinched = pinch.into_iter().flat_map(Pinch::values);
		for value in pinched.clone() {
			self.free(value)?;
		}
		let named = single.into_iter().chain(pinched).chain(linked.iter());
		let mut named = named.peekable();
		if named.peek().is_none() && (self.uses.is_empty() || !self.uses.contains_key(&node)) {
			return Ok(());
		}
		let Self { values, uses } = self;
		let node_uses = uses.entry(node).or_default();
		node_uses.retain(|&(naming, value)| {
			if naming == prop {
				values
					.get_mut(&value)
					.expect("a value that a prop names exists")
					.uses -= 1;
			}
			naming != prop
		});
		for value in named {
			node_uses.push((prop, value));
			values
				.get_mut(&value)
				.expect("the value was checked above")
				.uses += 1;
		}
		if node_uses.is_empty() {
			uses.remove(&node);
		}
		Ok(())
	}

	pub(crate) fn forget(&mut self, node: NodeId) {
		let Self { values, uses } = self;
		for (_, value) in uses.remove(&node).into_iter().flatten() {
			values
				.get_mut(&value)
				.expect("a value that a prop names exists")
				.uses -= 1;
		}
	}

	fn free(&self, value: ValueId) -> Result<(), ApplyError> {
		match self.value(value)?.source {
			ValueSource::Free => Ok(()),
			_ => Err(ApplyError::ValueNotFree { value }),
		}
	}

	fn value(&self, value: ValueId) -> Result<&Value, ApplyError> {
		self.values
			.get(&value)
			.ok_or(ApplyError::ValueMissing { value })
	}
}
