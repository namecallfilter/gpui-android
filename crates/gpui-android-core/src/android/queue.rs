use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use async_task::Runnable;
use gpui_android_wire::{AttachmentId, NodeId, PointerPhase, ValueId};
use thiserror::Error;

use crate::ForegroundExecutor;
use crate::android::HostEvent;
#[cfg(not(target_arch = "wasm32"))]
use crate::android::Instant;
use crate::executor::send_task;

/// What starts a turn on the app thread.
#[derive(Debug)]
pub(crate) enum Message {
	Host(HostEvent),
	/// A contiguous burst of coalesced list scroll/range/release events handled in one turn.
	HostBatch(Vec<HostEvent>),
	/// A task of the foreground executor can make progress.
	Task(Runnable),
	/// The queue's [`EventSender`] was dropped.
	HostGone,
}

/// Makes the queue of an app thread. The host keeps the sender, and the thread that will run the
/// app gives the queue to [`connect`](crate::android::connect).
#[must_use]
pub fn event_queue() -> (EventSender, EventQueue) {
	let (sender, messages) = mpsc::channel();
	let host_end = EventSender {
		messages: sender.clone(),
	};
	let queue = EventQueue {
		messages,
		sender,
		pending: VecDeque::new(),
		#[cfg(not(target_arch = "wasm32"))]
		drained_events: VecDeque::new(),
	};
	(host_end, queue)
}

/// The host's end of an app thread's queue. The app runs until it is dropped.
#[derive(Debug)]
pub struct EventSender {
	messages: Sender<Message>,
}

impl EventSender {
	/// Puts `event` on the queue. The app thread handles the queue's events in the order they
	/// were sent, draining waiting host events into one turn before rendering. It skips a report
	/// of something whose latest state is all the app needs, such as where the pointer is or how
	/// far a node is scrolled, that is followed at once by another report of the same thing.
	///
	/// # Errors
	///
	/// Returns an error if the app is gone.
	pub fn send(&self, event: HostEvent) -> Result<(), AppGone> {
		self.messages
			.send(Message::Host(event))
			.map_err(|_| AppGone)
	}
}

impl Drop for EventSender {
	fn drop(&mut self) {
		// If the app is gone already, there is nobody left to tell.
		let _: Result<(), _> = self.messages.send(Message::HostGone);
	}
}

/// What [`EventQueue::recv_event`] waited for.
#[derive(Debug)]
pub enum Received {
	/// The host's next event.
	Event(HostEvent),
	/// The deadline passed before an event came.
	TimedOut,
	/// The queue's [`EventSender`] was dropped, and the host sends no more events.
	HostGone,
}

/// The app that was to handle an event no longer runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the app that handles this queue's events is gone")]
pub struct AppGone;

/// An app thread's queue: the events of its host, and the tasks of its foreground executor that
/// can make progress.
#[derive(Debug)]
pub struct EventQueue {
	// A task's future can be dropped only on the app thread. The tasks still queued when the app
	// ends are: a `Receiver` drops the messages it holds when it is dropped.
	messages: Receiver<Message>,
	sender: Sender<Message>,
	/// Messages read ahead while coalescing a state report or list burst.
	pending: VecDeque<Message>,
	/// Events unpacked from a coalesced `HostBatch` for single-event callers of [`recv_event`].
	#[cfg(not(target_arch = "wasm32"))]
	drained_events: VecDeque<HostEvent>,
}

impl EventQueue {
	/// Waits for the next message. A guest built for `wasm32` has one thread, which never waits.
	#[cfg(not(target_arch = "wasm32"))]
	pub(crate) fn recv(&mut self) -> Message {
		let message = self.pending.pop_front().unwrap_or_else(|| {
			self.messages
				.recv()
				.expect("the queue holds a sender of its own, so it is never disconnected")
		});
		self.latest(message)
	}

	/// Waits up to `timeout` for the next message, returning `None` if it elapses first.
	#[cfg(not(target_arch = "wasm32"))]
	pub(crate) fn recv_timeout(&mut self, timeout: Duration) -> Option<Message> {
		let message = match self.pending.pop_front() {
			Some(message) => message,
			None => match self.messages.recv_timeout(timeout) {
				Ok(message) => message,
				Err(RecvTimeoutError::Timeout) => return None,
				Err(RecvTimeoutError::Disconnected) => {
					unreachable!("the queue holds a sender of its own, so it is never disconnected")
				}
			},
		};
		Some(self.latest(message))
	}

	/// Waits for the host's next event until `deadline`, or for as long as it takes if that is
	/// `None`, for a runtime that took the queue with
	/// [`take_connection`](crate::android::take_connection). Events are skipped as
	/// [`EventSender::send`] says.
	#[cfg(not(target_arch = "wasm32"))]
	pub fn recv_event(&mut self, deadline: Option<Instant>) -> Received {
		loop {
			if let Some(event) = self.drained_events.pop_front() {
				return Received::Event(event);
			}
			let message = match deadline {
				None => self.recv(),
				Some(deadline) => {
					let Some(message) =
						self.recv_timeout(deadline.saturating_duration_since(Instant::now()))
					else {
						return Received::TimedOut;
					};
					message
				}
			};
			match message {
				Message::Host(event) => return Received::Event(event),
				Message::HostBatch(events) => self.drained_events.extend(events),
				Message::HostGone => return Received::HostGone,
				Message::Task(_) => {
					unreachable!(
						"only an app's engine makes the executor whose tasks the queue brings"
					)
				}
			}
		}
	}

	/// The next message, if one is waiting.
	pub(crate) fn try_recv(&mut self) -> Option<Message> {
		let message = self
			.pending
			.pop_front()
			.or_else(|| self.messages.try_recv().ok())?;
		Some(self.latest(message))
	}

	/// Returns an unconsumed message to the front of the queue so FIFO ordering is preserved.
	pub(crate) fn put_back(&mut self, message: Message) {
		self.pending.push_front(message);
	}

	fn try_pop(&mut self) -> Option<Message> {
		self.pending
			.pop_front()
			.or_else(|| self.messages.try_recv().ok())
	}

	/// `message`, unless it reports a [`State`] that other reports of the same state follow at
	/// once: then the last of them. Contiguous bursts of `ListRange`, `RowReleased`, and
	/// `ListScroll` are coalesced across one another so interleaved row releases do not prevent
	/// range/scroll coalescing.
	/// No other message is ever skipped.
	fn latest(&mut self, mut message: Message) -> Message {
		if is_list_burst(&message) {
			return self.coalesce_list_burst(message);
		}
		while let Some(state) = State::reported_by(&message) {
			match self.try_pop() {
				Some(next) if State::reported_by(&next) == Some(state) => message = next,
				Some(next) => {
					self.pending.push_front(next);
					break;
				}
				None => break,
			}
		}
		message
	}

	fn coalesce_list_burst(&mut self, first: Message) -> Message {
		let mut ranges: Vec<((AttachmentId, NodeId), HostEvent)> = Vec::new();
		let mut releases: Vec<((AttachmentId, NodeId, NodeId), HostEvent)> = Vec::new();
		let mut scrolls: Vec<((AttachmentId, NodeId), HostEvent)> = Vec::new();

		let mut push = |message: Message| {
			let Message::Host(event) = message else {
				unreachable!("only host list events enter a list burst");
			};
			match event {
				HostEvent::ListRange {
					attachment, node, ..
				} => {
					let key = (attachment, node);
					if let Some((_, existing)) = ranges.iter_mut().find(|(k, _)| *k == key) {
						*existing = event;
					} else {
						ranges.push((key, event));
					}
				}
				HostEvent::RowReleased {
					attachment,
					node,
					row,
				} => {
					let key = (attachment, node, row);
					if !releases.iter().any(|(k, _)| *k == key) {
						releases.push((key, event));
					}
				}
				HostEvent::ListScroll {
					attachment, node, ..
				} => {
					let key = (attachment, node);
					if let Some((_, existing)) = scrolls.iter_mut().find(|(k, _)| *k == key) {
						*existing = event;
					} else {
						scrolls.push((key, event));
					}
				}
				_ => unreachable!("only list burst events are pushed"),
			}
		};

		push(first);
		while let Some(next) = self.try_pop() {
			if is_list_burst(&next) {
				push(next);
			} else {
				self.pending.push_front(next);
				break;
			}
		}

		let total = ranges.len() + releases.len() + scrolls.len();
		if total == 1 {
			let event = ranges
				.into_iter()
				.map(|(_, event)| event)
				.chain(releases.into_iter().map(|(_, event)| event))
				.chain(scrolls.into_iter().map(|(_, event)| event))
				.next()
				.expect("total is 1");
			return Message::Host(event);
		}
		let mut batch = Vec::with_capacity(total);
		batch.extend(ranges.into_iter().map(|(_, event)| event));
		batch.extend(releases.into_iter().map(|(_, event)| event));
		batch.extend(scrolls.into_iter().map(|(_, event)| event));
		Message::HostBatch(batch)
	}

	/// An executor whose tasks are run by the thread that takes this queue's messages.
	pub(crate) fn executor(&self) -> ForegroundExecutor {
		let sender = self.sender.clone();
		ForegroundExecutor::new(move |runnable| send_task(&sender, Message::Task(runnable)))
	}
}

fn is_list_burst(message: &Message) -> bool {
	matches!(
		message,
		Message::Host(
			HostEvent::ListRange { .. }
				| HostEvent::RowReleased { .. }
				| HostEvent::ListScroll { .. }
		)
	)
}

/// Something of the host's whose latest value is all the app needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
	/// Where the pointer is while it is down, or while it hovers.
	Pointer(AttachmentId),
	/// How far a node is scrolled.
	Scroll(AttachmentId, NodeId),
	/// The text of a text input.
	Text(AttachmentId, NodeId),
	/// What is selected of the text of a text input that the user does not change.
	Selection(AttachmentId, NodeId),
	/// The frame a node is laid out in.
	Layout(AttachmentId, NodeId),
	/// Where a node is in its window.
	LayoutInWindow(AttachmentId, NodeId),
	/// How a text is laid out.
	TextLayout(AttachmentId, NodeId),
	/// Where the cursor and the selection of a text input are.
	SelectionLayout(AttachmentId, NodeId),
	/// The size a canvas is laid out at.
	CanvasSize(AttachmentId, NodeId),
	/// What the host's view is and the screen it is on.
	Environment(AttachmentId),
	/// Where a driven value is.
	Value(AttachmentId, ValueId),
}

impl State {
	fn reported_by(message: &Message) -> Option<Self> {
		match *message {
			Message::Host(HostEvent::Pointer {
				attachment,
				phase: PointerPhase::Move | PointerPhase::Hover,
				..
			}) => Some(Self::Pointer(attachment)),
			Message::Host(HostEvent::Scroll {
				attachment, node, ..
			}) => Some(Self::Scroll(attachment, node)),
			Message::Host(HostEvent::TextChanged {
				attachment, node, ..
			}) => Some(Self::Text(attachment, node)),
			Message::Host(HostEvent::SelectionChanged {
				attachment, node, ..
			}) => Some(Self::Selection(attachment, node)),
			Message::Host(HostEvent::Layout {
				attachment, node, ..
			}) => Some(Self::Layout(attachment, node)),
			Message::Host(HostEvent::LayoutInWindow {
				attachment, node, ..
			}) => Some(Self::LayoutInWindow(attachment, node)),
			Message::Host(HostEvent::TextLayout {
				attachment, node, ..
			}) => Some(Self::TextLayout(attachment, node)),
			Message::Host(HostEvent::SelectionLayout {
				attachment, node, ..
			}) => Some(Self::SelectionLayout(attachment, node)),
			Message::Host(HostEvent::CanvasSize {
				attachment, node, ..
			}) => Some(Self::CanvasSize(attachment, node)),
			Message::Host(HostEvent::Environment { attachment, .. }) => {
				Some(Self::Environment(attachment))
			}
			Message::Host(HostEvent::ValueChanged {
				attachment, value, ..
			}) => Some(Self::Value(attachment, value)),
			Message::Host(_) | Message::HostBatch(_) | Message::Task(_) | Message::HostGone => None,
		}
	}
}

#[cfg(test)]
mod tests {
	use gpui_android_wire::BatchSeq;

	use super::*;
	use crate::Bounds;

	#[test]
	fn only_a_move_of_the_same_hosts_pointer_replaces_the_one_before_it() {
		let (sender, mut queue) = event_queue();
		let moved = |attachment, x| HostEvent::Pointer {
			attachment: AttachmentId(attachment),
			seq: BatchSeq(1),
			node: None,
			phase: PointerPhase::Move,
			under: Vec::new(),
			x,
			y: 0.,
		};
		for (attachment, x) in [(1, 1.), (1, 2.), (2, 3.), (1, 4.)] {
			sender.send(moved(attachment, x)).unwrap();
		}
		for expected in [moved(1, 2.), moved(2, 3.), moved(1, 4.)] {
			let Message::Host(event) = queue.recv() else {
				panic!("the host sent only events");
			};
			assert_eq!(event, expected);
		}
	}

	#[test]
	fn a_place_in_the_window_and_a_frame_of_one_node_do_not_replace_each_other() {
		let (sender, mut queue) = event_queue();
		let frame = |x| HostEvent::Layout {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: NodeId(1),
			x,
			y: 0.,
			width: 10.,
			height: 10.,
		};
		let place = |x| HostEvent::LayoutInWindow {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: NodeId(1),
			x,
			y: 0.,
			width: 10.,
			height: 10.,
		};
		for event in [frame(1.), place(2.), place(3.), frame(4.)] {
			sender.send(event).unwrap();
		}
		for expected in [frame(1.), place(3.), frame(4.)] {
			let Message::Host(event) = queue.recv() else {
				panic!("the host sent only events");
			};
			assert_eq!(event, expected);
		}
	}

	#[test]
	fn a_runtime_waits_for_the_latest_report_until_its_deadline_and_until_the_host_is_gone() {
		let (sender, mut queue) = event_queue();
		let moved = |x| HostEvent::Pointer {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: None,
			phase: PointerPhase::Move,
			under: Vec::new(),
			x,
			y: 0.,
		};
		assert!(matches!(
			queue.recv_event(Some(Instant::now())),
			Received::TimedOut
		));

		for x in [1., 2.] {
			sender.send(moved(x)).unwrap();
		}
		let Received::Event(event) = queue.recv_event(Some(Instant::now())) else {
			panic!("an event waits");
		};
		assert_eq!(event, moved(2.));

		drop(sender);
		assert!(matches!(queue.recv_event(None), Received::HostGone));
	}

	#[test]
	fn list_range_row_released_and_list_scroll_coalesce_into_one_ordered_burst() {
		let (sender, mut queue) = event_queue();
		let range = |start, end| HostEvent::ListRange {
			attachment: AttachmentId(1),
			node: NodeId(1),
			version: 1,
			start,
			end,
		};
		let released = |row| HostEvent::RowReleased {
			attachment: AttachmentId(1),
			node: NodeId(1),
			row: NodeId(row),
		};
		let scroll = |first, end| HostEvent::ListScroll {
			attachment: AttachmentId(1),
			node: NodeId(1),
			version: 1,
			first,
			end,
			offset: 0.,
			at_start: false,
			at_end: None,
			following: false,
			bounds: Bounds::default(),
			rows: Vec::new(),
		};
		let applied = HostEvent::Applied {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
		};

		for event in [
			released(2),
			range(1, 11),
			released(3),
			scroll(1, 6),
			released(2),
			range(2, 12),
			scroll(2, 7),
			applied.clone(),
			range(3, 13),
		] {
			sender.send(event).unwrap();
		}

		let Message::HostBatch(burst) = queue.recv() else {
			panic!("expected a coalesced list burst");
		};
		assert_eq!(burst, [
			range(2, 12),
			released(2),
			released(3),
			scroll(2, 7)
		]);

		let Message::Host(barrier) = queue.recv() else {
			panic!("expected Applied barrier");
		};
		assert_eq!(barrier, applied);

		let Message::Host(after) = queue.recv() else {
			panic!("expected single ListRange after barrier");
		};
		assert_eq!(after, range(3, 13));
	}

	#[test]
	fn recv_event_unpacks_coalesced_list_bursts_one_event_at_a_time() {
		let (sender, mut queue) = event_queue();
		let range_1 = HostEvent::ListRange {
			attachment: AttachmentId(1),
			node: NodeId(1),
			version: 1,
			start: 1,
			end: 10,
		};
		let released = HostEvent::RowReleased {
			attachment: AttachmentId(1),
			node: NodeId(1),
			row: NodeId(2),
		};
		let range_2 = HostEvent::ListRange {
			attachment: AttachmentId(1),
			node: NodeId(1),
			version: 1,
			start: 2,
			end: 11,
		};
		for event in [range_1, released.clone(), range_2.clone()] {
			sender.send(event).unwrap();
		}

		let Received::Event(first) = queue.recv_event(None) else {
			panic!("expected first coalesced event");
		};
		assert_eq!(first, range_2);
		let Received::Event(second) = queue.recv_event(None) else {
			panic!("expected second coalesced event");
		};
		assert_eq!(second, released);
	}

	#[test]
	fn a_scroll_of_one_node_does_not_replace_a_scroll_of_another() {
		let (sender, mut queue) = event_queue();
		let scroll = |node, y| HostEvent::Scroll {
			attachment: AttachmentId(1),
			node: NodeId(node),
			x: 0.,
			y,
		};
		for event in [scroll(2, 1.), scroll(2, 2.), scroll(3, 7.), scroll(2, 3.)] {
			sender.send(event).unwrap();
		}
		for expected in [scroll(2, 2.), scroll(3, 7.), scroll(2, 3.)] {
			let Message::Host(event) = queue.recv() else {
				panic!("the host sent only scroll events");
			};
			assert_eq!(event, expected);
		}
	}
}
