use std::cell::RefCell;

use crate::android::{EventQueue, Host};

thread_local! {
	// GPUI's `Application::new()` takes no arguments, so the host cannot be passed to it.
	static CONNECTION: RefCell<Option<Connection>> = const { RefCell::new(None) };
}

/// What [`connect`] leaves on the thread that it makes an app thread: the host that shows the app,
/// and the queue of the host's events.
pub struct Connection {
	pub host: Box<dyn Host>,
	pub queue: EventQueue,
}

/// Makes the calling thread the app thread of `host`: the next [`Application`] created on it
/// sends its batches to `host` and takes its events from `queue`, which [`event_queue`] makes.
///
/// [`Application::run`] returns when the queue's sender is dropped. Connecting again before an
/// `Application` is created drops the host connected before.
///
/// [`Application`]: crate::Application
/// [`Application::run`]: crate::Application::run
/// [`event_queue`]: crate::android::event_queue
///
/// # Examples
///
/// ```
/// use std::sync::mpsc::{self, Sender};
/// use std::thread;
///
/// use gpui::android::{self, AttachmentId, BatchSeq, Environment, Host, HostEvent};
/// use gpui::prelude::*;
/// use gpui::{Application, Window, WindowOptions, div};
///
/// struct Hello;
///
/// impl Render for Hello {
/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
/// 		div().child("hello")
/// 	}
/// }
///
/// struct Batches(Sender<Vec<u8>>);
///
/// impl Host for Batches {
/// 	fn submit(&mut self, batch: Vec<u8>) {
/// 		self.0.send(batch).expect("the test outlives the app");
/// 	}
/// }
///
/// let (batch_sender, batches) = mpsc::channel();
/// let (event_sender, queue) = android::event_queue();
/// let app_thread = thread::spawn(move || {
/// 	android::connect(Batches(batch_sender), queue);
/// 	Application::new().run(|cx| {
/// 		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello))
/// 			.expect("the app has no window yet");
/// 	});
/// });
///
/// let attachment = AttachmentId(1);
/// event_sender.send(HostEvent::Attached {
/// 	attachment,
/// 	window: None,
/// 	environment: Environment::default(),
/// })?;
/// let _whole_screen = batches.recv()?;
/// event_sender.send(HostEvent::Applied {
/// 	attachment,
/// 	seq: BatchSeq(1),
/// })?;
///
/// drop(event_sender);
/// app_thread.join().expect("the app does not panic");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn connect(host: impl Host + 'static, queue: EventQueue) {
	let connection = Connection {
		host: Box::new(host),
		queue,
	};
	CONNECTION.with_borrow_mut(|slot| *slot = Some(connection));
}

/// Takes what [`connect`] left on this thread, for a runtime that runs the app other than in an
/// [`Application`] here, such as the host of a WebAssembly guest: it hands the host the app's batches
/// and requests, and takes the host's events with [`EventQueue::recv_event`]. Returns `None` if
/// nothing is connected to the thread, or an `Application` took the connection.
///
/// [`Application`]: crate::Application
#[must_use]
pub fn take_connection() -> Option<Connection> {
	CONNECTION.take()
}
