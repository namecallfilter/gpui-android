//! A live text's changes reach the nodes that show it as their text alone, with no render of the
//! views that show it, and a node stops following a live text once it is removed or shows another.

mod batches;

use batches::batches;
use gpui::android::{
	AccessibleElement, AttachmentId, BatchSeq, Environment, HostEvent, LiveText, NodeId, TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Entity, FontWeight, SharedString, Window, WindowOptions, div, px, red,
	uniform_list, white,
};
use gpui_android_wire::Batch;

/// What was submitted when no batch was.
const NO_BATCHES: [[&str; 0]; 0] = [];

/// Shows what `build` makes of it, and counts its renders.
struct Screen {
	texts: Vec<LiveText>,
	build: fn(&Screen) -> AnyElement,
	/// Whether the render reads the first text.
	reads: bool,
	renders: usize,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		if self.reads {
			let _ = self.texts[0].get(cx);
		}
		(self.build)(self)
	}
}

/// Opens the window called `name` with a screen in it that shows what `build` makes of `texts`.
fn open_in(
	app: &mut TestApp, name: Option<&'static str>, texts: Vec<LiveText>,
	build: fn(&Screen) -> AnyElement,
) -> Entity<Screen> {
	app.update(|cx| {
		let screen = cx.new(|_| Screen {
			texts,
			build,
			reads: false,
			renders: 0,
		});
		let root = screen.clone();
		let options = WindowOptions {
			name: name.map(SharedString::from),
		};
		cx.open_window(options, |_, _| root)
			.expect("no window has that name yet");
		screen
	})
}

/// Opens a window that shows what `build` makes of a live text for each of `texts`, and takes
/// the batches that build it.
fn open(
	app: &mut TestApp, texts: &[&'static str], build: fn(&Screen) -> AnyElement,
) -> (Entity<Screen>, Vec<LiveText>) {
	let live: Vec<LiveText> =
		app.update(|cx| texts.iter().map(|&text| LiveText::new(text, cx)).collect());
	let screen = open_in(app, None, live.clone(), build);
	app.take_batches();
	(screen, live)
}

/// The ops that build what `build` makes of no texts on a first host.
fn first_batch(build: fn(&Screen) -> AnyElement) -> Vec<String> {
	let mut app = TestApp::new();
	open_in(&mut app, None, Vec::new(), build);
	batches(&mut app).concat()
}

fn set(app: &mut TestApp, text: &LiveText, to: &'static str) {
	app.update(|cx| text.set(to, cx));
}

fn renders(app: &mut TestApp, screen: &Entity<Screen>) -> usize {
	app.update(|cx| screen.read(cx).renders)
}

/// Has the screen show what `build` makes of it from the next render on.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn(&Screen) -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
}

fn rerender(app: &mut TestApp, screen: &Entity<Screen>) {
	app.update(|cx| screen.update(cx, |_, cx| cx.notify()));
}

/// Has the screen read its first text from its next render on, which comes now and sends nothing.
fn read_first(app: &mut TestApp, screen: &Entity<Screen>) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.reads = true;
			cx.notify();
		});
	});
	assert_eq!(batches(app), NO_BATCHES);
}

/// The first text, in a box.
fn boxed(screen: &Screen) -> AnyElement {
	div().child(screen.texts[0].clone()).into_any_element()
}

/// `text` in a box that has a style of its own and gives its text one.
fn styled(text: impl IntoElement) -> AnyElement {
	div()
		.p_2()
		.bg(white())
		.text_color(red())
		.text_size(px(20.))
		.font_weight(FontWeight::BOLD)
		.child(text)
		.into_any_element()
}

fn attached(attachment: u32, window: Option<&'static str>) -> HostEvent {
	HostEvent::Attached {
		attachment: AttachmentId(attachment),
		window: window.map(SharedString::from),
		environment: Environment::default(),
	}
}

/// The host and the ops of each batch submitted since the last call.
fn sent(app: &mut TestApp) -> Vec<(AttachmentId, Vec<String>)> {
	let batches = app.take_batches();
	let batches = batches.iter().map(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		let ops = batch.ops().map(|op| format!("{op:?}")).collect();
		(batch.header().attachment, ops)
	});
	batches.collect()
}

#[test]
fn a_change_sets_the_text_of_its_node_alone_with_no_render() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);

	set(&mut app, &texts[0], "0:01");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }"
	]]);
	set(&mut app, &texts[0], "");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Text)] }"
	]]);
	assert_eq!(
		renders(&mut app, &screen),
		1,
		"only the first render shows the screen"
	);
	assert_eq!(app.update(|cx| texts[0].get(cx)), "");
}

#[test]
fn setting_the_text_a_live_text_has_sends_nothing() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);
	read_first(&mut app, &screen);

	set(&mut app, &texts[0], "0:00");
	assert_eq!(batches(&mut app), NO_BATCHES);
	assert_eq!(
		renders(&mut app, &screen),
		2,
		"a view that reads the text is not rendered again"
	);
}

#[test]
fn every_node_that_shows_a_live_text_is_given_its_change_in_one_batch() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["3"], |screen| {
		let unread = &screen.texts[0];
		div()
			.child(unread.clone())
			.child(div().child(unread.clone()))
			.into_any_element()
	});

	set(&mut app, &texts[0], "4");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"4\"))] }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"4\"))] }",
	]]);
	assert_eq!(renders(&mut app, &screen), 1);
}

#[test]
fn a_removed_node_no_longer_follows_its_live_text() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);

	show(&mut app, &screen, |_| div().into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);
	set(&mut app, &texts[0], "0:01");
	assert_eq!(batches(&mut app), NO_BATCHES);

	show(&mut app, &screen, boxed);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]]);
}

#[test]
fn a_row_that_the_host_lets_go_of_no_longer_follows_its_live_text() {
	const LIST: NodeId = NodeId(1);
	let mut app = TestApp::new();
	let (_, texts) = open(&mut app, &["new"], |screen| {
		let text = screen.texts[0].clone();
		let rows = uniform_list("rows", 3, move |rows, _, _| {
			let texts: Vec<LiveText> = rows.map(|_| text.clone()).collect();
			texts
		});
		div().child(rows).into_any_element()
	});
	app.list_range(LIST, 1, 0..3);
	app.list_range(LIST, 1, 1..3);
	app.take_batches();

	app.release_row(LIST, NodeId(2));
	assert_eq!(batches(&mut app), NO_BATCHES);
	set(&mut app, &texts[0], "read");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"read\"))] }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"read\"))] }",
		"Delete { node: NodeId(2) }",
	]]);
}

#[test]
fn the_text_styles_and_the_styles_around_a_live_text_stay_as_it_changes() {
	let mut app = TestApp::new();
	let texts: Vec<LiveText> = app.update(|cx| vec![LiveText::new("0:00", cx)]);
	let screen = open_in(&mut app, None, texts.clone(), |screen| {
		styled(screen.texts[0].clone())
	});
	assert_eq!(
		batches(&mut app).concat(),
		first_batch(|_| styled("0:00")),
		"a live text is sent as a string with its text is"
	);

	set(&mut app, &texts[0], "0:01");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }"
	]]);
	rerender(&mut app, &screen);
	assert_eq!(
		batches(&mut app),
		NO_BATCHES,
		"the node's props are as a render makes them"
	);
	assert_eq!(renders(&mut app, &screen), 2);
}

#[test]
fn a_render_keeps_the_node_and_it_follows_the_live_text_it_is_given() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["a", "b"], boxed);

	rerender(&mut app, &screen);
	assert_eq!(batches(&mut app), NO_BATCHES);
	set(&mut app, &texts[0], "a1");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"a1\"))] }"
	]]);

	set(&mut app, &texts[1], "b1");
	assert_eq!(batches(&mut app), NO_BATCHES, "no node shows `b`");
	show(&mut app, &screen, |screen| {
		div().child(screen.texts[1].clone()).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"b1\"))] }"
	]]);
	set(&mut app, &texts[0], "a2");
	assert_eq!(batches(&mut app), NO_BATCHES, "the node shows `b` now");
	set(&mut app, &texts[1], "b2");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"b2\"))] }"
	]]);

	show(&mut app, &screen, |_| {
		div().child("fixed").into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"fixed\"))] }"
	]]);
	set(&mut app, &texts[1], "b3");
	assert_eq!(batches(&mut app), NO_BATCHES, "the node shows a string now");
}

#[test]
fn a_change_in_the_turn_of_a_render_that_shows_it_is_sent_once() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);

	app.update(|cx| {
		texts[0].set("0:01", cx);
		screen.update(cx, |_, cx| cx.notify());
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }"
	]]);
}

#[test]
fn a_view_that_reads_a_live_text_is_rendered_again_when_it_changes() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);
	read_first(&mut app, &screen);

	set(&mut app, &texts[0], "0:01");
	assert_eq!(renders(&mut app, &screen), 3);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }"
	]]);
}

#[test]
fn changes_made_while_a_batch_is_outstanding_go_out_as_the_last_of_them() {
	let mut app = TestApp::new();
	let (_, texts) = open(&mut app, &["0"], boxed);
	app.hold_acknowledgements();
	set(&mut app, &texts[0], "1");
	assert_eq!(batches(&mut app).len(), 1);

	set(&mut app, &texts[0], "2");
	set(&mut app, &texts[0], "3");
	assert_eq!(batches(&mut app), NO_BATCHES);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"3\"))] }"
	]]);
}

#[test]
fn a_host_that_attaches_later_is_sent_the_text_as_it_is_then() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], |screen| {
		div()
			.child(div())
			.child(styled(screen.texts[0].clone()))
			.into_any_element()
	});
	show(&mut app, &screen, |screen| {
		div()
			.child(styled(screen.texts[0].clone()))
			.into_any_element()
	});
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	set(&mut app, &texts[0], "0:05");
	app.take_batches();

	app.send(attached(2, None));
	let first = first_batch(|_| div().child(styled("0:05")).into_any_element());
	assert_eq!(
		batches(&mut app).concat(),
		first,
		"the host is sent the text, as the tree is renumbered"
	);
	set(&mut app, &texts[0], "0:06");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"0:06\"))] }"
	]]);
}

#[test]
fn a_live_text_in_two_windows_changes_in_both() {
	let mut app = TestApp::new();
	let (left, texts) = open(&mut app, &["0:00"], boxed);
	let right = open_in(&mut app, Some("right"), texts.clone(), |screen| {
		div()
			.child(div())
			.child(screen.texts[0].clone())
			.into_any_element()
	});
	app.send(attached(2, Some("right")));
	app.take_batches();

	set(&mut app, &texts[0], "0:01");
	let mut sent = sent(&mut app);
	sent.sort_by_key(|(attachment, _)| attachment.0);
	assert_eq!(sent, [
		(AttachmentId(1), vec![
			"SetProps { node: NodeId(1), props: [Set(Text(\"0:01\"))] }".to_owned()
		]),
		(AttachmentId(2), vec![
			"SetProps { node: NodeId(2), props: [Set(Text(\"0:01\"))] }".to_owned()
		]),
	]);
	assert_eq!(renders(&mut app, &left), 1);
	assert_eq!(renders(&mut app, &right), 1);
}

fn label(app: &mut TestApp, text: &LiveText, to: &'static str) {
	app.update(|cx| text.set_accessibility_label(to, cx));
}

fn set_labelled(app: &mut TestApp, text: &LiveText, to: &'static str, label: &'static str) {
	app.update(|cx| {
		text.set(to, cx);
		text.set_accessibility_label(label, cx);
	});
}

#[test]
fn a_text_and_its_label_set_together_go_out_in_one_set_props_with_no_render() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["2.3s"], boxed);

	set_labelled(&mut app, &texts[0], "2.4s", "2.4 seconds behind");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"2.4s\")), Set(AccessibilityLabel(\"2.4 seconds behind\"))] }"
	]]);
	set_labelled(&mut app, &texts[0], "2.5s", "2.5 seconds behind");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"2.5s\")), Set(AccessibilityLabel(\"2.5 seconds behind\"))] }"
	]]);
	assert_eq!(renders(&mut app, &screen), 1);
}

#[test]
fn setting_the_text_and_label_a_live_text_has_sends_nothing() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["2.3s"], boxed);
	set_labelled(&mut app, &texts[0], "2.3s", "2.3 seconds behind");
	app.take_batches();
	read_first(&mut app, &screen);

	set_labelled(&mut app, &texts[0], "2.3s", "2.3 seconds behind");
	assert_eq!(batches(&mut app), NO_BATCHES);
	assert_eq!(renders(&mut app, &screen), 2);
}

#[test]
fn a_label_changes_alone_and_stays_as_the_text_changes_until_it_is_cleared() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["3"], boxed);
	read_first(&mut app, &screen);

	label(&mut app, &texts[0], "3 unread");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(AccessibilityLabel(\"3 unread\"))] }"
	]]);
	assert_eq!(
		renders(&mut app, &screen),
		2,
		"a view that reads the text is not rendered for its label"
	);
	set(&mut app, &texts[0], "4");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"4\"))] }"
	]]);
	label(&mut app, &texts[0], "");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(AccessibilityLabel)] }"
	]]);
}

#[test]
fn a_node_is_created_with_the_label_and_a_render_keeps_it() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], |_| div().into_any_element());
	label(&mut app, &texts[0], "no time");
	assert_eq!(batches(&mut app), NO_BATCHES, "no node shows the text");

	show(&mut app, &screen, boxed);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:00\")), Set(AccessibilityLabel(\"no time\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
	]]);
	rerender(&mut app, &screen);
	assert_eq!(
		batches(&mut app),
		NO_BATCHES,
		"the node's props are as a render makes them"
	);
}

#[test]
fn a_node_given_another_text_takes_its_label_or_none() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["a", "b"], boxed);
	label(&mut app, &texts[0], "label a");
	app.take_batches();

	show(&mut app, &screen, |screen| {
		div().child(screen.texts[1].clone()).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"b\")), Reset(AccessibilityLabel)] }"
	]]);
	label(&mut app, &texts[0], "label a2");
	assert_eq!(batches(&mut app), NO_BATCHES, "the node shows `b` now");

	show(&mut app, &screen, boxed);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"a\")), Set(AccessibilityLabel(\"label a2\"))] }"
	]]);
	show(&mut app, &screen, |_| {
		div().child("fixed").into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"fixed\")), Reset(AccessibilityLabel)] }"
	]]);
	label(&mut app, &texts[0], "label a3");
	assert_eq!(batches(&mut app), NO_BATCHES, "the node shows a string now");
}

#[test]
fn a_removed_node_no_longer_follows_its_label() {
	let mut app = TestApp::new();
	let (screen, texts) = open(&mut app, &["0:00"], boxed);

	show(&mut app, &screen, |_| div().into_any_element());
	app.take_batches();
	label(&mut app, &texts[0], "no time");
	assert_eq!(batches(&mut app), NO_BATCHES);
}

#[test]
fn a_host_that_attaches_later_is_sent_the_label_as_it_is_then() {
	let mut app = TestApp::new();
	let (_, texts) = open(&mut app, &["0:00"], boxed);
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	set_labelled(&mut app, &texts[0], "0:05", "5 seconds");
	app.take_batches();

	app.send(attached(2, None));
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"0:05\")), Set(AccessibilityLabel(\"5 seconds\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
	label(&mut app, &texts[0], "6 seconds");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(AccessibilityLabel(\"6 seconds\"))] }"
	]]);
}

#[test]
fn a_label_on_the_box_around_a_live_text_is_left_to_the_box() {
	let mut app = TestApp::new();
	let (_, texts) = open(&mut app, &["2.3s"], |screen| {
		div()
			.accessibility(|a| a.label("Lap time"))
			.child(screen.texts[0].clone())
			.into_any_element()
	});

	label(&mut app, &texts[0], "2.3 seconds");
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(AccessibilityLabel(\"2.3 seconds\"))] }"
	]]);
}
