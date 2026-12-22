// `BackgroundExecutor`, `ForegroundExecutor`, `Task` and `TaskExt` have the names, signatures and
// doc comments of gpui 0.3.0's, from `src/executor.rs`. How a task reaches the app thread, the
// thread pool and the timers are written for this engine.

use std::collections::BTreeMap;
use std::fmt::{self, Debug, Display, Formatter};
use std::marker::PhantomData;
use std::mem;
use std::panic::Location;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::task::{Context, Poll};
use std::time::Duration;

use async_task::Runnable;

use crate::App;
use crate::android::Instant;

/// A pointer to the executor that is currently running,
/// for spawning background tasks.
///
/// The executor is a pool with up to one thread for each core the process may use, or a single
/// thread if their number is unknown, and one more thread that keeps the timers. Threads are
/// started lazily when tasks or timers are first submitted. An app has one pool. Its threads end
/// once the app, every clone of this pointer and every task and timer of the executor are gone.
///
/// Built for `wasm32`, which has one thread, the executor has none of its own: the guest's host
/// runs its tasks on the app's thread, between the app's turns, and its timers once they are due.
/// See [`android::wasm`](crate::android::wasm).
#[derive(Clone, Debug)]
pub struct BackgroundExecutor {
	/// To the pool's threads: the tasks that can make progress.
	ready: Sender<Runnable>,
	/// To the timer thread.
	started_timers: Sender<Timer>,
	/// Lazily starts the worker pool and timer thread on first use.
	#[cfg(not(target_arch = "wasm32"))]
	pool: Option<Arc<threads::Pool>>,
}

struct Timer {
	due: Instant,
	/// Finishes the timer's task when it is run.
	runnable: Runnable,
}

impl BackgroundExecutor {
	pub(crate) fn new() -> Self {
		let (ready, tasks) = mpsc::channel();
		let (started_timers, timers) = mpsc::channel();
		#[cfg(not(target_arch = "wasm32"))]
		let pool = Some(Arc::new(threads::Pool::new(tasks, timers)));
		#[cfg(target_arch = "wasm32")]
		host_driven::start(tasks, timers);
		Self {
			ready,
			started_timers,
			#[cfg(not(target_arch = "wasm32"))]
			pool,
		}
	}

	/// Enqueues the given future to be run to completion on a background thread.
	///
	/// # Panics
	///
	/// Panics if every thread of the pool has ended. A thread ends when a task panics on it, in a
	/// process that a panic does not abort.
	pub fn spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
	where
		R: Send + 'static,
	{
		let ready = self.ready.clone();
		#[cfg(not(target_arch = "wasm32"))]
		let pool = self.pool.as_ref().map(Arc::clone);
		let (runnable, task) = async_task::spawn(future, move |runnable| {
			#[cfg(not(target_arch = "wasm32"))]
			if let Some(pool) = &pool {
				pool.on_task_scheduled();
			}
			ready
				.send(runnable)
				.expect("a thread of the pool is left, as no task has panicked on every one");
		});
		runnable.schedule();
		Task(TaskState::Spawned(task))
	}

	/// Returns a task that will complete after the given duration.
	/// Depending on other concurrent tasks the elapsed duration may be longer
	/// than requested.
	///
	/// The task can be awaited on either executor, and on any other.
	///
	/// # Panics
	///
	/// Panics if the time that is `duration` from now is later than an [`Instant`] can hold, or
	/// if a panic that did not abort the process has ended the timer thread.
	///
	/// [`Instant`]: std::time::Instant
	pub fn timer(&self, duration: Duration) -> Task<()> {
		if duration.is_zero() {
			return Task::ready(());
		}
		let due = Instant::now()
			.checked_add(duration)
			.expect("a timer is due at a time that an `Instant` can hold");
		#[cfg(not(target_arch = "wasm32"))]
		if let Some(pool) = &self.pool {
			pool.ensure_timer_started();
		}
		let started_timers = self.started_timers.clone();
		let (runnable, task) = async_task::spawn(async {}, move |runnable| {
			started_timers.send(Timer { due, runnable }).expect(
				"the timer thread runs until every sender is gone, as nothing panics on it",
			);
		});
		runnable.schedule();
		Task(TaskState::Spawned(task))
	}
}

/// The timers that wait, in the order they are due.
#[derive(Default)]
struct Timers {
	// Keyed by when the timer is due, and then by how many were started before it, which tells
	// two timers of the same instant apart.
	waiting: BTreeMap<(Instant, u64), Runnable>,
	started: u64,
}

impl Timers {
	fn start(&mut self, Timer { due, runnable }: Timer) {
		self.waiting.insert((due, self.started), runnable);
		self.started += 1;
	}

	/// Takes out the first timer, if it is due at `now`.
	fn take_due(&mut self, now: Instant) -> Option<Runnable> {
		let first = self.waiting.first_entry()?;
		(first.key().0 <= now).then(|| first.remove())
	}

	/// When the first timer is due, if one waits.
	fn first_due(&self) -> Option<Instant> {
		self.waiting.first_key_value().map(|(&(due, _), _)| due)
	}
}

/// The threads of the pool, and the timer thread.
#[cfg(not(target_arch = "wasm32"))]
mod threads {
	use std::num::NonZero;
	use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
	use std::sync::mpsc::{Receiver, RecvTimeoutError};
	use std::sync::{Arc, Weak};
	use std::thread;
	use std::time::Instant;

	use async_task::Runnable;
	use parking_lot::Mutex;

	use super::{Timer, Timers};

	#[derive(Debug)]
	pub(super) struct Pool {
		workers: Mutex<Workers>,
		spawned_workers: AtomicUsize,
		max_workers: AtomicUsize,
		active_tasks: Arc<AtomicUsize>,
		timers: Mutex<Option<Receiver<Timer>>>,
		timer_started: AtomicBool,
	}

	#[derive(Debug)]
	struct Workers {
		idle: Option<Receiver<Runnable>>,
		/// Weak so that if every worker panics and exits, the receiver drops and `spawn` panics
		/// instead of queuing into an abandoned channel.
		running: Weak<Mutex<Receiver<Runnable>>>,
		spawned: usize,
		max: usize,
	}

	impl Pool {
		pub(super) fn new(tasks: Receiver<Runnable>, timers: Receiver<Timer>) -> Self {
			Self {
				workers: Mutex::new(Workers {
					idle: Some(tasks),
					running: Weak::new(),
					spawned: 0,
					max: 0,
				}),
				spawned_workers: AtomicUsize::new(0),
				max_workers: AtomicUsize::new(usize::MAX),
				active_tasks: Arc::new(AtomicUsize::new(0)),
				timers: Mutex::new(Some(timers)),
				timer_started: AtomicBool::new(false),
			}
		}

		pub(super) fn on_task_scheduled(&self) {
			let needed = self.active_tasks.fetch_add(1, Ordering::AcqRel) + 1;
			let spawned = self.spawned_workers.load(Ordering::Acquire);
			if needed > spawned && spawned < self.max_workers.load(Ordering::Relaxed) {
				self.spawn_workers(needed);
			}
		}

		fn spawn_workers(&self, needed: usize) {
			let (tasks, to_spawn) = {
				let mut workers = self.workers.lock();
				if let Some(rx) = workers.idle.take() {
					let max = thread::available_parallelism().map_or(1, NonZero::get);
					workers.max = max;
					self.max_workers.store(max, Ordering::Relaxed);
					let tasks = Arc::new(Mutex::new(rx));
					workers.running = Arc::downgrade(&tasks);
					let count = needed.min(max);
					workers.spawned = count;
					self.spawned_workers.store(count, Ordering::Release);
					(tasks, count)
				} else {
					let target = needed.min(workers.max);
					let count = target.saturating_sub(workers.spawned);
					if count == 0 {
						return;
					}
					let Some(tasks) = workers.running.upgrade() else {
						return;
					};
					workers.spawned = target;
					self.spawned_workers.store(target, Ordering::Release);
					(tasks, count)
				}
			};
			for _ in 0..to_spawn {
				let tasks = Arc::clone(&tasks);
				let active = Arc::clone(&self.active_tasks);
				start_thread("gpui-background", move || run_tasks(&tasks, &active));
			}
		}

		pub(super) fn ensure_timer_started(&self) {
			if self.timer_started.load(Ordering::Acquire) {
				return;
			}
			let started = self.timers.lock().take();
			if let Some(started) = started {
				self.timer_started.store(true, Ordering::Release);
				start_thread("gpui-timers", move || run_timers(&started));
			}
		}

		#[cfg(test)]
		pub(super) fn spawned_workers(&self) -> usize {
			self.spawned_workers.load(Ordering::Acquire)
		}

		#[cfg(test)]
		pub(super) fn timer_started(&self) -> bool {
			self.timer_started.load(Ordering::Acquire)
		}
	}

	struct ActiveGuard<'a>(&'a AtomicUsize);

	impl Drop for ActiveGuard<'_> {
		fn drop(&mut self) {
			self.0.fetch_sub(1, Ordering::AcqRel);
		}
	}

	fn start_thread(name: &str, run: impl FnOnce() + Send + 'static) {
		thread::Builder::new()
			.name(name.to_owned())
			.spawn(run)
			.expect("the process can start the threads of an executor");
	}

	/// Resets a worker's nice value to `ANDROID_PRIORITY_DEFAULT` (0) so threads lazily spawned
	/// from `gpui-app` do not inherit `ANDROID_PRIORITY_DISPLAY` (-4).
	#[cfg(target_os = "android")]
	fn reset_thread_priority() {
		// SAFETY: On Linux/Android, `setpriority(PRIO_PROCESS, 0, 0)` sets only the calling
		// thread's nice value and dereferences no pointers.
		unsafe {
			libc::setpriority(libc::PRIO_PROCESS, 0, 0);
		}
	}

	/// Runs the tasks that are ready, one at a time, until every sender of `ready` is gone.
	fn run_tasks(ready: &Mutex<Receiver<Runnable>>, active: &AtomicUsize) {
		#[cfg(target_os = "android")]
		reset_thread_priority();
		loop {
			// The lock is released before the task runs, so that another thread of the pool takes
			// the next one meanwhile.
			let next = ready.lock().recv();
			let Ok(task) = next else {
				return;
			};
			let _guard = ActiveGuard(active);
			task.run();
		}
	}

	/// Runs each timer of `started` when it is due, until every sender of `started` is gone.
	fn run_timers(started: &Receiver<Timer>) {
		#[cfg(target_os = "android")]
		reset_thread_priority();
		let mut timers = Timers::default();
		loop {
			let now = Instant::now();
			while let Some(due) = timers.take_due(now) {
				due.run();
			}
			let next = match timers.first_due() {
				Some(due) => started.recv_timeout(due.duration_since(now)),
				None => started.recv().map_err(RecvTimeoutError::from),
			};
			match next {
				Ok(timer) => timers.start(timer),
				Err(RecvTimeoutError::Timeout) => {}
				// A timer that waits holds a sender, so none does.
				Err(RecvTimeoutError::Disconnected) => return,
			}
		}
	}
}

/// What runs the tasks and the timers of an app built for `wasm32`: the guest's host, through
/// [`run_background`].
#[cfg(any(target_arch = "wasm32", test))]
mod host_driven {
	use std::cell::RefCell;
	use std::sync::mpsc::Receiver;

	use async_task::Runnable;

	use super::{Timer, Timers};
	use crate::android::Instant;

	thread_local! {
		// `wasm32` has one thread, which makes the app's executor and runs it.
		static WORKERS: RefCell<Option<Workers>> = const { RefCell::new(None) };
	}

	struct Workers {
		tasks: Receiver<Runnable>,
		started: Receiver<Timer>,
		timers: Timers,
	}

	impl Workers {
		/// Takes the next task that is ready, or else the first timer, if it is due.
		fn next(&mut self) -> Option<Runnable> {
			for timer in self.started.try_iter() {
				self.timers.start(timer);
			}
			let ready = self.tasks.try_recv().ok();
			ready.or_else(|| self.timers.take_due(Instant::now()))
		}
	}

	/// Has [`run_background`] run `tasks`, and the timers of `started`.
	pub(super) fn start(tasks: Receiver<Runnable>, started: Receiver<Timer>) {
		WORKERS.set(Some(Workers {
			tasks,
			started,
			timers: Timers::default(),
		}));
	}

	/// Runs the background tasks that are ready and the timers that are due until none is, and
	/// returns when the first timer that waits is due.
	pub(crate) fn run_background() -> Option<Instant> {
		while let Some(next) = WORKERS.with_borrow_mut(|workers| workers.as_mut()?.next()) {
			next.run();
		}
		WORKERS.with_borrow(|workers| workers.as_ref()?.timers.first_due())
	}
}

#[cfg(target_arch = "wasm32")]
pub(crate) use host_driven::run_background;

/// A pointer to the executor that is currently running, for spawning tasks on the app thread.
///
/// This is intentionally `!Send` via the `not_send` marker field. This is because
/// `ForegroundExecutor::spawn` does not require `Send` but checks at runtime that the future is
/// only polled from the same thread it was spawned from. These checks would fail when spawning
/// foreground tasks from background threads.
#[derive(Clone)]
pub struct ForegroundExecutor {
	schedule: Arc<dyn Fn(Runnable) + Send + Sync>,
	not_send: PhantomData<Rc<()>>,
}

impl ForegroundExecutor {
	/// Creates an executor that gives each task to `schedule` whenever the task can make
	/// progress. `schedule` is called on whichever thread woke the task, and whoever it gives the
	/// task to runs it on the thread the executor is used on.
	pub(crate) fn new(schedule: impl Fn(Runnable) + Send + Sync + 'static) -> Self {
		Self {
			schedule: Arc::new(schedule),
			not_send: PhantomData,
		}
	}

	/// Enqueues the given Task to run on the app thread at some point in the future.
	pub fn spawn<R>(&self, future: impl Future<Output = R> + 'static) -> Task<R>
	where
		R: 'static,
	{
		let schedule = Arc::clone(&self.schedule);
		let (runnable, task) = async_task::spawn_local(future, move |runnable| schedule(runnable));
		runnable.schedule();
		Task(TaskState::Spawned(task))
	}
}

impl Debug for ForegroundExecutor {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ForegroundExecutor").finish_non_exhaustive()
	}
}

/// Puts `message`, which holds a task, on the queue of the thread that runs the task.
pub(crate) fn send_task<M>(queue: &Sender<M>, message: M) {
	if let Err(unsent) = queue.send(message) {
		// The thread that runs the task has dropped its queue. The task is leaked: its future
		// can be dropped only on that thread, and this can be any other.
		mem::forget(unsent);
	}
}

/// Task is a primitive that allows work to happen in the background.
///
/// It implements [`Future`] so you can `.await` on it.
///
/// If you drop a task it will be cancelled immediately. Calling [`Task::detach`] allows
/// the task to continue running, but with no way to return a value.
#[must_use]
#[derive(Debug)]
pub struct Task<T>(TaskState<T>);

#[derive(Debug)]
enum TaskState<T> {
	/// A task that is ready to return a value.
	Ready(Option<T>),

	/// A task that is currently running.
	Spawned(async_task::Task<T>),
}

impl<T> Task<T> {
	/// Creates a new task that will resolve with the value.
	pub fn ready(val: T) -> Self {
		Self(TaskState::Ready(Some(val)))
	}

	/// Detaching a task runs it to completion in the background.
	pub fn detach(self) {
		match self {
			Self(TaskState::Ready(_)) => {}
			Self(TaskState::Spawned(task)) => task.detach(),
		}
	}

	/// Whether the task has finished, so that awaiting it returns at once.
	pub fn is_ready(&self) -> bool {
		match &self.0 {
			TaskState::Ready(_) => true,
			TaskState::Spawned(task) => task.is_finished(),
		}
	}
}

/// Extension trait for `Task<Result<T, E>>` that adds `detach_and_log_err` with an `&App` context.
///
/// This trait is automatically implemented for all `Task<Result<T, E>>` types.
pub trait TaskExt<T, E> {
	/// Run the task to completion in the background and log any errors that occur.
	fn detach_and_log_err(self, cx: &App);

	/// Like [`Self::detach_and_log_err`], but uses `{:?}` formatting on failure so
	/// [`anyhow::Error`] values emit their full backtrace. Prefer `detach_and_log_err` unless a
	/// backtrace is wanted.
	fn detach_and_log_err_with_backtrace(self, cx: &App);
}

impl<T, E> TaskExt<T, E> for Task<Result<T, E>>
where
	T: 'static,
	E: 'static + Display + Debug,
{
	#[track_caller]
	fn detach_and_log_err(self, cx: &App) {
		let location = Location::caller();
		cx.foreground_executor()
			.spawn(async move {
				if let Err(error) = self.await {
					log::error!("{location}: {error:#}");
				}
			})
			.detach();
	}

	#[track_caller]
	fn detach_and_log_err_with_backtrace(self, cx: &App) {
		let location = Location::caller();
		cx.foreground_executor()
			.spawn(async move {
				if let Err(error) = self.await {
					log::error!("{location}: {error:?}");
				}
			})
			.detach();
	}
}

// The value of a ready task is only ever moved out, never pinned.
impl<T> Unpin for Task<T> {}

impl<T> Future for Task<T> {
	type Output = T;

	/// # Panics
	///
	/// Panics if the task is polled again after it returned its value.
	fn poll(self: Pin<&mut Self>, cx: &mut Context) -> Poll<Self::Output> {
		match &mut self.get_mut().0 {
			TaskState::Ready(val) => {
				Poll::Ready(val.take().expect("a task is not polled after it is ready"))
			}
			TaskState::Spawned(task) => Pin::new(task).poll(cx),
		}
	}
}

#[cfg(test)]
mod tests {
	use std::thread;

	use parking_lot::Mutex;

	use super::*;

	/// An executor whose tasks and timers [`host_driven::run_background`] runs on this thread, as
	/// the host of a guest does.
	fn host_driven() -> BackgroundExecutor {
		let (ready, tasks) = mpsc::channel();
		let (started_timers, timers) = mpsc::channel();
		host_driven::start(tasks, timers);
		BackgroundExecutor {
			ready,
			started_timers,
			#[cfg(not(target_arch = "wasm32"))]
			pool: None,
		}
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn background_and_timer_threads_start_lazily_on_first_use() {
		let executor = BackgroundExecutor::new();
		let pool = executor.pool.as_ref().expect("native executor has a pool");
		assert_eq!(pool.spawned_workers(), 0, "no worker spawns at startup");
		assert!(!pool.timer_started(), "no timer thread spawns at startup");

		let _zero = executor.timer(Duration::ZERO);
		assert!(
			!pool.timer_started(),
			"a zero-duration timer starts no thread"
		);

		let (done_tx, done_rx) = mpsc::channel();
		executor
			.spawn(async move {
				done_tx.send(()).expect("test waits for task");
			})
			.detach();
		done_rx
			.recv_timeout(Duration::from_secs(5))
			.expect("first task runs on a lazily spawned worker");
		assert_eq!(
			pool.spawned_workers(),
			1,
			"a single task starts only one worker"
		);
		assert!(
			!pool.timer_started(),
			"spawning a task does not start the timer thread"
		);

		let _timer = executor.timer(Duration::from_millis(1));
		assert!(
			pool.timer_started(),
			"a non-zero timer starts the timer thread"
		);
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn concurrent_background_tasks_scale_up_workers() {
		use std::num::NonZero;
		use std::sync::Barrier;

		if thread::available_parallelism().map_or(1, NonZero::get) < 2 {
			return;
		}
		let executor = BackgroundExecutor::new();
		let barrier = Arc::new(Barrier::new(2));
		let (tx, rx) = mpsc::channel();
		for _ in 0..2 {
			let barrier = Arc::clone(&barrier);
			let tx = tx.clone();
			executor
				.spawn(async move {
					barrier.wait();
					tx.send(()).expect("test collects both tasks");
				})
				.detach();
		}
		for _ in 0..2 {
			rx.recv_timeout(Duration::from_secs(5))
				.expect("both concurrent tasks proceed past the barrier");
		}
		let pool = executor.pool.as_ref().expect("native executor has a pool");
		assert!(pool.spawned_workers() >= 2);
	}

	#[test]
	fn a_host_driven_executor_runs_ready_tasks_and_due_timers_only_when_its_host_runs_it() {
		let executor = host_driven();
		let ran = Arc::new(Mutex::new(Vec::new()));
		let delay = Duration::from_millis(10);
		let started = Instant::now();
		executor
			.spawn({
				let executor = executor.clone();
				let ran = Arc::clone(&ran);
				async move {
					ran.lock().push("outer");
					executor
						.spawn(async move { ran.lock().push("inner") })
						.detach();
				}
			})
			.detach();
		executor
			.spawn({
				let timer = executor.timer(delay);
				let ran = Arc::clone(&ran);
				async move {
					timer.await;
					ran.lock().push("timer");
				}
			})
			.detach();
		assert!(
			ran.lock().is_empty(),
			"nothing runs before the host runs it"
		);

		let first_due = host_driven::run_background();

		assert_eq!(*ran.lock(), ["outer", "inner"]);
		assert!(
			first_due.is_some_and(|due| due >= started + delay),
			"the timer is due {delay:?} after it started, not at {first_due:?}"
		);

		thread::sleep(delay);

		assert_eq!(host_driven::run_background(), None);
		assert_eq!(*ran.lock(), ["outer", "inner", "timer"]);
	}
}
