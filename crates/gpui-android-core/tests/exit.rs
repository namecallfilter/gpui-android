//! An exit reaches the host as a prop of the element's node, with where each of its props that are
//! drawn goes, and the host does the moving. The node is deleted in the batch that removes it, and
//! its id is free for the next.

mod batches;
mod support;

use batches::batches;
use gpui::android::{StyledExt, TestApp, TransitionElement, overlay};
use gpui::prelude::*;
use gpui::{AnyElement, Div, div, px};

/// A card that fades out and falls as it exits. Its exit pads it and leaves its rotation as it is,
/// neither of which an exit moves.
fn card() -> Div {
	div()
		.opacity(0.9)
		.exit(|style| style.opacity(0.).translate_y(px(20.)).rotate(0.).p_4())
}

fn empty() -> AnyElement {
	div().into_any_element()
}

fn with_card() -> AnyElement {
	div().child(card()).into_any_element()
}

/// The card, which now only fades out as it exits.
fn with_fading_card() -> AnyElement {
	div()
		.child(div().opacity(0.9).exit(|style| style.opacity(0.)))
		.into_any_element()
}

/// The card with no exit.
fn with_plain_card() -> AnyElement {
	div().child(div().opacity(0.9)).into_any_element()
}

/// A box with no exit, in the place of the card.
fn with_box() -> AnyElement {
	div().child(div().opacity(0.5)).into_any_element()
}

/// The card in a panel that exits too, with an overlay declared in the card.
fn with_panel() -> AnyElement {
	div()
		.child(
			div()
				.exit(|style| style.opacity(0.))
				.child(card().child(overlay())),
		)
		.into_any_element()
}

fn ops(app: &mut TestApp) -> Vec<String> {
	batches(app).concat()
}

#[test]
fn an_element_gives_its_node_where_each_prop_that_is_drawn_goes_in_its_exit() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, empty);
	app.take_batches();

	support::show(&mut app, &screen, with_card);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Opacity(0.9)), Set(Exit([Opacity(0.0), \
		 TranslateY(Dp(20.0))]))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]);

	support::show(&mut app, &screen, with_fading_card);
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(1), props: [Set(Exit([Opacity(0.0)]))] }"
	]);

	support::show(&mut app, &screen, with_plain_card);
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(1), props: [Reset(Exit)] }"
	]);
}

#[test]
fn an_exit_leaves_each_prop_it_does_not_set_where_the_element_has_it() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.rotate(45.)
			.exit(|style| style.scale(0.5))
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Rotation(45.0)), Set(Exit([ScaleX(0.5), \
		 ScaleY(0.5)]))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn an_exit_whose_id_is_reused_while_it_runs_leaves_the_new_node_its_own_props() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, with_card);
	app.take_batches();

	support::show(&mut app, &screen, empty);
	assert_eq!(
		ops(&mut app),
		[
			"SetChildren { node: NodeId(0), children: [] }",
			"Delete { node: NodeId(1) }",
		],
		"the batch that removes the card deletes its node: nothing waits for the exit"
	);

	support::show(&mut app, &screen, with_box);
	assert_eq!(
		ops(&mut app),
		[
			"Create { node: NodeId(1), kind: Container }",
			"SetProps { node: NodeId(1), props: [Set(Opacity(0.5))] }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		],
		"the next batch gives the card's id to the box, which has none of the card's exit"
	);
}

#[test]
fn a_render_that_removes_nested_elements_deletes_the_outermost_first() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, with_panel);
	app.take_batches();

	support::show(&mut app, &screen, empty);
	assert_eq!(
		ops(&mut app),
		[
			"SetChildren { node: NodeId(0), children: [] }",
			"Delete { node: NodeId(1) }",
			"Delete { node: NodeId(2) }",
			"Delete { node: NodeId(3) }",
		],
		"the host runs the exit of the node deleted first, and lets those after it in it, the overlay \
		 declared in the card among them, go with it"
	);
}
