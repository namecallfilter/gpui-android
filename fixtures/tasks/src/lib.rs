//! A gpui-android app that shows a list of tasks, which animates them as they come, go and move.
//! "Add" puts a new task at the top, "Remove" takes the top task away, and "Move" moves the top
//! task down [`MOVED_BY`] places. A task that is pressed and held, or touched on the handle at its
//! end, can be dragged to another place among the tasks, and accessibility services can move it a
//! place up or down. After the tasks the list has a row that says [`HINT`], which stays last. A
//! task that is clicked is struck through as done, or no longer. Each task keeps the number it was
//! given.

use std::collections::HashSet;

use gpui::android::{DragHandleElement, ListElement, ListStateExt, ReorderEvent, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Div, ListAlignment, ListState, Result, Stateful, Window,
	WindowHandle, WindowOptions, div, list, px, rgb, white,
};

/// How many tasks the app starts with.
pub const TASKS: usize = 20;

/// How many places "Move" moves the top task down.
pub const MOVED_BY: usize = 2;

/// What the row after the tasks says.
pub const HINT: &str = "Hold a task to move it";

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
	done: HashSet<usize>,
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

fn task(number: usize, done: bool, cx: &Context<Tasks>) -> AnyElement {
	div()
		.id(("task", number))
		.flex()
		.justify_between()
		.items_center()
		.p_4()
		.border_b_1()
		.border_color(rgb(0x3f_4147))
		.bg(rgb(0x2b_2d31))
		.when(done, Styled::line_through)
		.on_click(cx.listener(move |tasks: &mut Tasks, _, _, cx| {
			if !tasks.done.remove(&number) {
				tasks.done.insert(number);
			}
			cx.notify();
		}))
		.child(format!("Task {number}"))
		.child(handle())
		.into_any_element()
}

fn handle() -> Div {
	div()
		.flex()
		.flex_col()
		.gap_1()
		.drag_handle()
		.child(div().w_4().h(px(2.)).bg(white()))
		.child(div().w_4().h(px(2.)).bg(white()))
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
		let tasks =
			cx.processor(
				|tasks: &mut Self, index: usize, _, cx| match tasks.numbers.get(index) {
					Some(&number) => task(number, tasks.done.contains(&number), cx),
					None => div().p_4().child(HINT).into_any_element(),
				},
			);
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
					.reorderable_items(0..self.numbers.len())
					.flex_grow_1(),
			)
	}
}

/// Opens the app's window, with [`TASKS`] tasks numbered from 0 and the row after them.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Tasks>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Tasks {
			numbers: (0..TASKS).collect(),
			done: HashSet::new(),
			next: TASKS,
			list: ListState::new(TASKS + 1, ListAlignment::Top, px(0.)),
		})
	})
}
