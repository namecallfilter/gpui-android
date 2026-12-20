//! A list-detail pane scaffold shows its list 360 dp wide and its detail beside it, 24 dp away, in
//! a window of expanded width. In a narrower one it shows the detail over the list, which stays
//! mounted, invisible, and it takes back while it does.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{AccessibleElement, Environment, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{div, px, size};
use gpui_android_components::ListDetailPaneScaffold;
use gpui_android_wire::{Batch, Prop};

use crate::support;

struct Shown {
	app: TestApp,
	batches: Vec<Vec<u8>>,
	environment: Environment,
	backs: Rc<Cell<u32>>,
}

impl Shown {
	fn new(width: f32, detail: bool) -> Self {
		let mut app = TestApp::new();
		let backs = Rc::new(Cell::new(0));
		let called = Rc::clone(&backs);
		support::open(&mut app, move || {
			let called = Rc::clone(&called);
			let scaffold = ListDetailPaneScaffold::new(div().test_tag("list").size_full())
				.on_back(move |_, _, _| called.set(called.get() + 1));
			let scaffold = if detail {
				scaffold.detail(div().test_tag("detail").size_full())
			} else {
				scaffold
			};
			div()
				.w(px(width))
				.h(px(800.))
				.child(scaffold)
				.into_any_element()
		});
		let environment = {
			let mut environment = Environment::default();
			environment.viewport_size = size(px(width), px(800.));
			environment
		};
		app.environment_changed(environment.clone());
		let batches = app.take_batches();
		Self {
			app,
			batches,
			environment,
			backs,
		}
	}

	fn frame(&self, tag: &str) -> [f32; 4] {
		let node = support::tagged(&self.batches, tag);
		support::window_frames(&self.batches, 40., &self.environment)[&node]
	}

	fn nodes(&self, matches: impl Fn(&Prop<'_>) -> bool) -> Vec<NodeId> {
		support::live_props(&self.batches)
			.into_iter()
			.filter(|(_, props)| props.iter().any(&matches))
			.map(|(node, _)| node)
			.collect()
	}

	fn parent_of(&self, tag: &str) -> NodeId {
		let node = support::tagged(&self.batches, tag);
		let ops = self.batches.iter().flat_map(|bytes| {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			batch.ops().collect::<Vec<_>>()
		});
		let children = support::children(ops);
		*children
			.iter()
			.find(|(_, children)| children.contains(&node))
			.expect("the node is in another")
			.0
	}

	fn hidden(&self) -> Vec<NodeId> {
		self.nodes(|prop| *prop == Prop::Hidden(true))
	}

	fn back_handlers(&self) -> Vec<NodeId> {
		self.nodes(|prop| matches!(prop, Prop::BackHandler(Some(_))))
	}
}

#[test]
fn in_a_window_of_expanded_width_the_list_is_360_dp_wide_beside_the_detail() {
	let shown = Shown::new(1000., true);
	assert_eq!(shown.frame("list"), [0., 0., 360., 800.]);
	assert_eq!(shown.frame("detail"), [384., 0., 616., 800.]);
	assert!(shown.hidden().is_empty(), "both panes are shown");
	assert!(
		shown.back_handlers().is_empty(),
		"back is left to the app's window"
	);
}

#[test]
fn in_a_narrower_window_the_detail_covers_the_list_which_stays_mounted_invisible() {
	let mut shown = Shown::new(700., true);
	assert_eq!(shown.frame("detail"), [0., 0., 700., 800.]);
	assert_eq!(
		shown.hidden(),
		[shown.parent_of("list")],
		"the list's pane is hidden"
	);
	let [handler] = shown.back_handlers()[..] else {
		panic!("the scaffold takes back");
	};
	shown.app.back(handler, false);
	assert_eq!(shown.backs.get(), 1, "back goes to the app's handler");
}

#[test]
fn in_a_narrower_window_with_no_detail_the_list_fills_the_scaffold() {
	let shown = Shown::new(700., false);
	assert_eq!(shown.frame("list"), [0., 0., 700., 800.]);
	assert!(shown.hidden().is_empty(), "the list is shown");
	assert!(
		shown.back_handlers().is_empty(),
		"back is left to the app's window"
	);
}
