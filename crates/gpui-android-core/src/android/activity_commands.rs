use std::mem;

use gpui_android_wire::{BatchWriter, NodeId};

use super::Base;
use crate::SharedString;

/// What the app asked of the Activity that shows a window since the last batch, which the next
/// one asks of its host.
#[derive(Debug, Default)]
pub(crate) struct ActivityCommands {
	pub(crate) finish: bool,
	pub(crate) hide_keyboard: bool,
	/// What accessibility services are to tell the user, in order.
	pub(crate) announcements: Vec<SharedString>,
}

impl ActivityCommands {
	pub(crate) fn is_empty(&self) -> bool {
		!self.finish && !self.hide_keyboard && self.announcements.is_empty()
	}

	/// Writes the commands to the batch of the tree whose root is `root`, unless the batch shows
	/// the tree to a host from nothing, which drops them, and forgets them.
	pub(crate) fn write(&mut self, writer: &mut BatchWriter, root: NodeId, base: Base) {
		let Self {
			finish,
			hide_keyboard,
			announcements,
		} = mem::take(self);
		if base != Base::LastBatch {
			return;
		}
		if finish {
			writer.finish_activity(root);
		}
		if hide_keyboard {
			writer.hide_keyboard(root);
		}
		for text in announcements {
			writer.announce(root, &text);
		}
	}
}
