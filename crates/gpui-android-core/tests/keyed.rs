//! A child with an id keeps its node when it moves among its siblings.

mod support;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, ElementId, Entity, SharedString, Stateful, Window, div};
use gpui_android_wire::Batch;
use support::Screen;

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open_screen(app: &mut TestApp, build: fn() -> AnyElement) -> Entity<Screen> {
	let screen = support::open(app, build);
	app.take_batches();
	screen
}

/// Shows `build`'s tree and returns the ops of the batch that changes the host's to it.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn() -> AnyElement) -> Vec<String> {
	support::show(app, screen, build);
	let batches = app.take_batches();
	let [bytes] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch.ops().map(|op| format!("{op:?}")).collect()
}

/// A row with an id, whose node is `1 + 2 * position` in a first render and whose text is the
/// node after it.
fn row(id: &'static str) -> Stateful<Div> {
	div().id(id).child(id)
}

#[test]
fn reordered_rows_send_only_the_new_order() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.children([row("a"), row("b"), row("c")])
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.children([row("c"), row("a"), row("b")])
			.into_any_element()
	});
	assert_eq!(ops, [
		"SetChildren { node: NodeId(0), children: [NodeId(5), NodeId(1), NodeId(3)] }"
	]);
}

#[test]
fn removing_the_first_row_deletes_its_nodes_and_leaves_the_others_alone() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.children([row("a"), row("b"), row("c")])
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div().children([row("b"), row("c")]).into_any_element()
	});
	assert_eq!(ops, [
		"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(5)] }",
		"Delete { node: NodeId(1) }",
		"Delete { node: NodeId(2) }",
	]);
}

#[test]
fn a_row_added_at_the_front_is_the_only_one_created() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div().children([row("a"), row("b")]).into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.children([row("new"), row("a"), row("b")])
			.into_any_element()
	});
	assert_eq!(ops, [
		"Create { node: NodeId(5), kind: Container }",
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"new\"))] }",
		"SetChildren { node: NodeId(5), children: [NodeId(6)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(5), NodeId(1), NodeId(3)] }",
	]);
}

#[test]
fn a_row_keeps_its_node_when_what_it_shows_changes() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child(div().id("a").child("one"))
			.child(row("b"))
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.child(row("b"))
			.child(div().id("a").child("two"))
			.into_any_element()
	});
	assert_eq!(ops, [
		"SetProps { node: NodeId(2), props: [Set(Text(\"two\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(1)] }",
	]);
}

#[test]
fn children_without_ids_are_matched_with_each_other_in_order() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child("first")
			.child(row("a"))
			.child("last")
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.child(row("a"))
			.child("first")
			.child("last")
			.into_any_element()
	});
	assert_eq!(ops, [
		"SetChildren { node: NodeId(0), children: [NodeId(2), NodeId(1), NodeId(4)] }"
	]);
}

#[test]
fn a_child_without_an_id_keeps_its_node_when_the_rows_before_it_change_in_number() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child("header")
			.child(row("a"))
			.child("footer")
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.child("header")
			.children([row("b"), row("a")])
			.child("footer")
			.into_any_element()
	});
	assert_eq!(ops, [
		"Create { node: NodeId(5), kind: Container }",
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"b\"))] }",
		"SetChildren { node: NodeId(5), children: [NodeId(6)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(5), NodeId(2), NodeId(4)] }",
	]);
}

#[test]
fn an_element_without_an_id_does_not_take_a_node_that_has_one() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().child(div().id("a")).into_any_element());

	let ops = show(&mut app, &screen, || div().child(div()).into_any_element());
	assert_eq!(ops, [
		"Create { node: NodeId(2), kind: Container }",
		"SetChildren { node: NodeId(0), children: [NodeId(2)] }",
		"Delete { node: NodeId(1) }",
	]);
}

#[test]
fn an_element_given_an_id_does_not_take_the_node_it_had_without_one() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().child(div()).into_any_element());

	let ops = show(&mut app, &screen, || {
		div().child(div().id("a")).into_any_element()
	});
	assert_eq!(ops, [
		"Create { node: NodeId(2), kind: Container }",
		"SetChildren { node: NodeId(0), children: [NodeId(2)] }",
		"Delete { node: NodeId(1) }",
	]);
}

#[test]
fn rows_that_share_an_id_keep_their_nodes_while_they_stay_in_place() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.children([row("a"), row("a"), row("b")])
			.into_any_element()
	});

	support::show(&mut app, &screen, || {
		div()
			.children([row("a"), row("a"), row("b")])
			.into_any_element()
	});
	assert!(
		app.take_batches().is_empty(),
		"each row is where a node with its id was"
	);

	let ops = show(&mut app, &screen, || {
		div()
			.children([row("b"), row("a"), row("a")])
			.into_any_element()
	});
	assert_eq!(
		ops,
		[
			"Create { node: NodeId(7), kind: Container }",
			"Create { node: NodeId(8), kind: Text }",
			"SetProps { node: NodeId(8), props: [Set(Text(\"a\"))] }",
			"SetChildren { node: NodeId(7), children: [NodeId(8)] }",
			"SetChildren { node: NodeId(0), children: [NodeId(5), NodeId(3), NodeId(7)] }",
			"Delete { node: NodeId(1) }",
			"Delete { node: NodeId(2) }",
		],
		"a row that is not where it was is found by its id, which names only the last node that 		 had it"
	);
}

#[derive(IntoElement)]
struct Row {
	name: &'static str,
}

impl RenderOnce for Row {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		row(self.name)
	}
}

#[test]
fn a_component_is_matched_by_the_id_of_the_element_it_renders() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child(Row { name: "a" })
			.child(Row { name: "b" })
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.child(Row { name: "b" })
			.child(Row { name: "a" })
			.into_any_element()
	});
	assert_eq!(ops, [
		"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(1)] }"
	]);
}

#[test]
fn a_root_with_another_id_replaces_the_root() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().id("a").into_any_element());

	let ops = show(&mut app, &screen, || div().id("b").into_any_element());
	assert_eq!(ops, [
		"Create { node: NodeId(1), kind: Container }",
		"SetRoot { node: NodeId(1) }",
		"Delete { node: NodeId(0) }",
	]);
}

#[test]
fn a_root_without_an_id_replaces_one_that_has_one() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().id("a").into_any_element());

	let ops = show(&mut app, &screen, || div().into_any_element());
	assert_eq!(ops, [
		"Create { node: NodeId(1), kind: Container }",
		"SetRoot { node: NodeId(1) }",
		"Delete { node: NodeId(0) }",
	]);
}

#[test]
fn ids_are_made_from_names_and_numbers() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child(div().id(("row", 1_usize)))
			.child(div().id(7_usize))
			.into_any_element()
	});

	let ops = show(&mut app, &screen, || {
		div()
			.child(div().id(7_usize))
			.child(div().id(("row", 1_usize)))
			.into_any_element()
	});
	assert_eq!(ops, [
		"SetChildren { node: NodeId(0), children: [NodeId(2), NodeId(1)] }"
	]);
}

#[test]
fn a_conversion_builds_the_variant_that_holds_its_parts() {
	let name = SharedString::from("row");
	assert_eq!(ElementId::from("row"), ElementId::Name(name.clone()));
	assert_eq!(ElementId::from(name.clone()), ElementId::Name(name.clone()));
	assert_eq!(ElementId::from(7_usize), ElementId::Integer(7));
	assert_eq!(
		ElementId::from(-1_i32),
		ElementId::Integer(u64::MAX),
		"a negative number wraps, as in GPUI"
	);
	let named = ElementId::NamedInteger(name.clone(), 7);
	assert_eq!(ElementId::from(("row", 7_usize)), named);
	assert_eq!(ElementId::from((name.clone(), 7_usize)), named);
	assert_eq!(ElementId::from(("row", 7_u64)), named);
	assert_eq!(ElementId::from(("row", 7_u32)), named);
	assert_eq!(ElementId::named_usize("row", 7), named);
	assert_ne!(named, ElementId::Integer(7), "a name sets an id apart");

	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| ()));
	assert_eq!(
		ElementId::from(("row", entity.entity_id())),
		ElementId::NamedInteger(name, entity.entity_id().as_u64())
	);
}
