#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::{self, Receiver, Sender};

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
		next: None,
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
	/// were sent, each in a turn of its own. It skips a report of something whose latest state is
	/// all the app needs, such as where the pointer is or how far a node is scrolled, that is
	/// followed at once by another report of the same thing.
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
	/// The message that was taken to see whether it replaces the one before it.
	next: Option<Message>,
}

impl EventQueue {
	/// Waits for the next message. A guest built for `wasm32` has one thread, which never waits.
	#[cfg(not(target_arch = "wasm32"))]
	pub(crate) fn recv(&mut self) -> Message {
		let message = self.next.take().unwrap_or_else(|| {
			self.messages
				.recv()
				.expect("the queue holds a sender of its own, so it is never disconnected")
		});
		self.latest(message)
	}

	/// Waits for the host's next event until `deadline`, or for as long as it takes if that is
	/// `None`, for a runtime that took the queue with
	/// [`take_connection`](crate::android::take_connection). Events are skipped as
	/// [`EventSender::send`] says.
	#[cfg(not(target_arch = "wasm32"))]
	pub fn recv_event(&mut self, deadline: Option<Instant>) -> Received {
		let message = match deadline {
			None => self.recv(),
			Some(deadline) => {
				let message = match self.next.take() {
					Some(message) => message,
					None => match self
						.messages
						.recv_timeout(deadline.saturating_duration_since(Instant::now()))
					{
						Ok(message) => message,
						Err(RecvTimeoutError::Timeout) => return Received::TimedOut,
						Err(RecvTimeoutError::Disconnected) => {
							unreachable!(
								"the queue holds a sender of its own, so it is never disconnected"
							)
						}
					},
				};
				self.latest(message)
			}
		};
		match message {
			Message::Host(event) => Received::Event(event),
			Message::HostGone => Received::HostGone,
			Message::Task(_) => {
				unreachable!("only an app's engine makes the executor whose tasks the queue brings")
			}
		}
	}

	/// The next message, if one is waiting.
	pub(crate) fn try_recv(&mut self) -> Option<Message> {
		let message = self.next.take().or_else(|| self.messages.try_recv().ok())?;
		Some(self.latest(message))
	}

	/// `message`, unless it reports a [`State`] that other reports of the same state follow at
	/// once: then the last of them. An app that is behind is told where the pointer or a
	/// scrolled node is, which rows of a list are wanted, what a text input has and what of it is
	/// selected, the frame a node is laid out in, the size a canvas is laid out at, the host's
	/// environment and where a driven value is, and not each place, row, text, selection, frame,
	/// size, environment or number that has been.
	/// No other message is ever skipped.
	fn latest(&mut self, mut message: Message) -> Message {
		while let Some(state) = State::reported_by(&message) {
			match self.messages.try_recv() {
				Ok(next) if State::reported_by(&next) == Some(state) => message = next,
				Ok(next) => {
					self.next = Some(next);
					break;
				}
				Err(_) => break,
			}
		}
		message
	}

	/// An executor whose tasks are run by the thread that takes this queue's messages.
	pub(crate) fn executor(&self) -> ForegroundExecutor {
		let sender = self.sender.clone();
		ForegroundExecutor::new(move |runnable| send_task(&sender, Message::Task(runnable)))
	}
}

/// Something of the host's whose latest value is all the app needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
	/// Where the pointer is while it is down, or while it hovers.
	Pointer(AttachmentId),
	/// How far a node is scrolled.
	Scroll(AttachmentId, NodeId),
	/// Which rows of a list the host wants.
	ListRange(AttachmentId, NodeId),
	/// Where a list is scrolled to.
	ListScroll(AttachmentId, NodeId),
	/// The text of a text input.
	Text(AttachmentId, NodeId),
	/// What is selected of the text of a text input that the user does not change.
	Selection(AttachmentId, NodeId),
	/// The frame a node is laid out in.
	Layout(AttachmentId, NodeId),
	/// Where a node is in its window.
	LayoutInWindow(AttachmentId, NodeId),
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
			Message::Host(HostEvent::ListRange {
				attachment, node, ..
			}) => Some(Self::ListRange(attachment, node)),
			Message::Host(HostEvent::ListScroll {
				attachment, node, ..
			}) => Some(Self::ListScroll(attachment, node)),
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
			Message::Host(HostEvent::CanvasSize {
				attachment, node, ..
			}) => Some(Self::CanvasSize(attachment, node)),
			Message::Host(HostEvent::Environment { attachment, .. }) => {
				Some(Self::Environment(attachment))
			}
			Message::Host(HostEvent::ValueChanged {
				attachment, value, ..
			}) => Some(Self::Value(attachment, value)),
			Message::Host(_) | Message::Task(_) | Message::HostGone => None,
		}
	}
}

#[cfg(test)]
mod tests {
	use gpui_android_wire::BatchSeq;

	use super::*;

	#[test]
	fn only_a_move_of_the_same_hosts_pointer_replaces_the_one_before_it() {
		let (sender, mut queue) = event_queue();
		let moved = |attachment, x| HostEvent::Pointer {
			attachment: AttachmentId(attachment),
			seq: BatchSeq(1),
			node: None,
			phase: PointerPhase::Move,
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
}
