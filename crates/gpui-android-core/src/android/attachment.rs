use gpui_android_wire::{AttachmentId, BatchSeq, Header};

use crate::app::WindowId;
use crate::event_targets::EventTargets;

const FIRST: BatchSeq = BatchSeq(1);

/// A host that is attached, and how far it is through the batches it was sent.
#[derive(Debug)]
pub(crate) struct Attachment {
	id: AttachmentId,
	/// The window that the host shows.
	window: WindowId,
	next_seq: BatchSeq,
	/// The batch the host has been sent and has not yet reported applied.
	outstanding: Option<Outstanding>,
	/// The last batch sent that moves input focus, or 0 if none has.
	moved_focus: BatchSeq,
	/// Whether the host was sent a batch that has it attach again, after which it is sent no other.
	attaching_again: bool,
}

#[derive(Debug)]
struct Outstanding {
	seq: BatchSeq,
	/// The event targets of what the host shows until it applies the batch, or `None` if they
	/// are the window's: the batch changes no node.
	shown: Option<EventTargets>,
}

/// What a host has of the tree when a batch reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Base {
	/// No nodes: the host has just attached.
	Nothing,
	/// The tree as the batch before left it.
	LastBatch,
}

impl Attachment {
	pub(crate) fn new(id: AttachmentId, window: WindowId) -> Self {
		Self {
			id,
			window,
			next_seq: FIRST,
			outstanding: None,
			moved_focus: BatchSeq(0),
			attaching_again: false,
		}
	}

	pub(crate) fn id(&self) -> AttachmentId {
		self.id
	}

	pub(crate) fn window(&self) -> WindowId {
		self.window
	}

	/// The header of the next batch and what it builds on, or `None` while the host has not
	/// applied the last one, and once it was told to attach again.
	pub(crate) fn next_batch(&self) -> Option<(Header, Base)> {
		if self.outstanding.is_some() || self.attaching_again {
			return None;
		}
		let header = Header {
			attachment: self.id,
			seq: self.next_seq,
		};
		let base = if self.next_seq == FIRST {
			Base::Nothing
		} else {
			Base::LastBatch
		};
		Some((header, base))
	}

	/// Records that the batch [`next_batch`](Self::next_batch) described was submitted, that
	/// until the host applies it an event is on one of `shown`, or on one of the window's event
	/// targets if that is `None`, and whether it `moves_focus`.
	pub(crate) fn sent(&mut self, shown: Option<EventTargets>, moves_focus: bool) {
		self.outstanding = Some(Outstanding {
			seq: self.next_seq,
			shown,
		});
		if moves_focus {
			self.moved_focus = self.next_seq;
		}
		let following = self.next_seq.0.checked_add(1);
		self.next_seq = BatchSeq(following.expect("a host is sent fewer than 2^32 batches"));
	}

	/// Records that the batch just sent has the host attach again.
	pub(crate) fn attaches_again(&mut self) {
		self.attaching_again = true;
	}

	/// Whether the host shows views that are gone: it was told to attach again, or it was sent a
	/// tree of its window and the app has since `removed` that window.
	pub(crate) fn shows_removed(&self, removed: bool) -> bool {
		self.attaching_again || (removed && self.next_seq != FIRST)
	}

	/// Whether the host was sent a batch after `seq` that moves input focus. Where the host says
	/// focus is when `seq` was the last batch it applied is then older than where the app moved it.
	pub(crate) fn moved_focus_after(&self, seq: BatchSeq) -> bool {
		self.moved_focus > seq
	}

	/// Records that the host applied batch `seq`.
	///
	/// # Panics
	///
	/// Panics if that is not the batch outstanding, which is a bug in the host.
	pub(crate) fn applied(&mut self, seq: BatchSeq) {
		assert_eq!(
			self.outstanding.as_ref().map(|outstanding| outstanding.seq),
			Some(seq),
			"the host reported a batch applied that is not the one outstanding"
		);
		self.outstanding = None;
	}

	/// The event targets of what the host shows, for an event that happened when `seq` was the
	/// last batch the host had applied. Returns `None` if the host shows the window as it was last
	/// rendered, whose event targets the window has.
	///
	/// # Panics
	///
	/// Panics if `seq` is not the last batch the host reported applied, which is a bug in the
	/// host: it reports events and applied batches in the order they happen.
	pub(crate) fn shown(&self, seq: BatchSeq) -> Option<&EventTargets> {
		let sent = self.next_seq.0 - FIRST.0;
		let applied = sent - u32::from(self.outstanding.is_some());
		assert_eq!(
			seq,
			BatchSeq(applied),
			"the host reported an event on a batch that is not the last it applied"
		);
		self.outstanding
			.as_ref()
			.and_then(|outstanding| outstanding.shown.as_ref())
	}
}
