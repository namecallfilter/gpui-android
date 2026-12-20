//! A tab pager slides a strip of its pages, each as wide as the pager, with a drag that settles on
//! a page, whose tab its row then selects, and a click on a tab scrolls the pages to its page.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{DragEnded, NodeId, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{Entity, div, px};
use gpui_android_components::{PagerState, Tab, TabPager};

use crate::navigation_drawer::{id, node, props_of, values_of};
use crate::support;

const SCROLL: gpui_android_wire::Timing = support::spring(1500., 1.);

struct Shown {
	app: TestApp,
	state: Entity<PagerState>,
	clicks: Rc<Cell<u32>>,
	position: ValueId,
	opened: Vec<String>,
}

impl Shown {
	fn open() -> Self {
		let mut app = TestApp::new();
		let state = app.update(|cx| cx.new(|cx| PagerState::new(0, cx)));
		let clicks = Rc::new(Cell::new(0));
		let (shown, counted) = (state.clone(), Rc::clone(&clicks));
		support::open(&mut app, move || {
			let counted = Rc::clone(&counted);
			TabPager::primary("pager", &shown)
				.w(px(300.))
				.h(px(400.))
				.tab(Tab::new("one", "One"))
				.tab(Tab::new("two", "Two").on_click(move |_, _, _| counted.set(counted.get() + 1)))
				.tab(Tab::new("three", "Three"))
				.children(["First", "Second", "Third"].map(|text| div().size_full().child(text)))
				.into_any_element()
		});
		let opened = support::ops(&mut app);
		let position = values_of(&opened, "Free")
			.next()
			.expect("the page in sight is a value");
		Self {
			app,
			state,
			clicks,
			position,
			opened,
		}
	}

	fn current_page(&mut self) -> usize {
		let state = self.state.clone();
		self.app.update(|cx| state.read(cx).current_page())
	}

	fn tab(&self, page: usize) -> NodeId {
		let tabs: Vec<NodeId> = self
			.opened
			.iter()
			.filter(|op| op.contains("Set(AccessibilityRole(Some(Tab)))"))
			.map(|op| NodeId(id(op, "SetProps { node: NodeId(")))
			.collect();
		tabs[page]
	}

	fn selects(&self, ops: &[String], page: usize) -> bool {
		props_of(ops, self.tab(page)).contains("Set(Selected(Some(true)))")
	}
}

#[test]
fn a_pager_slides_a_strip_of_its_pages_with_a_drag_that_settles_on_one() {
	let shown = Shown::open();
	let ops = &shown.opened;
	let drag = ops
		.iter()
		.find(|op| op.contains("Set(Drag(Some("))
		.expect("the pages take a drag");
	for part in [
		&format!(
			"axis: Horizontal, value: {:?}, min: 0.0, max: 2.0",
			shown.position
		),
		"travel_unit: OwnSize, travel: -2.0, snap_points: [0.0, 1.0, 2.0]",
		"stiffness: 400.0, damping_ratio: 1.0, delay: 0.0 }",
		"velocity_threshold: Some(400.0)",
		"Set(OverflowX(Hidden))",
	] {
		assert!(drag.contains(part), "{part} is not in {drag}");
	}
	let slid = format!(
		"Bind(Binding {{ value: {:?}, mapping: Stops([(0.0, TranslateX(Fraction(0.0))), (2.0, \
		 TranslateX(Fraction({:?})))]) }})",
		shown.position,
		-2_f32 / 3.
	);
	let strip = props_of(ops, node(ops, &[&slid]));
	assert!(strip.contains("Set(Width(Fraction(3.0)))"), "{strip}");
	let page = format!(
		"Set(Width(Fraction({:?}))), Set(Height(Fraction(1.0)))",
		1_f32 / 3.
	);
	assert_eq!(
		ops.iter().filter(|op| op.contains(&page)).count(),
		3,
		"each page is as wide as the pager: {ops:#?}"
	);
	assert!(shown.selects(ops, 0), "{ops:#?}");
}

#[test]
fn the_row_selects_the_tab_of_the_page_that_a_swipe_settles_on() {
	let mut shown = Shown::open();
	shown.app.drag_ended(shown.position, DragEnded::Settled {
		snap: Some(2),
		number: 2.,
	});
	assert_eq!(shown.current_page(), 2);
	let ops = support::ops(&mut shown.app);
	assert!(shown.selects(&ops, 2), "{ops:#?}");
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"the host settled the pages itself: {ops:#?}"
	);
}

#[test]
fn a_click_on_a_tab_scrolls_the_pages_to_its_page_after_the_tab_s_own_click() {
	let mut shown = Shown::open();
	shown.app.click(shown.tab(1));
	assert_eq!(shown.clicks.get(), 1);
	assert_eq!(shown.current_page(), 1);
	let bytes = support::batch(&mut shown.app);
	let [(value, _, target, timing)] = support::animations(&bytes)[..] else {
		panic!("one animation starts");
	};
	assert_eq!((value, target, timing), (shown.position, 1., SCROLL));
}
