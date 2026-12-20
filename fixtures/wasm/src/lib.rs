//! A gpui-android app built for `wasm32-unknown-unknown`, which `gpui-android-wasm` runs: a count
//! that the app keeps with [`SaveState`] and gets back with [`RestoredState`] when a new build of
//! its module replaces it, a line that a timer changes, what a method and a stream of its host
//! give, whether the host took its font, and what it pasted from the host's clipboard and of which
//! types, before it copies a sensitive text there. A button panics, which traps the module. Its
//! nodes have test tags, which its tests find them by.

use std::borrow::Cow;
use std::time::Duration;

use gpui::android::{
	AccessibleElement, AppExt, HostMethod, HostStream, RestoredState, SafeAreaElement, SaveState,
};
use gpui::prelude::*;
use gpui::{
	Application, ClickEvent, ClipboardItem, SharedString, Task, Window, WindowOptions, div, rgb,
	white,
};
use serde::Serialize;

/// How long after the screen opens its timer fires.
const TIMER: Duration = Duration::from_millis(20);

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(Counter::new))
			.expect("the app has no window yet");
	});
}

/// Asks the host for a greeting.
#[derive(Serialize)]
struct Greet;

impl HostMethod for Greet {
	type Output = String;

	const NAME: &'static str = "wasm.greet";
}

/// The host's ticks, each its number.
#[derive(Serialize)]
struct Ticks;

impl HostStream for Ticks {
	type Item = u32;

	const NAME: &'static str = "wasm.ticks";
}

/// The app's one screen.
struct Counter {
	count: u32,
	timer: &'static str,
	greeting: SharedString,
	tick: SharedString,
	fonts: SharedString,
	pasted: SharedString,
	_tasks: [Task<()>; 4],
}

impl Counter {
	fn new(cx: &mut Context<Self>) -> Self {
		let restored = cx.call_host(&RestoredState);
		let restore = cx.spawn(async move |counter, cx| {
			// A state that the app kept is a count that it wrote.
			if let Ok(Some(count)) = restored.await {
				let _: gpui::Result<()> = counter.update(cx, |counter, cx| {
					counter.count = count.parse().expect("the app keeps its count");
					cx.notify();
				});
			}
		});
		let timer = cx.spawn(async move |counter, cx| {
			cx.background_executor().timer(TIMER).await;
			let _: gpui::Result<()> = counter.update(cx, |counter, cx| {
				counter.timer = "Timer: fired";
				cx.notify();
			});
		});
		let greeting = cx.call_host(&Greet);
		let greet = cx.spawn(async move |counter, cx| {
			let greeting = match greeting.await {
				Ok(greeting) => format!("Greeting: {greeting}"),
				Err(error) => format!("Greeting: {error}"),
			};
			let _: gpui::Result<()> = counter.update(cx, |counter, cx| {
				counter.greeting = greeting.into();
				cx.notify();
			});
		});
		let mut ticks = cx.open_host_stream(&Ticks);
		let tick = cx.spawn(async move |counter, cx| {
			while let Some(tick) = ticks.next().await {
				let tick = match tick {
					Ok(tick) => format!("Tick: {tick}"),
					Err(error) => format!("Tick: {error}"),
				};
				let shown = counter.update(cx, |counter, cx| {
					counter.tick = tick.into();
					cx.notify();
				});
				if shown.is_err() {
					return;
				}
			}
		});
		let fonts = match cx
			.text_system()
			.add_fonts(vec![Cow::Borrowed(b"fixture font")])
		{
			Ok(()) => "Fonts: added".into(),
			Err(error) => format!("Fonts: {error}").into(),
		};
		Self {
			count: 0,
			timer: "Timer: waiting",
			greeting: "Greeting: waiting".into(),
			tick: "Tick: none".into(),
			fonts,
			pasted: "Pasted: nothing".into(),
			_tasks: [restore, timer, greet, tick],
		}
	}
}

impl Render for Counter {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let add_one = cx.listener(|counter: &mut Self, _: &ClickEvent, _, cx| {
			counter.count += 1;
			let count = counter.count.to_string();
			let save = cx.call_host(&SaveState {
				state: Some(&count),
			});
			cx.foreground_executor().spawn(save).detach_and_log_err(cx);
			cx.notify();
		});
		let paste = cx.listener(|counter: &mut Self, _: &ClickEvent, _, cx| {
			let types = cx.clipboard_mime_types().join(" ");
			let pasted = cx.read_from_clipboard().and_then(|item| item.text());
			counter.pasted = format!("Pasted {types}: {}", pasted.unwrap_or_default()).into();
			let copied = format!("Copied at {}", counter.count);
			cx.write_sensitive_to_clipboard(ClipboardItem::new_string(copied));
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.gap_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.test_tag("count")
					.text_xl()
					.child(format!("Count: {}", self.count)),
			)
			.child(
				div()
					.id("add-one")
					.test_tag("add-one")
					.p_4()
					.bg(rgb(0x58_65f2))
					.child("Add one")
					.on_click(add_one),
			)
			.child(div().test_tag("timer").child(self.timer))
			.child(div().test_tag("greeting").child(self.greeting.clone()))
			.child(div().test_tag("tick").child(self.tick.clone()))
			.child(div().test_tag("fonts").child(self.fonts.clone()))
			.child(
				div()
					.id("paste")
					.test_tag("paste")
					.child("Paste")
					.on_click(paste),
			)
			.child(div().test_tag("pasted").child(self.pasted.clone()))
			.child(
				div()
					.id("panic")
					.test_tag("panic")
					.child("Panic")
					.on_click(|_, _, _| panic!("the fixture panics when its button is clicked")),
			)
	}
}
