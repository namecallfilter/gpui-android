//! A host is sent batches only while it is attached and ready for one, and a host that attaches
//! later is sent the whole screen.

mod support;

use std::thread;

use gpui::android::{AttachmentId, BatchSeq, Environment, HostEvent, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, Entity, div};
use gpui_android_wire::{Batch, Header};
use support::{Screen, open, show};

/// The header and ops of the one batch submitted since the last call.
fn batch(app: &mut TestApp) -> (Header, Vec<String>) {
	let batches = app.take_batches();
	let [bytes] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let ops = batch.ops().map(|op| format!("{op:?}")).collect();
	(batch.header(), ops)
}

fn header(attachment: u32, seq: u32) -> Header {
	Header {
		attachment: AttachmentId(attachment),
		seq: BatchSeq(seq),
	}
}

fn applied(attachment: u32, seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(attachment),
		seq: BatchSeq(seq),
	}
}

fn attached(attachment: u32) -> HostEvent {
	HostEvent::Attached {
		attachment: AttachmentId(attachment),
		window: None,
		environment: Environment::default(),
	}
}

fn detached(attachment: u32) -> HostEvent {
	HostEvent::Detached {
		attachment: AttachmentId(attachment),
	}
}

fn label_a() -> AnyElement {
	div().child("a").into_any_element()
}

fn label_b() -> AnyElement {
	div().child("b").into_any_element()
}

fn label_c() -> AnyElement {
	div().child("c").into_any_element()
}

/// A screen whose nodes are not numbered in tree order: node 1 was replaced by node 3.
fn open_renumbered(app: &mut TestApp) -> Entity<Screen> {
	let screen = open(app, || div().children(["a", "b"]).into_any_element());
	show(app, &screen, replaced);
	screen
}

fn replaced() -> AnyElement {
	div().child(div()).child("b").into_any_element()
}

#[test]
fn nothing_is_rendered_with_no_host_and_the_next_host_is_sent_the_screen_as_it_is_then() {
	let mut app = TestApp::new();
	let screen = open(&mut app, label_a);
	app.take_batches();

	app.send(detached(1));
	show(&mut app, &screen, label_b);
	show(&mut app, &screen, label_c);
	assert!(
		app.take_batches().is_empty(),
		"there is no host to send a batch to"
	);

	app.send(attached(2));
	let (first, ops) = batch(&mut app);
	assert_eq!(first, header(2, 1), "a host's batches are numbered from 1");
	assert_eq!(
		ops,
		[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: Text }",
			"SetProps { node: NodeId(1), props: [Set(Text(\"c\"))] }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
			"SetSystemBarIcons { node: NodeId(0), status: Some(Dark), navigation: Some(Dark) }",
		],
		"the screen is rendered once and built as it is, not as the last host saw it"
	);
}

#[test]
fn changes_made_while_a_batch_is_outstanding_go_out_as_one_batch_when_it_is_applied() {
	let mut app = TestApp::new();
	app.hold_acknowledgements();
	let screen = open(&mut app, label_a);
	assert_eq!(batch(&mut app).0, header(1, 1));

	show(&mut app, &screen, label_b);
	show(&mut app, &screen, label_c);
	assert!(
		app.take_batches().is_empty(),
		"the host has not applied the first batch"
	);

	app.send(applied(1, 1));
	let (second, ops) = batch(&mut app);
	assert_eq!(second, header(1, 2));
	assert_eq!(
		ops,
		["SetProps { node: NodeId(1), props: [Set(Text(\"c\"))] }"],
		"the screen was rendered once, as it is now"
	);

	app.send(applied(1, 2));
	assert!(
		app.take_batches().is_empty(),
		"nothing changed while the second batch was outstanding"
	);
}

#[test]
fn a_host_that_attaches_later_is_sent_what_a_first_host_would_be() {
	let mut first_host = TestApp::new();
	open(&mut first_host, replaced);
	let (_, expected) = batch(&mut first_host);

	let mut app = TestApp::new();
	open_renumbered(&mut app);
	app.take_batches();
	app.send(attached(2));

	let (snapshot, ops) = batch(&mut app);
	assert_eq!(snapshot, header(2, 1));
	assert_eq!(
		ops, expected,
		"the nodes are numbered as in a first render, whatever ids they had before"
	);
}

#[test]
fn a_host_that_attaches_to_a_changed_screen_is_not_sent_the_nodes_the_change_removed() {
	let mut first_host = TestApp::new();
	open(&mut first_host, label_a);
	let (_, expected) = batch(&mut first_host);

	let mut app = TestApp::new();
	let screen = open(&mut app, || {
		div()
			.child(div().children(["x", "y"]))
			.child("z")
			.into_any_element()
	});
	app.take_batches();
	app.send(detached(1));
	show(&mut app, &screen, label_a);
	app.send(attached(2));

	assert_eq!(batch(&mut app).1, expected);
}

#[test]
fn changes_after_a_snapshot_name_the_nodes_by_their_new_ids() {
	let mut app = TestApp::new();
	let screen = open_renumbered(&mut app);
	app.send(attached(2));
	app.take_batches();

	show(&mut app, &screen, || {
		div().child(div()).child("c").into_any_element()
	});
	let (second, ops) = batch(&mut app);
	assert_eq!(second, header(2, 2));
	assert_eq!(
		ops,
		["SetProps { node: NodeId(2), props: [Set(Text(\"c\"))] }"],
		"the text was node 2 before the snapshot too, but node 1 is now the container"
	);

	show(&mut app, &screen, || {
		div().child(div()).child("c").child("d").into_any_element()
	});
	assert_eq!(
		batch(&mut app).1[0],
		"Create { node: NodeId(3), kind: Text }",
		"no id below the snapshot's is free"
	);
}

#[test]
fn a_host_destroyed_with_a_batch_outstanding_does_not_hold_up_the_next_host() {
	let mut app = TestApp::new();
	app.hold_acknowledgements();
	let screen = open(&mut app, label_a);
	app.take_batches();
	show(&mut app, &screen, label_b);

	app.send(detached(1));
	app.send(attached(2));
	let (snapshot, ops) = batch(&mut app);
	assert_eq!(snapshot, header(2, 1));
	assert_eq!(
		ops[2], "SetProps { node: NodeId(1), props: [Set(Text(\"b\"))] }",
		"the change the first host never got is in the new host's first batch"
	);
}

#[test]
fn an_acknowledgement_from_a_host_that_was_replaced_is_dropped() {
	let mut app = TestApp::new();
	app.hold_acknowledgements();
	let screen = open(&mut app, label_a);
	app.send(attached(2));
	app.take_batches();

	show(&mut app, &screen, label_b);
	app.send(applied(1, 1));
	assert!(
		app.take_batches().is_empty(),
		"the first host's acknowledgement is not the second host's"
	);
	app.send(detached(1));
	app.send(applied(2, 1));
	assert_eq!(
		batch(&mut app).0,
		header(2, 2),
		"the first host detaching did not detach the second"
	);
}

/// How many elements deep [`deep`] nests its text.
const DEPTH: usize = 64;

/// The text in [`DEPTH`] elements, each in the one before.
fn deep() -> AnyElement {
	let mut element = div().child("deep").into_any_element();
	for _ in 1..DEPTH {
		element = div().child(element).into_any_element();
	}
	element
}

#[test]
fn a_deep_screen_is_built_and_sent_whole_to_a_host_that_attaches_later_in_a_mebibyte_of_stack() {
	// Windows gives a main thread 1 MiB of stack, and Android's app thread has Rust's default,
	// 2 MiB. The engine builds a screen and sends it to a host by recursing once for each level of
	// the tree, and a debug build takes a few kilobytes of stack for each and some more for the
	// node at the bottom, about half of this thread's stack in all. A level or a node that takes
	// much more stack than it does now overflows it, which aborts the test binary.
	let sent = thread::Builder::new()
		.stack_size(1 << 20)
		.spawn(|| {
			let mut app = TestApp::new();
			open(&mut app, deep);
			app.take_batches();
			app.send(detached(1));
			app.send(attached(2));
			batch(&mut app).1
		})
		.expect("the test can start a thread")
		.join()
		.expect("the thread that sends the screen does not panic");
	let created = sent.iter().filter(|op| op.starts_with("Create")).count();
	assert_eq!(created, DEPTH + 1, "each element's node and the text's");
}

#[test]
fn a_host_that_attaches_before_the_window_opens_is_sent_it_when_it_does() {
	let mut app = TestApp::new();
	app.send(attached(2));
	assert!(app.take_batches().is_empty(), "there is no window yet");

	open(&mut app, label_a);
	let (first, ops) = batch(&mut app);
	assert_eq!(first, header(2, 1));
	assert_eq!(
		ops.len(),
		6,
		"two nodes, the text, the child list, the root, the system bars' icons"
	);
}

#[test]
#[should_panic(expected = "the host reported a batch applied that is not the one outstanding")]
fn an_acknowledgement_of_a_batch_that_is_not_outstanding_is_a_host_bug() {
	let mut app = TestApp::new();
	app.hold_acknowledgements();
	open(&mut app, label_a);
	app.send(applied(1, 2));
}
