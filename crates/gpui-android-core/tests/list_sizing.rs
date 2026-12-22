//! A `list` and a `uniform_list` tell the host whether they are as long as their items.

mod batches;

use batches::batches;
use gpui::android::{ListElement, TestApp};
use gpui::prelude::*;
use gpui::{
	Entity, ListAlignment, ListSizingBehavior, ListState, Window, WindowOptions, div, list, px,
	uniform_list,
};

/// Shows a `uniform_list` or a `list` of 3 items.
struct Menu {
	uniform: bool,
	state: ListState,
	sizing: ListSizingBehavior,
	lanes: u16,
	paged: bool,
}

impl Render for Menu {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let items = if self.uniform {
			uniform_list("items", 3, |items, _, _| {
				items.map(|item| format!("item {item}")).collect()
			})
			.with_sizing_behavior(self.sizing)
			.lanes(self.lanes)
			.when(self.paged, ListElement::paged)
			.into_any_element()
		} else {
			list(self.state.clone(), |item, _, _| {
				format!("item {item}").into_any_element()
			})
			.with_sizing_behavior(self.sizing)
			.lanes(self.lanes)
			.when(self.paged, ListElement::paged)
			.into_any_element()
		};
		div().child(items)
	}
}

/// Opens a window that shows a menu whose list infers its size, changed as `change` does.
fn open(app: &mut TestApp, change: impl FnOnce(&mut Menu)) -> Entity<Menu> {
	app.update(|cx| {
		let menu = cx.new(|_| {
			let mut menu = Menu {
				uniform: false,
				state: ListState::new(3, ListAlignment::Top, px(0.)),
				sizing: ListSizingBehavior::Infer,
				lanes: 1,
				paged: false,
			};
			change(&mut menu);
			menu
		});
		let root = menu.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		menu
	})
}

#[test]
fn a_list_and_a_uniform_list_infer_their_size_until_they_no_longer_should() {
	for uniform in [false, true] {
		let mut app = TestApp::new();
		let menu = open(&mut app, |menu| menu.uniform = uniform);
		let infers = "SetProps { node: NodeId(1), props: [Set(ListInfersLength(true))] }";
		let ops = batches(&mut app).concat();
		assert!(ops.iter().any(|op| op == infers), "{uniform}: {ops:#?}");

		app.update(|cx| {
			menu.update(cx, |menu, cx| {
				menu.sizing = ListSizingBehavior::default();
				cx.notify();
			});
		});
		assert_eq!(batches(&mut app), [[
			"SetProps { node: NodeId(1), props: [Reset(ListInfersLength)] }"
		]]);
	}
}

#[test]
#[should_panic(expected = "a list that infers its size is in one lane and is not a pager")]
fn a_list_in_lanes_cannot_infer_its_size() {
	open(&mut TestApp::new(), |menu| menu.lanes = 2);
}

#[test]
#[should_panic(expected = "a list that infers its size is in one lane and is not a pager")]
fn a_pager_cannot_infer_its_size() {
	open(&mut TestApp::new(), |menu| menu.paged = true);
}
