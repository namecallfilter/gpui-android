use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0, and the nine lines are nodes 1 to 9. The buttons are in a row, node 10,
// each in a node of its own that its label follows. The first page opened is node 33 and the
// second node 35.
const ROOT: NodeId = NodeId(0);
const OPEN: NodeId = NodeId(11);
const GUARD: NodeId = NodeId(13);
const SECOND_PAGE: NodeId = NodeId(35);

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
fn back_closes_the_last_page_opened_and_the_guard_asks_before_it_leaves() {
	let mut app = TestApp::new();
	app.update(fixture_back::open)
		.expect("the app has no window yet");
	app.click(OPEN);
	app.click(OPEN);
	let opened = ops(&mut app);
	assert!(
		opened.iter().any(|op| {
			op.starts_with(&format!("SetProps {{ node: {SECOND_PAGE:?},"))
				&& op.ends_with("Set(BackHandler(Some(2)))] }")
		}),
		"{opened:?}"
	);

	app.back(SECOND_PAGE, false);
	assert_eq!(ops(&mut app), [
		text(1, "Pages: 1"),
		text(2, "Last back: page 2 at once"),
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2), NodeId(3), NodeId(4), NodeId(5), NodeId(6), NodeId(7), NodeId(8), NodeId(9), NodeId(10), NodeId(33)] }".to_owned(),
		format!("Delete {{ node: {SECOND_PAGE:?} }}"),
		"Delete { node: NodeId(36) }".to_owned(),
	]);

	app.click(GUARD);
	assert_eq!(ops(&mut app), [
		format!("SetProps {{ node: {ROOT:?}, props: [Set(BackHandler(Some(3)))] }}"),
		text(3, "Guard: on"),
	]);
	app.back(ROOT, true);
	assert_eq!(ops(&mut app), [
		text(2, "Last back: guard gesture"),
		text(3, "Guard: back again leaves"),
	]);
	app.back(ROOT, false);
	assert_eq!(ops(&mut app), [format!(
		"FinishActivity {{ node: {ROOT:?} }}"
	)]);
}
