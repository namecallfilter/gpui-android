//! A gpui-android app that shows a list of tasks, which animates them as they come, go and move.
//! "Add" puts a new task at the top, "Remove" takes the top task away, and "Move" moves the top
//! task down [`MOVED_BY`] places. A task that is pressed and held can be dragged to another place.
//! Each task keeps the number it was given.

use gpui::android::{ListElement, ListStateExt, ReorderEvent, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, ListAlignment, ListState, Result, Stateful, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many tasks the app starts with.
pub const TASKS: usize = 20;

/// How many places "Move" moves the top task down.
pub const MOVED_BY: usize = 2;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Tasks {
	numbers: Vec<usize>,
	next: usize,
	list: ListState,
}

impl Tasks {
	fn add(&mut self) {
		self.numbers.insert(0, self.next);
		self.next += 1;
		self.list.splice(0..0, 1);
	}

	fn remove(&mut self) {
		if !self.numbers.is_empty() {
			self.numbers.remove(0);
			self.list.splice(0..1, 0);
		}
	}

	fn move_down(&mut self) {
		if self.numbers.len() > MOVED_BY {
			let task = self.numbers.remove(0);
			self.numbers.insert(MOVED_BY, task);
			self.list.move_item(0, MOVED_BY);
		}
	}
}

fn task(number: usize) -> AnyElement {
	div()
		.id(("task", number))
		.p_4()
		.border_b_1()
		.border_color(rgb(0x3f_4147))
		.bg(rgb(0x2b_2d31))
		.child(format!("Task {number}"))
		.into_any_element()
}

fn button(label: &'static str, change: fn(&mut Tasks), cx: &Context<Tasks>) -> Stateful<Div> {
	div()
		.id(label)
		.p_4()
		.bg(rgb(0x58_65f2))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.on_click(cx.listener(move |tasks: &mut Tasks, _, _, cx| {
			change(tasks);
			cx.notify();
		}))
		.child(label)
}

impl Render for Tasks {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let tasks = cx.processor(|tasks: &mut Self, index: usize, _, _| task(tasks.numbers[index]));
		let reorder = cx.listener(|tasks: &mut Self, event: &ReorderEvent, _, _| {
			let task = tasks.numbers.remove(event.from);
			tasks.numbers.insert(event.to, task);
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.flex()
					.gap_2()
					.p_4()
					.child(button("Add", Self::add, cx))
					.child(button("Remove", Self::remove, cx))
					.child(button("Move", Self::move_down, cx)),
			)
			.child(
				list(self.list.clone(), tasks)
					.animated()
					.on_reorder(reorder)
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with [`TASKS`] tasks numbered from 0.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Tasks>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Tasks {
			numbers: (0..TASKS).collect(),
			next: TASKS,
			list: ListState::new(TASKS, ListAlignment::Top, px(0.)),
		})
	})
}
