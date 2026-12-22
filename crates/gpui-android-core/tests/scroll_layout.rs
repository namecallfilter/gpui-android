//! A handle says where the host last laid out the element that tracks it and that element's
//! children, and which of them are in sight.

use std::time::Duration;

use gpui::android::{AttachmentId, HostEvent, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{
	Bounds, Pixels, Point, ScrollHandle, Window, WindowOptions, bounds, div, point, px, size,
};

/// The element of every [`Form`] that scrolls.
const FORM: NodeId = NodeId(1);

/// Shows an element that scrolls, and how far it does if `asks`, and counts its renders.
struct Form {
	handle: ScrollHandle,
	asks: bool,
	renders: usize,
}

impl Render for Form {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let max = self.asks.then(|| self.handle.max_offset());
		div()
			.child(
				div()
					.id("form")
					.overflow_scroll()
					.track_scroll(&self.handle),
			)
			.children(max.map(|max| format!("{max:?}")))
	}
}

/// Opens a window that shows a form of a handle, which it returns.
fn open(app: &mut TestApp) -> ScrollHandle {
	let handle = ScrollHandle::new();
	let form = Form {
		handle: handle.clone(),
		asks: false,
		renders: 0,
	};
	app.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| form)))
		.expect("the app has no window yet");
	handle
}

/// The element's bounds in the window: 200 dp wide and 100 dp tall.
fn viewport() -> Bounds<Pixels> {
	bounds(point(px(20.), px(300.)), size(px(200.), px(100.)))
}

/// Children one below another, 10 dp apart, each as tall as one of `heights`.
fn column(heights: &[f32]) -> Vec<Bounds<Pixels>> {
	let mut top = viewport().top();
	let mut children = Vec::new();
	for &height in heights {
		let child = bounds(point(viewport().left(), top), size(px(200.), px(height)));
		top = child.bottom() + px(10.);
		children.push(child);
	}
	children
}

#[test]
fn a_handle_says_which_children_are_in_sight_and_how_far_they_are_cut_off() {
	let mut app = TestApp::new();
	let handle = open(&mut app);
	assert_eq!(handle.children_count(), 0);
	assert_eq!((handle.top_item(), handle.bottom_item()), (0, 0));
	assert_eq!(handle.bounds_for_item(0), None);

	let rows = column(&[40., 40., 40., 40.]);
	app.scroll_laid_out(FORM, viewport(), point(px(0.), px(90.)), &rows);
	assert_eq!(handle.children_count(), 4);
	assert_eq!(handle.bounds(), viewport());
	assert_eq!(handle.max_offset(), point(px(0.), px(90.)));
	assert_eq!(handle.logical_scroll_top(), (0, px(0.)));
	assert_eq!(handle.logical_scroll_bottom(), (2, px(40.)));

	app.scroll(FORM, 0., 60.);
	assert_eq!(handle.logical_scroll_top(), (1, px(-10.)));
	assert_eq!(handle.logical_scroll_bottom(), (3, px(30.)));
	assert_eq!(
		handle.bounds_for_item(1),
		Some(rows[1]),
		"a child's bounds are where it is while the element is at its start"
	);

	app.scroll(FORM, 0., 45.);
	assert_eq!(
		handle.logical_scroll_top(),
		(1, px(5.)),
		"the gap before the second child is at the top"
	);

	app.scroll(FORM, 0., 90.);
	assert_eq!(handle.logical_scroll_bottom(), (3, px(0.)));
}

#[test]
fn a_child_longer_than_the_element_is_its_top_and_its_bottom_item() {
	let mut app = TestApp::new();
	let handle = open(&mut app);
	let rows = column(&[40., 300., 40.]);
	app.scroll_laid_out(FORM, viewport(), point(px(0.), px(300.)), &rows);

	app.scroll(FORM, 0., 150.);

	assert_eq!(handle.logical_scroll_top(), (1, px(-100.)));
	assert_eq!(handle.logical_scroll_bottom(), (1, px(100.)));
}

#[test]
fn a_handle_says_where_the_children_of_an_element_that_scrolls_sideways_are() {
	let mut app = TestApp::new();
	let handle = open(&mut app);
	let chips = [0., 150., 300.].map(|left| {
		let start = point(viewport().left() + px(left), viewport().top());
		bounds(start, size(px(140.), px(100.)))
	});

	app.scroll_laid_out(FORM, viewport(), point(px(240.), px(0.)), &chips);
	app.scroll(FORM, 240., 0.);

	assert_eq!(handle.max_offset(), point(px(240.), px(0.)));
	assert_eq!(handle.offset(), point(px(-240.), px(0.)));
	assert_eq!(handle.bounds_for_item(2), Some(chips[2]));
	assert_eq!(handle.bounds_for_item(3), None);
}

#[test]
fn an_overlay_among_the_children_has_no_bounds_and_is_never_in_sight() {
	let mut app = TestApp::new();
	let handle = open(&mut app);
	let rows = column(&[40., 40.]);

	app.send(HostEvent::ScrollLayout {
		attachment: AttachmentId(1),
		node: FORM,
		bounds: viewport(),
		max_offset: Point::default(),
		children: vec![None, Some(rows[0]), Some(rows[1])],
	});

	assert_eq!(handle.children_count(), 3);
	assert_eq!(handle.bounds_for_item(0), None);
	assert_eq!(handle.bounds_for_item(1), Some(rows[0]));
	assert_eq!(handle.top_item(), 1);
}

#[test]
fn a_view_is_rendered_again_for_a_new_layout_only_if_its_handle_was_asked_for_it() {
	let mut app = TestApp::new();
	let handle = ScrollHandle::new();
	let form = app.update(|cx| {
		let form = cx.new(|_| Form {
			handle,
			asks: false,
			renders: 0,
		});
		let root = form.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		form
	});
	let rows = column(&[40., 40., 40.]);
	let mut laid_out = |max: f32| {
		app.scroll_laid_out(FORM, viewport(), point(px(0.), px(max)), &rows);
		app.update(|cx| form.read(cx).renders)
	};
	assert_eq!(laid_out(40.), 1);

	app.update(|cx| {
		form.update(cx, |form, cx| {
			form.asks = true;
			cx.notify();
		});
	});
	let mut laid_out = |max: f32| {
		app.scroll_laid_out(FORM, viewport(), point(px(0.), px(max)), &rows);
		app.update(|cx| form.read(cx).renders)
	};
	assert_eq!(laid_out(40.), 2, "the layout is the one that it had");
	assert_eq!(laid_out(50.), 3);
}

#[test]
fn a_child_that_ends_at_the_top_but_for_rounding_is_not_the_top_item() {
	let mut app = TestApp::new();
	let handle = open(&mut app);
	let rows = column(&[40.000_1, 200.]);
	app.scroll_laid_out(FORM, viewport(), point(px(0.), px(150.)), &rows);

	app.scroll(FORM, 0., 40.);

	assert_eq!(handle.top_item(), 1);
}

#[test]
fn a_new_handle_of_an_element_that_stays_has_the_element_s_layout() {
	let mut app = TestApp::new();
	let first = ScrollHandle::new();
	let form = app.update(|cx| {
		let form = cx.new(|_| Form {
			handle: first,
			asks: true,
			renders: 0,
		});
		let root = form.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		form
	});
	let max = point(px(0.), px(40.));
	app.scroll_laid_out(FORM, viewport(), max, &column(&[40., 100.]));
	let second = ScrollHandle::new();
	let renders = app.update(|cx| {
		form.update(cx, |form, cx| {
			form.handle = second.clone();
			cx.notify();
			form.renders
		})
	});

	assert_eq!(second.max_offset(), max);
	assert_eq!(second.children_count(), 2);
	for frame in 1..4 {
		app.frame(Duration::from_millis(16 * frame));
	}
	assert_eq!(
		app.update(|cx| form.read(cx).renders),
		renders + 2,
		"the view is rendered with the handle, and once more with what the handle says"
	);
}

/// Shows two elements that scroll, each with a handle that it makes as it renders and asks.
struct Forgetful {
	renders: usize,
}

impl Render for Forgetful {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div().children(["first", "second"].map(|id| {
			let handle = ScrollHandle::new();
			let max = handle.max_offset();
			div()
				.id(id)
				.overflow_scroll()
				.track_scroll(&handle)
				.child(format!("{max:?}"))
		}))
	}
}

#[test]
fn a_view_that_makes_its_handles_as_it_renders_stops_rendering() {
	let mut app = TestApp::new();
	let view = app.update(|cx| {
		let view = cx.new(|_| Forgetful { renders: 0 });
		let root = view.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		view
	});
	let mut frames = (1..).map(|frame| Duration::from_millis(16 * frame));
	let mut renders = |app: &mut TestApp, count| {
		for time in frames.by_ref().take(count) {
			app.frame(time);
		}
		app.update(|cx| view.read(cx).renders)
	};

	// The host tells of each element in an event of its own, which the view renders after.
	for node in [NodeId(1), NodeId(3)] {
		let before = renders(&mut app, 0);
		app.scroll_laid_out(node, viewport(), point(px(0.), px(40.)), &column(&[140.]));
		assert_eq!(renders(&mut app, 0), before + 1);
	}
	let settled = renders(&mut app, 5);
	assert_eq!(renders(&mut app, 10), settled);
}
