use std::collections::HashMap;
use std::collections::hash_map::Entry;

use gpui_android_wire::{NodeId, Pinch, Prop, PropChange, PropId, ValueId, ValueIds, ValueSource};

use crate::apply_error::ApplyError;
use crate::followed::FromFrame;

/// The driven values that a host has, and the props of each node that name one: the props bound
/// to a value, the values that its scrolls move and that it presses, the values that it drags and
/// pinches, and the value that its back gesture moves.
#[derive(Debug, Default)]
pub(crate) struct Values {
	by_id: HashMap<ValueId, Value>,
	/// The props of each node that name a value, once for each value they name.
	uses: HashMap<NodeId, Vec<(PropId, ValueId)>>,
	/// The values whose range follows a frame, in the order they were created.
	ranges: Vec<FrameRange>,
}

/// A value that scrolls move within a range from 0 to a length that follows a frame.
#[derive(Debug)]
pub(crate) struct FrameRange {
	pub(crate) value: ValueId,
	pub(crate) from: FromFrame,
	/// The node whose scrolls move the value, if a node's do.
	pub(crate) reader: Option<NodeId>,
	/// The node whose frame the range follows, if it follows one.
	pub(crate) source: Option<NodeId>,
	/// The length that the host was last told the range goes to.
	shown: f32,
}

#[derive(Debug)]
struct Value {
	/// How many times the props of nodes name the value.
	uses: u32,
	source: ValueSource,
}

impl Values {
	pub(crate) fn create(&mut self, value: ValueId, source: ValueSource) -> Result<(), ApplyError> {
		match self.by_id.entry(value) {
			Entry::Occupied(_) => Err(ApplyError::ValueReused { value }),
			Entry::Vacant(entry) => {
				entry.insert(Value { uses: 0, source });
				if let ValueSource::ScrollMovementToFrame {
					frame,
					quantity,
					scale,
					offset,
					..
				} = source
				{
					self.ranges.push(FrameRange {
						value,
						from: FromFrame {
							frame,
							quantity,
							scale,
							offset,
						},
						reader: None,
						source: None,
						shown: 0.,
					});
				}
				Ok(())
			}
		}
	}

	pub(crate) fn delete(&mut self, value: ValueId) -> Result<(), ApplyError> {
		match self.by_id.remove(&value) {
			None => Err(ApplyError::ValueMissing { value }),
			Some(Value { uses: 0, .. }) => {
				self.ranges.retain(|range| range.value != value);
				Ok(())
			}
			Some(_) => Err(ApplyError::ValueDeletedInUse { value }),
		}
	}

	/// Has each value whose range follows a frame follow the frame that `source` finds for the
	/// node whose `ScrollValues` names it, of several the one with the lowest id, if one does.
	pub(crate) fn refollow(
		&mut self, mut source: impl FnMut(NodeId, &FromFrame) -> Option<NodeId>,
	) {
		let Self { uses, ranges, .. } = self;
		for range in ranges {
			range.reader = uses
				.iter()
				.filter(|(_, names)| names.contains(&(PropId::ScrollValues, range.value)))
				.map(|(&node, _)| node)
				.min();
			range.source = range.reader.and_then(|reader| source(reader, &range.from));
		}
	}

	pub(crate) fn ranges_mut(&mut self) -> &mut [FrameRange] {
		&mut self.ranges
	}

	pub(crate) fn get(&self, value: ValueId) -> Result<(), ApplyError> {
		self.value(value).map(|_| ())
	}

	/// Records what `change` does to the props of `node` that name a value: a binding binds its
	/// prop to a value that exists, `ScrollValues` names values that exist and are scroll-linked,
	/// `PressValues` and `ListRefreshPresses` values that exist and are press-linked, `Drag` and `DragAcross` a value that
	/// exists and is free, `Pinch` values that exist and are free, `BackValue` a value that exists
	/// and is back-linked, and any other set or a reset leaves its prop naming none.
	pub(crate) fn change(
		&mut self, node: NodeId, change: PropChange<'_>,
	) -> Result<(), ApplyError> {
		let (prop, single, linked) = match change {
			PropChange::Set(Prop::ScrollValues(linked)) => (PropId::ScrollValues, None, linked),
			PropChange::Set(
				prop @ (Prop::PressValues(pressed) | Prop::ListRefreshPresses(pressed)),
			) => (prop.id(), None, pressed),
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
					ValueSource::ScrollOffset { .. }
					| ValueSource::ScrollMovement { .. }
					| ValueSource::ScrollMovementToFrame { .. },
				)
				| (PropId::PressValues | PropId::ListRefreshPresses, ValueSource::Pressed { .. }) => {}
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
		self.replace_prop_uses(node, prop, named);
		Ok(())
	}

	/// Records that `prop` on `node` is bound to `value`.
	pub(crate) fn bind(
		&mut self, node: NodeId, prop: PropId, value: ValueId,
	) -> Result<(), ApplyError> {
		self.get(value)?;
		self.replace_prop_uses(node, prop, [value]);
		Ok(())
	}

	/// Records that `prop` on `node` no longer names any driven value.
	pub(crate) fn clear_prop(&mut self, node: NodeId, prop: PropId) {
		if self.uses.is_empty() || !self.uses.contains_key(&node) {
			return;
		}
		self.replace_prop_uses(node, prop, []);
	}

	fn replace_prop_uses(
		&mut self, node: NodeId, prop: PropId, named: impl IntoIterator<Item = ValueId>,
	) {
		let Self { by_id, uses, .. } = self;
		let node_uses = uses.entry(node).or_default();
		node_uses.retain(|&(naming, value)| {
			if naming == prop {
				by_id
					.get_mut(&value)
					.expect("a value that a prop names exists")
					.uses -= 1;
			}
			naming != prop
		});
		for value in named {
			node_uses.push((prop, value));
			by_id
				.get_mut(&value)
				.expect("the value was checked above")
				.uses += 1;
		}
		if node_uses.is_empty() {
			uses.remove(&node);
		}
	}

	pub(crate) fn forget(&mut self, node: NodeId) {
		let Self { by_id, uses, .. } = self;
		for (_, value) in uses.remove(&node).into_iter().flatten() {
			by_id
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
		self.by_id
			.get(&value)
			.ok_or(ApplyError::ValueMissing { value })
	}
}

impl FrameRange {
	/// Records that the range goes to `length` dp, and returns whether that changed.
	pub(crate) fn show(&mut self, length: f32) -> bool {
		#[expect(
			clippy::float_cmp,
			reason = "the host is told a length again only if it is another number"
		)]
		let changed = length != self.shown;
		self.shown = length;
		changed
	}
}
