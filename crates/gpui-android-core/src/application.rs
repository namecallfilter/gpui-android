// `Application`'s name and the signatures of `with_assets` and `run` are adapted from gpui 0.3.0,
// `src/app.rs`. The rest is written for this engine.

use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;
use std::time::Duration;

use crate::android::Engine;
use crate::android::connection::{self, Connection};
#[cfg(target_arch = "wasm32")]
use crate::android::wasm;
#[cfg(not(target_arch = "wasm32"))]
use crate::android::{EventQueue, Instant, Message};
use crate::{App, AssetSource};

/// How long deferred row deletions wait to piggyback on another batch before flushing on idle.
pub(crate) const DEFER_DELETE_DELAY: Duration = Duration::from_millis(50);

/// A reference to a GPUI application, typically constructed in the `main` function of your app.
/// You won't interact with this type much outside of initial configuration and startup.
pub struct Application {
	connection: Connection,
	asset_source: Arc<dyn AssetSource>,
}

impl Application {
	/// Builds an app for the host the calling thread is connected to.
	///
	/// # Panics
	///
	/// Panics if no host is connected to the thread, or another `Application` already took the
	/// connection. On Android the host calls the app's entry point on a connected thread.
	#[expect(
		clippy::new_without_default,
		reason = "it takes the thread's host connection, which no default value has"
	)]
	#[must_use]
	pub fn new() -> Self {
		let connection = connection::take_connection().expect(
			"`Application::new` needs a host connected to this thread, and takes the connection",
		);
		Self {
			connection,
			asset_source: Arc::new(()),
		}
	}

	/// Assigns the source of the app's assets, which [`App::asset_source`] then returns. An app
	/// that is given none has no assets.
	#[must_use]
	pub fn with_assets(mut self, asset_source: impl AssetSource) -> Self {
		self.asset_source = Arc::new(asset_source);
		self
	}

	/// Start the application. The provided callback will be called once the
	/// app is fully launched.
	///
	/// This runs the app's turns on the calling thread until the host is gone, which on Android
	/// is the life of the process. Built for `wasm32`, it returns once the app has launched, and
	/// the guest's host runs the app's turns from then on: see
	/// [`android::wasm`](crate::android::wasm).
	pub fn run<F>(self, on_finish_launching: F)
	where
		F: 'static + FnOnce(&mut App),
	{
		let Connection { host, queue } = self.connection;
		let mut engine = Engine::new(host, queue.executor(), self.asset_source);
		engine.turn(on_finish_launching);
		#[cfg(not(target_arch = "wasm32"))]
		run_until_host_gone(engine, queue);
		#[cfg(target_arch = "wasm32")]
		wasm::launched(engine, queue);
	}
}

/// Runs the turns of the app that `engine` runs, as `queue` brings its events and tasks, until the
/// host is gone.
#[cfg(not(target_arch = "wasm32"))]
fn run_until_host_gone(mut engine: Engine, mut queue: EventQueue) {
	let mut flush_at: Option<Instant> = None;
	loop {
		let message = if engine.has_pending_effects() {
			let Some(message) = queue.try_recv() else {
				engine.turn(|_| {});
				continue;
			};
			message
		} else if engine.has_deferred_deletes() {
			let deadline = *flush_at.get_or_insert_with(|| Instant::now() + DEFER_DELETE_DELAY);
			let Some(message) =
				queue.recv_timeout(deadline.saturating_duration_since(Instant::now()))
			else {
				flush_at = None;
				engine.flush_deferred_deletes();
				continue;
			};
			message
		} else {
			flush_at = None;
			queue.recv()
		};
		match message {
			Message::Host(event) => engine.handle(event),
			Message::HostBatch(events) => engine.handle_batch(events),
			Message::Task(task) => engine.run_task(task),
			Message::HostGone => break,
		}
	}
}

impl Debug for Application {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Application").finish_non_exhaustive()
	}
}
