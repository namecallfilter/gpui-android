//! Android lifecycle fixture tracking Activity start/stop and resume/pause counts, memory trims,
//! scroll and focus preservation across Activity recreation, process-death state restoration
//! for a text note, and a window that the app removes and opens again, which starts over.

use std::ops::Range;

use gpui::android::{
	AppExt, ContextExt, KeyboardAvoidingElement, MemoryTrim, MemoryTrims, RestoredState,
	SafeAreaElement, SaveState, TextInputEvent, TextInputState, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Entity, Result, Subscription, Task, Window, WindowHandle, WindowOptions,
	black, div, px, rgb, uniform_list, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const ITEMS: usize = 40;
const ROWS: usize = 1000;

const FIELD: u32 = 0xdd_e4ee;

/// The label of the button that removes the window and opens it again.
pub const START_OVER: &str = "Start over";

/// The app's one screen.
pub struct Screen {
	note: Entity<TextInputState>,
	resumed: bool,
	resumes: u32,
	pauses: u32,
	_resumption: Subscription,
	started: bool,
	starts: u32,
	stops: u32,
	_start: Subscription,
	trim: Option<MemoryTrim>,
	_trims: Task<Result<()>>,
	_note_changes: Subscription,
	_restoring: Task<Result<()>>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let state = if self.resumed { "Resumed" } else { "Paused" };
		let started = if self.started { "Started" } else { "Stopped" };
		let trim = self
			.trim
			.map_or_else(|| "none".to_owned(), |trim| format!("{trim:?}"));
		let rows = cx.processor(|_, rows: Range<usize>, _, _| rows.map(row).collect::<Vec<_>>());
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.avoid_keyboard()
			.p_4()
			.bg(white())
			.text_color(black())
			.child(format!(
				"{state}: resumed {} times, paused {} times",
				self.resumes, self.pauses
			))
			.child(format!("Note: {}", self.note.read(cx).text()))
			.child(format!(
				"{started}: started {} times, stopped {} times",
				self.starts, self.stops
			))
			.child(format!("Last memory trim: {trim}"))
			.child(
				text_input(&self.note)
					.hint("Note")
					.mt_2()
					.p_2()
					.bg(rgb(FIELD)),
			)
			.child(
				div()
					.id("start-over")
					.mt_2()
					.p_2()
					.bg(rgb(FIELD))
					.on_click(|_, window, cx| {
						window.remove_window();
						cx.defer(|cx| {
							open(cx).expect("the window that this one replaces is removed");
						});
					})
					.child(START_OVER),
			)
			.child(
				div()
					.id("items")
					.overflow_y_scroll()
					.h(px(160.))
					.mt_2()
					.children((0..ITEMS).map(|item| div().p_2().child(format!("Item {item}")))),
			)
			.child(uniform_list("rows", ROWS, rows).h(px(160.)).mt_2())
	}
}

fn row(row: usize) -> Div {
	div().p_2().child(format!("Row {row}"))
}

/// Opens the app's window, with nothing scrolled and the note empty or as the app kept it before
/// Android killed its process, and hears of the memory that Android asks the app to free.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx: &mut Context<Screen>| {
			let note = cx.new(TextInputState::new);
			Screen {
				_note_changes: cx.subscribe(&note, |_, note, event, cx| {
					if let TextInputEvent::Changed = event {
						let state = Some(note.read(cx).text().as_ref());
						let save = cx.call_host(&SaveState { state });
						cx.foreground_executor().spawn(save).detach_and_log_err(cx);
					}
				}),
				_restoring: restore_note(cx),
				note,
				resumed: window.is_activity_resumed(),
				resumes: 0,
				pauses: 0,
				_resumption: cx.observe_activity_resumption(window, |screen, window, cx| {
					screen.resumed = window.is_activity_resumed();
					if screen.resumed {
						screen.resumes += 1;
					} else {
						screen.pauses += 1;
					}
					cx.notify();
				}),
				started: window.is_activity_started(),
				starts: 0,
				stops: 0,
				_start: cx.observe_activity_start(window, |screen, window, cx| {
					screen.started = window.is_activity_started();
					if screen.started {
						screen.starts += 1;
					} else {
						screen.stops += 1;
					}
					cx.notify();
				}),
				trim: None,
				_trims: hear_trims(cx),
			}
		})
	})
}

fn hear_trims(cx: &mut Context<Screen>) -> Task<Result<()>> {
	let mut trims = cx.open_host_stream(&MemoryTrims);
	cx.spawn(async move |screen, cx| {
		while let Some(trim) = trims.next().await {
			let trim = trim?;
			screen.update(cx, |screen, cx| {
				screen.trim = Some(trim);
				cx.notify();
			})?;
		}
		Ok(())
	})
}

fn restore_note(cx: &mut Context<Screen>) -> Task<Result<()>> {
	let restored = cx.call_host(&RestoredState);
	cx.spawn(async move |screen, cx| {
		if let Some(text) = restored.await? {
			screen.update(cx, |screen, cx| {
				screen.note.update(cx, |note, cx| note.set_text(text, cx));
			})?;
		}
		Ok(())
	})
}
