//! An app that names its nodes tells the host the type of the view that rendered each node and its
//! element's id, which the Android host shows in Layout Inspector.

use std::any::type_name;

use gpui::android::{AppExt, GroupFocusElement, TestApp};
use gpui::prelude::*;
use gpui::{Entity, Window, WindowOptions, div, red};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

/// A view that shows some text.
struct Leaf;

impl Render for Leaf {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().bg(red()).child("leaf")
	}
}

/// A view that shows a leaf in a clickable panel.
struct Panel {
	leaf: Entity<Leaf>,
}

impl Render for Panel {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("panel")
			.on_click(|_, _, _| {})
			.child(self.leaf.clone())
	}
}

/// The names that the batches sent since the last call give, in the order they give them.
fn names(app: &mut TestApp) -> Vec<String> {
	let mut names = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				for change in props {
					if let PropChange::Set(Prop::DebugName(name)) = change {
						names.push(name.to_owned());
					}
				}
			}
		}
	}
	names
}

fn open(app: &mut TestApp) {
	app.update(|cx| {
		let leaf = cx.new(|_| Leaf);
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Panel { leaf }))
			.expect("the app has no window yet");
	});
}

#[test]
fn a_named_node_has_the_type_of_the_view_that_rendered_it_and_its_id() {
	let mut app = TestApp::new();
	app.update(|cx| cx.name_nodes(true));
	open(&mut app);

	let panel = type_name::<Panel>();
	let leaf = type_name::<Leaf>();
	assert_eq!(names(&mut app), [
		format!("{panel} #panel"),
		leaf.to_owned(),
		leaf.to_owned(),
	]);
}

#[test]
fn a_test_app_names_no_nodes_until_it_is_asked() {
	let mut app = TestApp::new();
	open(&mut app);

	assert_eq!(names(&mut app), Vec::<String>::new());
}

/// A view that shows an item whose pill shows the focus of the item's group.
struct Item;

impl Render for Item {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let pill = div()
			.id("pill")
			.group_focus("item", |style| style.bg(red()));
		div()
			.id("item")
			.group("item")
			.on_click(|_, _, _| {})
			.child(pill)
	}
}

#[test]
fn a_node_that_shows_the_focus_of_a_node_inside_it_keeps_its_id_in_its_name() {
	let mut app = TestApp::new();
	app.update(|cx| cx.name_nodes(true));
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Item))
			.expect("the app has no window yet");
	});

	let item = type_name::<Item>();
	assert_eq!(names(&mut app), [
		format!("{item} #item"),
		format!("{item} #pill")
	]);
}
