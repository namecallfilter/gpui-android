use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0, and the row of the shape's and the spring's canvases node 1, with the shape's
// canvas node 2 and the spring's node 3. The box and its canvas follow, then the tile's canvas, the
// line that counts how often the app has woken, and then the "Turn", "Block", "Star", "Stretch",
// "Grow", "Shift", "Snap", "Shrink" and "Space" buttons, each with its label.
const SHAPE: NodeId = NodeId(2);
const STAR: NodeId = NodeId(12);
const SPACE: NodeId = NodeId(24);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

#[test]
fn the_canvases_move_their_drawings_and_the_app_sends_only_the_new_one() {
	let mut app = TestApp::new();
	app.update(fixture_shapes::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	let transition = "Set(Transitions([Transition { prop: DisplayList, timing: Timing { kind: \
	                  Tween, duration: 2000.0, x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0, stiffness: 0.0, \
	                  damping_ratio: 0.0, delay: 0.0 } }]))";
	assert_eq!(
		shown.iter().filter(|op| op.contains(transition)).count(),
		3,
		"the shape's, the box's and the tile's canvases move their drawings: {shown:#?}"
	);

	app.click(STAR);
	let starred = ops(&mut app);
	assert_eq!(starred.len(), 1, "{starred:#?}");
	assert!(
		starred[0].starts_with(&format!(
			"SetProps {{ node: {SHAPE:?}, props: [Set(DisplayList(DisplayList {{ width: 100.0, \
			 height: 100.0, commands: [Fill {{ rule: EvenOdd, paint: Solid(Rgba(0xffcc00ff))"
		)),
		"{starred:#?}"
	);
}

#[test]
fn a_click_on_space_adds_a_node_with_no_props() {
	let mut app = TestApp::new();
	app.update(fixture_shapes::open)
		.expect("the app has no window yet");
	ops(&mut app);

	app.click(SPACE);
	let spaced = ops(&mut app);
	let [created, children] = &spaced[..] else {
		panic!("a click on Space creates a node and sets the root's children: {spaced:#?}");
	};
	assert_eq!(created, "Create { node: NodeId(26), kind: Container }");
	assert!(
		children.starts_with("SetChildren { node: NodeId(0), "),
		"{children}"
	);
}
