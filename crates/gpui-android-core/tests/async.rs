//! A future spawned with `spawn` reaches the app through its `AsyncApp`, in the turns that poll
//! it. The background executor runs futures on threads of its own, and its timers wake the
//! futures of either executor.

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context as TaskContext, Waker};
use std::thread;
use std::time::{Duration, Instant};

use futures_channel::oneshot;
use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{BackgroundExecutor, Entity, EventEmitter, Global, Window, WindowOptions, div};

struct Counter {
	count: u32,
	renders: Rc<Cell<u32>>,
}

impl Render for Counter {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders.set(self.renders.get() + 1);
		div().child(self.count.to_string())
	}
}

/// Shows a counter, which is a view of its own.
struct Frame {
	counter: Entity<Counter>,
	renders: Rc<Cell<u32>>,
}

impl Render for Frame {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders.set(self.renders.get() + 1);
		div().child(self.counter.clone())
	}
}

struct Emitter;

struct Changed(u32);

impl EventEmitter<Changed> for Emitter {}

#[derive(Default)]
struct Volume(u32);

impl Global for Volume {}

#[derive(Default)]
struct Muted(bool);

impl Global for Muted {}

fn background_executor(app: &mut TestApp) -> BackgroundExecutor {
	app.update(|cx| cx.background_executor().clone())
}

#[test]
fn a_spawned_future_reaches_the_app_after_it_has_waited() {
	let mut app = TestApp::new();
	let (sender, receiver) = oneshot::channel::<u32>();
	let kept = app.update(|cx| cx.new(|_| 1_u32));

	let task = app.update(|cx| {
		cx.spawn(async move |cx| {
			let sent = receiver.await.expect("the test sends a value");
			let made = cx.new(|_| sent);
			let sum = made.read_with(cx, |made, _| *made) + kept.read_with(cx, |kept, _| *kept);
			kept.update(cx, |kept, _| *kept = sum);
			let doubled = cx.spawn(async move |cx| cx.update(|cx| *kept.read(cx) * 2));
			doubled.await
		})
	});
	sender.send(2).expect("the future is waiting");

	assert_eq!(app.block_on(task), 6);
}

#[test]
fn what_a_future_changes_is_flushed_and_rendered_when_its_turn_ends() {
	let mut app = TestApp::new();
	let renders = Rc::new(Cell::new(0));
	let observed = Rc::new(Cell::new(0));
	let counter = app.update(|cx| {
		let counter = cx.new(|_| Counter {
			count: 0,
			renders: Rc::clone(&renders),
		});
		let root = counter.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		let observed = Rc::clone(&observed);
		cx.observe(&counter, move |_, _| observed.set(observed.get() + 1))
			.detach();
		counter
	});
	let renders_before = renders.get();
	let (sender, woken) = oneshot::channel::<()>();

	let task = app.update(|cx| {
		let renders = Rc::clone(&renders);
		let observed = Rc::clone(&observed);
		cx.spawn(async move |cx| {
			woken.await.expect("the test wakes the future");
			for _ in 0..2 {
				counter.update(cx, |counter, cx| {
					counter.count += 1;
					cx.notify();
				});
			}
			(observed.get(), renders.get())
		})
	});
	sender.send(()).expect("the future is waiting");
	let in_the_turn = app.block_on(task);

	assert_eq!(
		in_the_turn,
		(0, renders_before),
		"an update made by a future neither runs the observers nor renders by itself"
	);
	assert_eq!(
		(observed.get(), renders.get()),
		(1, renders_before + 1),
		"the turn that polled the future ends as every turn does, with one flush and one render"
	);
}

#[test]
#[should_panic(expected = "app was released before async operation completed")]
fn an_async_app_that_outlives_the_app_panics() {
	let mut app = TestApp::new();
	let cx = app.update(|cx| cx.to_async());
	drop(app);

	cx.update(|_| ());
}

#[test]
fn a_weak_handle_returns_an_error_through_an_async_app_that_outlives_the_app() {
	let mut app = TestApp::new();
	let (mut cx, entity) = app.update(|cx| (cx.to_async(), cx.new(|_| 1_u32)));
	let weak = entity.downgrade();
	drop(app);

	let updated = weak.update(&mut cx, |_, _| ());
	let read = weak.read_with(&cx, |_, _| ());
	assert_eq!((updated.is_err(), read.is_err()), (true, true));
}

#[test]
#[should_panic(expected = "an `AsyncApp` cannot reach the app from inside a callback")]
fn an_update_inside_an_update_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		cx.spawn(async move |cx| {
			let clone = cx.clone();
			cx.update(|_| clone.update(|_| ()));
		})
		.detach();
	});
}

#[test]
#[should_panic(expected = "an `AsyncApp` cannot reach the app from inside a callback")]
fn a_read_through_an_async_app_inside_a_callback_that_has_the_app_panics() {
	let mut app = TestApp::new();

	app.update(|cx| {
		let entity = cx.new(|_| 1_u32);
		let async_cx = cx.to_async();
		entity.read_with(&async_cx, |count, _| *count);
	});
}

#[test]
fn a_future_reads_a_global_as_the_app_has_it() {
	let mut app = TestApp::new();
	app.update(|cx| cx.set_global(Volume(3)));

	let task = app.update(|cx| {
		cx.spawn(async move |cx| {
			(
				cx.has_global::<Volume>(),
				cx.has_global::<Muted>(),
				cx.read_global(|volume: &Volume, cx| (volume.0, cx.has_global::<Muted>())),
				cx.try_read_global(|volume: &Volume, _| volume.0),
				cx.try_read_global(|muted: &Muted, _| muted.0),
			)
		})
	});

	assert_eq!(
		app.block_on(task),
		(true, false, (3, false), Some(3), None),
		"whether each global is assigned, the one that is as it is read with the app at hand, \
		 and what a read that can find none returns for each"
	);
}

#[test]
fn a_global_is_read_through_an_async_app_inside_a_read() {
	let mut app = TestApp::new();
	let cx = app.update(|cx| {
		cx.set_global(Volume(3));
		cx.to_async()
	});

	let inner = cx.clone();
	let read = cx.read_global(|volume: &Volume, _| {
		let again = inner.try_read_global(|volume: &Volume, _| volume.0);
		(volume.0, again, inner.has_global::<Muted>())
	});

	assert_eq!(read, (3, Some(3), false));
}

#[test]
#[should_panic(expected = "no state of type")]
fn reading_a_global_that_was_never_set_through_an_async_app_panics() {
	let mut app = TestApp::new();
	let cx = app.update(|cx| cx.to_async());

	cx.read_global(|volume: &Volume, _| volume.0);
}

#[test]
fn a_future_updates_a_global_and_its_observers_are_told_when_the_turn_ends() {
	let mut app = TestApp::new();
	let observed = Rc::new(Cell::new(0));
	app.update(|cx| {
		cx.set_global(Volume(1));
		let observed = Rc::clone(&observed);
		cx.observe_global::<Volume>(move |_| observed.set(observed.get() + 1))
			.detach();
	});

	let task = app.update(|cx| {
		let observed = Rc::clone(&observed);
		cx.spawn(async move |cx| {
			let returned = cx.update_global(|volume: &mut Volume, cx| {
				volume.0 += 1;
				(volume.0, cx.has_global::<Volume>())
			});
			let read = cx.read_global(|volume: &Volume, _| volume.0);
			(returned, read, observed.get())
		})
	});
	let in_the_turn = app.block_on(task);

	assert_eq!(
		in_the_turn,
		((2, false), 2, 0),
		"the update is given the global, which is out of the app meanwhile, the global is read \
		 as the update left it, and the update does not run the observers by itself"
	);
	assert_eq!(
		observed.get(),
		1,
		"the turn that polled the future tells the observers of the global once"
	);
}

#[test]
fn reading_a_default_global_through_an_async_app_assigns_the_default_only_to_one_with_no_value() {
	let mut app = TestApp::new();
	let observed = Rc::new(Cell::new(0));
	app.update(|cx| {
		cx.set_global(Volume(3));
		let observed = Rc::clone(&observed);
		cx.observe_global::<Volume>(move |_| observed.set(observed.get() + 1))
			.detach();
	});

	let task = app.update(|cx| {
		cx.spawn(async move |cx| {
			(
				cx.read_default_global(|volume: &Volume, _| volume.0),
				cx.read_default_global(|muted: &Muted, cx| (muted.0, cx.has_global::<Muted>())),
			)
		})
	});

	assert_eq!(
		app.block_on(task),
		(3, (false, true)),
		"the global that was set keeps its value, and the other is read as its default, which \
		 the app then has"
	);
	assert_eq!(
		observed.get(),
		1,
		"the observers of a global that is read with a default are told, as GPUI tells them"
	);
}

#[test]
fn a_subscription_made_through_an_async_app_is_told_of_events_until_it_is_dropped() {
	let mut app = TestApp::new();
	let heard = Rc::new(RefCell::new(Vec::new()));
	let emitter = app.update(|cx| cx.new(|_| Emitter));

	let task = app.update(|cx| {
		let emitter = emitter.clone();
		let heard = Rc::clone(&heard);
		cx.spawn(async move |cx| {
			let subscription = cx.subscribe(&emitter, move |_, changed: &Changed, _| {
				heard.borrow_mut().push(changed.0);
			});
			emitter.update(cx, |_, cx| cx.emit(Changed(1)));
			subscription
		})
	});
	let subscription = app.block_on(task);
	app.update(|cx| emitter.update(cx, |_, cx| cx.emit(Changed(2))));
	drop(subscription);
	app.update(|cx| emitter.update(cx, |_, cx| cx.emit(Changed(3))));

	assert_eq!(
		*heard.borrow(),
		[1, 2],
		"the events emitted from when the future subscribed until its subscription was dropped"
	);
}

#[test]
fn the_callback_of_on_drop_updates_its_entity_when_the_future_that_holds_it_is_cancelled() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| 1_u32));
	let (_sender, never_sent) = oneshot::channel::<()>();

	let task = app.update(|cx| {
		let entity = entity.downgrade();
		cx.spawn(async move |cx| {
			let _on_drop = cx.on_drop(&entity, |count, _| *count += 1);
			never_sent.await
		})
	});
	let while_held = app.update(|cx| *entity.read(cx));
	drop(task);
	app.run_until_parked();

	assert_eq!(
		(while_held, app.update(|cx| *entity.read(cx))),
		(1, 2),
		"the entity while the future waited, and once the future was dropped"
	);
}

#[test]
fn an_on_drop_that_is_aborted_runs_nothing() {
	let mut app = TestApp::new();
	let (cx, entity) = app.update(|cx| (cx.to_async(), cx.new(|_| 1_u32)));

	cx.on_drop(&entity.downgrade(), |count, _| *count += 1)
		.abort();

	assert_eq!(app.update(|cx| *entity.read(cx)), 1);
}

#[test]
fn the_callback_of_on_drop_is_not_run_once_its_entity_is_released_or_the_app_is_gone() {
	let mut app = TestApp::new();
	let ran = Rc::new(RefCell::new(Vec::new()));
	let (cx, released, kept) =
		app.update(|cx| (cx.to_async(), cx.new(|_| 1_u32), cx.new(|_| 1_u32)));
	let log = |name: &'static str| {
		let ran = Rc::clone(&ran);
		move |_: &mut u32, _: &mut Context<u32>| ran.borrow_mut().push(name)
	};

	let of_released = cx.on_drop(&released.downgrade(), log("the entity is released"));
	drop(released);
	app.update(|_| drop(of_released));
	let of_kept = cx.on_drop(&kept.downgrade(), log("the app is gone"));
	drop(app);
	drop(of_kept);

	assert_eq!(
		*ran.borrow(),
		Vec::<&str>::new(),
		"the callbacks that ran, each named for why it should not have"
	);
}

#[test]
fn a_refresh_renders_every_view_again_when_the_turn_ends_and_tells_no_observer() {
	let mut app = TestApp::new();
	let frame_renders = Rc::new(Cell::new(0));
	let counter_renders = Rc::new(Cell::new(0));
	let observed = Rc::new(Cell::new(0));
	app.update(|cx| {
		let counter = cx.new(|_| Counter {
			count: 0,
			renders: Rc::clone(&counter_renders),
		});
		let observed = Rc::clone(&observed);
		cx.observe(&counter, move |_, _| observed.set(observed.get() + 1))
			.detach();
		let frame = cx.new(|_| Frame {
			counter,
			renders: Rc::clone(&frame_renders),
		});
		cx.open_window(WindowOptions::default(), |_, _| frame)
			.expect("the app has no window yet");
	});
	let before = (frame_renders.get(), counter_renders.get());

	let task = app.update(|cx| {
		let frame_renders = Rc::clone(&frame_renders);
		let counter_renders = Rc::clone(&counter_renders);
		cx.spawn(async move |cx| {
			cx.refresh();
			(frame_renders.get(), counter_renders.get())
		})
	});
	let in_the_turn = app.block_on(task);

	assert_eq!(in_the_turn, before, "a refresh renders nothing by itself");
	assert_eq!(
		(frame_renders.get(), counter_renders.get()),
		(before.0 + 1, before.1 + 1),
		"the turn that polled the future renders each view once, though none was notified"
	);
	assert_eq!(observed.get(), 0, "a refresh notifies no entity");
}

#[test]
fn a_weak_handle_updates_and_reads_its_entity_until_it_is_released() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| 1_u32));
	let weak = entity.downgrade();

	let while_alive = app.update(|cx| {
		let updated = weak.update(cx, |count, _| {
			*count += 1;
			*count
		});
		(updated.ok(), weak.read_with(cx, |count, _| *count).ok())
	});
	drop(entity);
	let after_release = app.update(|cx| {
		let updated = weak.update(cx, |count, _| *count);
		(updated.ok(), weak.read_with(cx, |count, _| *count).ok())
	});

	assert_eq!(while_alive, (Some(2), Some(2)));
	assert_eq!(after_release, (None, None));
}

#[test]
fn a_future_spawned_from_a_context_holds_its_entity_weakly() {
	let mut app = TestApp::new();
	let (sender, released) = oneshot::channel::<()>();
	let entity = app.update(|cx| cx.new(|_| 1_u32));

	let task = app.update(|cx| {
		entity.update(cx, |_, cx| {
			cx.spawn(async move |this, cx| {
				let updated = this.update(cx, |count, _| {
					*count += 1;
					*count
				});
				let read = this.read_with(cx, |count, _| *count);
				released.await.expect("the test sends a value");
				let after_release = this.update(cx, |count, _| *count);
				(updated.ok(), read.ok(), after_release.ok())
			})
		})
	});
	drop(entity);
	sender.send(()).expect("the future is waiting");

	assert_eq!(
		app.block_on(task),
		(Some(2), Some(2), None),
		"what the future's handle updated and read while the entity lived, and after its release"
	);
}

#[test]
fn a_background_future_runs_off_the_app_thread_and_its_value_comes_back() {
	let mut app = TestApp::new();

	let task = app.update(|cx| {
		cx.spawn(async move |cx| {
			let background = cx.background_spawn(async { thread::current().id() }).await;
			(background, thread::current().id())
		})
	});
	let (background, foreground) = app.block_on(task);

	assert_eq!(
		foreground,
		thread::current().id(),
		"the future that awaited the background task goes on where the app runs"
	);
	assert_ne!(
		background, foreground,
		"the background future ran on a thread of the pool"
	);
}

#[test]
fn a_timer_wakes_a_background_future_no_sooner_than_its_duration() {
	let mut app = TestApp::new();
	let duration = Duration::from_millis(20);

	let task = app.update(|cx| {
		let executor = cx.background_executor().clone();
		cx.background_spawn(async move {
			let started = Instant::now();
			executor.timer(duration).await;
			started.elapsed()
		})
	});
	let elapsed = app.block_on(task);

	assert!(
		elapsed >= duration,
		"a timer of {duration:?} was ready after {elapsed:?}"
	);
}

#[test]
fn a_timer_wakes_a_foreground_future_before_one_that_was_started_first_and_is_due_later() {
	let mut app = TestApp::new();
	let executor = background_executor(&mut app);
	let mut later = executor.timer(Duration::from_secs(3600));

	app.block_on(executor.timer(Duration::from_millis(10)));

	let mut cx = TaskContext::from_waker(Waker::noop());
	assert!(
		Pin::new(&mut later).poll(&mut cx).is_pending(),
		"the timer of an hour is not ready when the one of 10 ms is"
	);
}

#[test]
fn a_timer_of_no_duration_is_ready_at_once() {
	let mut app = TestApp::new();
	let mut timer = background_executor(&mut app).timer(Duration::ZERO);

	let mut cx = TaskContext::from_waker(Waker::noop());
	assert!(
		Pin::new(&mut timer).poll(&mut cx).is_ready(),
		"nothing has to run for a timer of no duration to be ready"
	);
}
