//! A native view reaches the host as a node whose view the app's factory of its name makes: on
//! the node's creation, which is again for each new host and for a row that the host let go of.

mod batches;
mod support;

use batches::batches;
use gpui::android::{AttachmentId, Environment, HostEvent, NodeId, TestApp, native_view};
use gpui::prelude::*;
use gpui::{AnyElement, div, px, uniform_list};
use serde::Serialize;

type Build = fn() -> AnyElement;

/// The ops of the batch that shows `build`'s tree.
fn shown(build: Build) -> Vec<String> {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	batches(&mut app).concat()
}

fn player() -> AnyElement {
	wide("player", 320.)
}

/// The view of the factory `name`, `width` dp wide at the ratio of a video.
fn wide(name: &'static str, width: f32) -> AnyElement {
	let mut view = native_view(name).w(px(width));
	view.style().aspect_ratio = Some(16. / 9.);
	view.into_any_element()
}

#[test]
fn a_native_view_is_a_native_view_node_with_its_name_and_its_style() {
	assert_eq!(shown(player), [
		"Create { node: NodeId(0), kind: NativeView }",
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(320.0))), Set(AspectRatio(Some(1.7777778))), \
		 Set(NativeViewName(\"player\"))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_native_view_with_no_name_is_sent_none() {
	assert_eq!(shown(|| native_view("").into_any_element()), [
		"Create { node: NodeId(0), kind: NativeView }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_native_view_that_is_resized_keeps_its_node() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, player);
	app.take_batches();

	support::show(&mut app, &screen, || wide("player", 640.));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(640.0)))] }"
	]]);
}

#[test]
fn a_native_view_given_another_name_is_sent_it() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, player);
	app.take_batches();

	support::show(&mut app, &screen, || wide("camera", 320.));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(NativeViewName(\"camera\"))] }"
	]]);
}

#[derive(Serialize)]
struct Video {
	url: &'static str,
}

/// The `player` view of the video at `url`.
fn video(url: &'static str) -> AnyElement {
	native_view("player")
		.arguments(&Video { url })
		.into_any_element()
}

#[test]
fn a_native_view_is_sent_its_arguments_as_a_json_object() {
	assert_eq!(shown(|| video("a.mp4")), [
		"Create { node: NodeId(0), kind: NativeView }",
		"SetProps { node: NodeId(0), props: [Set(NativeViewName(\"player\")), \
		 Set(NativeViewArguments(\"{\\\"url\\\":\\\"a.mp4\\\"}\"))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_native_view_is_sent_only_arguments_that_changed() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || video("a.mp4"));
	app.take_batches();

	support::show(&mut app, &screen, || video("a.mp4"));
	assert!(
		batches(&mut app).concat().is_empty(),
		"the same arguments are not sent again"
	);

	support::show(&mut app, &screen, || video("b.mp4"));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(NativeViewArguments(\"{\\\"url\\\":\\\"b.mp4\\\"}\"))] }"
	]]);
}

#[test]
#[should_panic(expected = "are a JSON object, not 3")]
fn arguments_that_are_not_a_json_object_panic() {
	let _ = native_view("player").arguments(&3);
}

#[test]
fn a_native_view_with_an_id_keeps_its_node_when_it_moves_among_its_siblings() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(native_view("player").id("player"))
			.child("caption")
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child("caption")
			.child(native_view("player").id("player"))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [NodeId(2), NodeId(1)] }"
	]]);
}

#[test]
fn a_host_that_attaches_later_is_sent_the_native_view_to_make_again() {
	let mut app = TestApp::new();
	app.hold_acknowledgements();
	let screen = support::open(&mut app, player);
	app.take_batches();
	support::show(&mut app, &screen, || wide("player", 640.));

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(0), kind: NativeView }",
			"SetProps { node: NodeId(0), props: [Set(Width(Dp(640.0))), \
			 Set(AspectRatio(Some(1.7777778))), Set(NativeViewName(\"player\"))] }",
			"SetRoot { node: NodeId(0) }",
		]],
		"the host that was destroyed with a batch outstanding never had the larger view"
	);
}

#[test]
fn a_native_view_in_a_row_that_the_host_lets_go_of_is_made_again_when_it_is_asked_for() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		uniform_list("players", 10, |rows, _, _| {
			rows.map(|_| native_view("player").h(px(90.))).collect()
		})
		.into_any_element()
	});
	let list = NodeId(0);
	app.list_range(list, 1, 0..2);
	app.list_range(list, 1, 1..2);
	app.take_batches();

	app.release_row(list, NodeId(1));
	assert_eq!(batches(&mut app), [["Delete { node: NodeId(1) }"]]);

	app.list_range(list, 1, 0..2);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: NativeView }",
		"SetProps { node: NodeId(1), props: [Set(Height(Dp(90.0))), Set(NativeViewName(\"player\"))] }",
		"ListRows { node: NodeId(0), start: 0, rows: [NodeId(1)] }",
	]]);
}

/// The `player` view that the host knows by `trailer`.
fn trailer() -> AnyElement {
	native_view("player").key("trailer").into_any_element()
}

#[test]
fn a_keyed_native_view_moved_into_another_parent_is_a_new_node_with_its_key() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(div().child(trailer()))
			.child(div())
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(div())
			.child(div().child(trailer()))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(1), children: [] }",
		"Create { node: NodeId(4), kind: NativeView }",
		"SetProps { node: NodeId(4), props: [Set(NativeViewName(\"player\")), \
		 Set(NativeViewKey(\"trailer\"))] }",
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }",
		"Delete { node: NodeId(2) }",
	]]);
}

#[test]
fn a_native_view_of_another_key_put_before_a_keyed_one_is_not_given_its_node() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || div().child(trailer()).into_any_element());
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.child(native_view("player").key("ad"))
			.child(trailer())
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(2), kind: NativeView }",
		"SetProps { node: NodeId(2), props: [Set(NativeViewName(\"player\")), \
		 Set(NativeViewKey(\"ad\"))] }",
		"Create { node: NodeId(3), kind: NativeView }",
		"SetProps { node: NodeId(3), props: [Set(NativeViewName(\"player\")), \
		 Set(NativeViewKey(\"trailer\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(2), NodeId(3)] }",
		"Delete { node: NodeId(1) }",
	]]);
}
