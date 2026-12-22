use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use gpui_android_wire::{BatchSeq, BatchWriter, ValueId};

use crate::android::{Command, DragEnded, DragReleased, DrivenValue, Settled};
use crate::{App, Entity, WeakEntity};

/// The driven values that a host has, as the batches sent to it left them.
///
/// The host is given a value in the batch that first binds a prop to it or shows a node whose
/// scrolls or presses move it, and keeps it until a batch after the app drops its last handle to
/// the value.
#[derive(Debug, Default)]
pub(crate) struct HostValues {
	values: BTreeMap<ValueId, HostValue>,
}

#[derive(Debug)]
struct HostValue {
	/// Weak, so that the value is deleted from the host once the app has no handle to it.
	value: WeakEntity<DrivenValue>,
	/// How many commands the app had given the value when the host was last given one, or its
	/// number.
	given: u32,
	/// The batch that last gave the host a command of the value, or its number.
	given_in: BatchSeq,
	/// Whether the host was last told that the app observes the value.
	observed: bool,
}

/// What a host is to be told of a value it has.
enum Outdated {
	/// The app has dropped the value.
	Dropped,
	/// The app gave the value a command since the host was given one, the last of `commands`, or
	/// began or ended observing it, or both.
	Changed {
		command: Option<(Command, u32)>,
		observed: Option<bool>,
	},
}

impl HostValues {
	/// Writes the op that creates each of `values` that the host does not have yet.
	pub(crate) fn create<'a>(
		&mut self, values: impl Iterator<Item = &'a Entity<DrivenValue>>, writer: &mut BatchWriter,
		cx: &App,
	) {
		for value in values {
			if let Entry::Vacant(entry) = self.values.entry(cx.read_untracked(value).id()) {
				entry.insert(HostValue::create(value, writer, cx));
			}
		}
	}

	/// Whether [`write_changes`](Self::write_changes) would write an op.
	pub(crate) fn has_changes(&self, cx: &App) -> bool {
		self.values.values().any(|host| host.outdated(cx).is_some())
	}

	/// Writes the ops that give the host what changed of its values since the last batch: the
	/// last command the app gave each, whether the app observes them, and the values the app
	/// dropped.
	pub(crate) fn write_changes(&mut self, writer: &mut BatchWriter, cx: &mut App) {
		let seq = writer.header().seq;
		self.values.retain(|&id, host| match host.outdated(cx) {
			None => true,
			Some(Outdated::Dropped) => {
				writer.delete_value(id);
				false
			}
			Some(Outdated::Changed { command, observed }) => {
				if let Some((command, commands)) = command {
					match command {
						Command::Set(number) => writer.set_value(id, number),
						Command::Animate {
							token,
							target,
							timing,
						} => writer.animate_value(id, token, target, timing),
					}
					host.value
						.update(cx, |value, _| value.sent())
						.expect("the value was not dropped above");
					host.given = commands;
					host.given_in = seq;
				}
				if let Some(observed) = observed {
					writer.observe_value(id, observed);
					host.observed = observed;
				}
				true
			}
		});
	}

	/// Writes the ops that create every value the host had and the app has not dropped, on a host
	/// that has none of them. They are created unobserved.
	pub(crate) fn snapshot(&mut self, writer: &mut BatchWriter, cx: &App) {
		self.values.retain(|_, host| match host.value.upgrade() {
			Some(value) => {
				*host = HostValue::create(&value, writer, cx);
				true
			}
			None => false,
		});
	}

	/// Tells `value` that the host moved it to `number` when `seq` was the last batch the host
	/// had applied, unless the host no longer has the value or the app has dropped it, or the host
	/// had not applied the app's last command of it then: the app gave it one since the last batch
	/// that gave the host one, or that batch came after `seq`.
	pub(crate) fn changed(&self, value: ValueId, number: f32, seq: BatchSeq, cx: &mut App) {
		let Some(host) = self.values.get(&value) else {
			return;
		};
		let Some(value) = host.value.upgrade() else {
			return;
		};
		if host.is_current(&value, seq, cx) {
			value.update(cx, |value, cx| value.told(number, cx));
		}
	}

	/// Has `value` emit `ended`, unless the app has dropped it. A drag that settled moves the
	/// value to its number, unless the host was given a command of the value after `seq`, or has
	/// yet to be given one.
	pub(crate) fn drag_ended(&self, value: ValueId, ended: DragEnded, seq: BatchSeq, cx: &mut App) {
		let Some(host) = self.values.get(&value) else {
			return;
		};
		let Some(value) = host.value.upgrade() else {
			return;
		};
		let settled =
			matches!(ended, DragEnded::Settled { .. }) && host.is_current(&value, seq, cx);
		value.update(cx, |value, cx| {
			if settled {
				value.told(ended.number(), cx);
			}
			value.drag_ended(ended, cx);
		});
	}

	/// Tells `value` that a finger took it to move it, unless the host no longer has the value or
	/// the app has dropped it.
	pub(crate) fn drag_started(&self, value: ValueId, cx: &mut App) {
		let Some(value) = self
			.values
			.get(&value)
			.and_then(|host| host.value.upgrade())
		else {
			return;
		};
		value.update(cx, DrivenValue::drag_started);
	}

	/// Tells `value` that the finger let go of it as `released` says, unless the host no longer has
	/// the value or the app has dropped it.
	pub(crate) fn drag_released(&self, value: ValueId, released: DragReleased, cx: &mut App) {
		let Some(value) = self
			.values
			.get(&value)
			.and_then(|host| host.value.upgrade())
		else {
			return;
		};
		value.update(cx, |_, cx| cx.emit(released));
	}

	/// Tells each value the app has not dropped that the host detached.
	pub(crate) fn detached(&self, cx: &mut App) {
		for host in self.values.values() {
			if let Some(value) = host.value.upgrade() {
				value.update(cx, DrivenValue::host_detached);
			}
		}
	}

	/// Tells `value` that its animation `token` ended as `settled` says, unless the host no longer
	/// has the value or the app has dropped it, which resolved the animation's task already.
	pub(crate) fn settled(&self, value: ValueId, token: u32, settled: Settled, cx: &mut App) {
		let Some(value) = self
			.values
			.get(&value)
			.and_then(|host| host.value.upgrade())
		else {
			return;
		};
		value.update(cx, |value, cx| value.settled(token, settled, cx));
	}
}

impl HostValue {
	/// Writes the op that creates `value` at its number, moved as its source says. An animation
	/// that is the app's last command is left for [`HostValues::write_changes`] to give.
	fn create(value: &Entity<DrivenValue>, writer: &mut BatchWriter, cx: &App) -> Self {
		let state = cx.read_untracked(value);
		writer.create_value(state.id(), state.number(), state.source());
		let given = match state.last_command() {
			Command::Set(_) => state.commands(),
			Command::Animate { token, .. } => token - 1,
		};
		Self {
			value: value.downgrade(),
			given,
			given_in: writer.header().seq,
			observed: false,
		}
	}

	/// Whether a number that the host had for `value` when `seq` was the last batch it applied is
	/// the app's latest: no command of the app's came after it.
	fn is_current(&self, value: &Entity<DrivenValue>, seq: BatchSeq, cx: &App) -> bool {
		seq >= self.given_in && cx.read_untracked(value).commands() == self.given
	}

	fn outdated(&self, cx: &App) -> Option<Outdated> {
		let Some(value) = self.value.upgrade() else {
			return Some(Outdated::Dropped);
		};
		let state = cx.read_untracked(&value);
		let command =
			(state.commands() != self.given).then(|| (state.last_command(), state.commands()));
		let observed = cx.is_observed(value.entity_id());
		let observed = (observed != self.observed).then_some(observed);
		(command.is_some() || observed.is_some()).then_some(Outdated::Changed { command, observed })
	}
}
