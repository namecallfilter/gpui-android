use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0 and the row of boxes node 1. Each box and button is in a node of its own,
// and its label follows it; the middle box is node 4, with the box that tracks the handle in it.
const MIDDLE: NodeId = NodeId(4);
const TRACKS_FOCUS: NodeId = NodeId(5);
const TOGGLE: NodeId = NodeId(9);
const FOCUS: NodeId = NodeId(11);
// The box in no display is the last.
const GONE: NodeId = NodeId(15);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn text(node: u32, text: &str) -> String {
	format!("SetProps {{ node: NodeId({node}), props: [Set(Text({text:?}))] }}")
}

#[test]
fn the_toggle_hides_the_middle_box_and_the_handle_in_it_is_focused_where_the_host_says() {
	let mut app = TestApp::new();
	app.update(fixture_visibility::open)
		.expect("the app has no window yet");
	ops(&mut app);

	app.click(TOGGLE);
	assert_eq!(ops(&mut app), [
		format!("SetProps {{ node: {MIDDLE:?}, props: [Set(Hidden(true))] }}"),
		text(
			13,
			"Middle hidden, clicked 0 times, down on 0 times, First clicked 0 times"
		),
		format!("SetProps {{ node: {GONE:?}, props: [Set(Hidden(true))] }}"),
	]);

	app.click(FOCUS);
	assert_eq!(ops(&mut app), [
		text(14, "Middle focused: yes, focused 1 times"),
		format!("Focus {{ node: {TRACKS_FOCUS:?} }}"),
	]);
	app.focus_changed(None);
	assert_eq!(ops(&mut app), [text(
		14,
		"Middle focused: no, focused 1 times"
	)]);

	app.click(TOGGLE);
	assert_eq!(ops(&mut app), [
		format!("SetProps {{ node: {MIDDLE:?}, props: [Reset(Hidden)] }}"),
		text(
			13,
			"Middle shown, clicked 0 times, down on 0 times, First clicked 0 times"
		),
		format!("SetProps {{ node: {GONE:?}, props: [Reset(Hidden)] }}"),
	]);
}
