//! A handle or an anchor asks the host to scroll an element to a child of it or to an element
//! deeper in it, which the host does once it has laid that out.

mod batches;

use batches::batches;
use gpui::android::{ScrollHandleExt, TestApp, Timing, overlay};
use gpui::prelude::*;
use gpui::{
	Entity, ScrollAnchor, ScrollHandle, Window, WindowHandle, WindowOptions, div, point, px,
};

/// Node 0, whose child, node 1, scrolls and has as many rows as `rows` says. The rows are nodes 2
/// and on, each with a mark in it, which `anchor` anchors in the last row.
struct Form {
	handle: ScrollHandle,
	anchor: ScrollAnchor,
	rows: usize,
}

impl Render for Form {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let last = self.rows - 1;
		let rows = (0..self.rows).map(|row| {
			let mark = div().id("mark");
			let anchor = (row == last).then(|| self.anchor.clone());
			div().child(mark.anchor_scroll(anchor))
		});
		div().child(
			div()
				.id("form")
				.overflow_y_scroll()
				.track_scroll(&self.handle)
				.children(rows)
				.child(overlay().child("above the form")),
		)
	}
}

struct Shown {
	app: TestApp,
	form: Entity<Form>,
	window: WindowHandle<Form>,
	handle: ScrollHandle,
}

/// Shows a form of three rows that the host has.
fn shown() -> Shown {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	let (window, form) = app.update(|cx| {
		let form = cx.new(|_| Form {
			handle: handle.clone(),
			anchor: ScrollAnchor::for_handle(handle.clone()),
			rows: 3,
		});
		let root = form.clone();
		let window = cx.open_window(WindowOptions::default(), |_, _| root);
		(window.expect("the app has no window yet"), form)
	});
	app.take_batches();
	Shown {
		app,
		form,
		window,
		handle,
	}
}

impl Shown {
	fn scroll_to_anchor(&mut self) {
		let Self {
			app, form, window, ..
		} = self;
		app.update(|cx| {
			let anchor = form.read(cx).anchor.clone();
			window
				.update(cx, |_, window, cx| anchor.scroll_to(window, cx))
				.expect("the window is open");
		});
	}
}

#[test]
fn a_child_is_asked_for_by_its_node_without_a_render() {
	let mut shown = shown();
	let handle = &shown.handle;

	shown.app.update(|_| handle.scroll_to_item(1));
	assert_eq!(batches(&mut shown.app), [[
		"ScrollToNode { node: NodeId(1), target: NodeId(4), x: Nearest, y: Nearest }"
	]]);
	shown.app.update(|_| handle.scroll_to_top_of_item(1));
	assert_eq!(batches(&mut shown.app), [[
		"ScrollToNode { node: NodeId(1), target: NodeId(4), x: Nearest, y: Start }"
	]]);
}

#[test]
fn a_child_that_the_element_does_not_have_yet_is_asked_for_with_the_batch_that_adds_it() {
	let mut shown = shown();
	let handle = shown.handle.clone();

	shown.app.update(|_| handle.scroll_to_item(9));
	assert_eq!(batches(&mut shown.app), [[""; 0]; 0]);

	let form = shown.form.clone();
	shown.app.update(|cx| {
		form.update(cx, |form, cx| {
			form.rows = 10;
			cx.notify();
		});
	});
	let batches = batches(&mut shown.app);
	let [batch] = batches.as_slice() else {
		panic!("one batch adds the rows and scrolls to the last: {batches:?}");
	};
	let children = batch
		.iter()
		.find(|op| op.starts_with("SetChildren { node: NodeId(1),"))
		.expect("the batch gives the form its new rows");
	let last = children
		.trim_end_matches("] }")
		.rsplit(", ")
		.nth(1)
		.expect("the form has rows before its overlay");
	assert_eq!(
		batch.last(),
		Some(&format!(
			"ScrollToNode {{ node: NodeId(1), target: {last}, x: Nearest, y: Nearest }}"
		))
	);
}

#[test]
fn an_anchored_element_is_asked_for_at_any_depth_and_only_while_it_is_shown() {
	let mut shown = shown();

	shown.scroll_to_anchor();
	assert_eq!(batches(&mut shown.app), [[
		"ScrollToNode { node: NodeId(1), target: NodeId(7), x: Start, y: Start }"
	]]);

	let form = shown.form.clone();
	shown.app.update(|cx| {
		form.update(cx, |form, cx| {
			form.anchor = ScrollAnchor::for_handle(form.handle.clone());
			cx.notify();
		});
	});
	let left = ScrollAnchor::for_handle(shown.handle.clone());
	let window = shown.window;
	shown.app.update(|cx| {
		window
			.update(cx, |_, window, cx| left.scroll_to(window, cx))
			.expect("the window is open");
	});
	assert_eq!(batches(&mut shown.app), [[""; 0]; 0]);
}

#[test]
fn an_overlay_in_the_element_is_not_scrolled_to() {
	let mut shown = shown();
	let handle = &shown.handle;

	shown.app.update(|_| handle.scroll_to_item(3));
	assert_eq!(batches(&mut shown.app), [[""; 0]; 0]);
}

#[test]
fn a_child_is_scrolled_to_from_the_offset_asked_for_with_it_and_not_before_a_later_scroll() {
	const CHILD: &str =
		"ScrollToNode { node: NodeId(1), target: NodeId(6), x: Nearest, y: Nearest }";
	let mut shown = shown();
	let handle = &shown.handle;

	shown.app.update(|_| {
		handle.scroll_to_item(2);
		handle.set_offset(point(px(0.), px(-40.)));
	});
	assert_eq!(batches(&mut shown.app), [[
		"ScrollTo { node: NodeId(1), x: 0.0, y: 40.0 }",
		CHILD
	]]);

	shown.app.update(|_| {
		handle.scroll_to_item(2);
		handle.scroll_to_bottom();
	});
	assert_eq!(batches(&mut shown.app), [[
		"ScrollTo { node: NodeId(1), x: 0.0, y: inf }"
	]]);

	shown.app.update(|_| {
		handle.scroll_to_item(2);
		handle.animate_to(point(px(0.), px(0.)), Timing::spring(700., 0.9));
	});
	let batches = batches(&mut shown.app);
	assert!(
		matches!(batches.as_slice(), [batch] if batch.iter().all(|op| op != CHILD)),
		"only the glide is asked for: {batches:?}"
	);
}
