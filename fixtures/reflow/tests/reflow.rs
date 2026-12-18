use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn button(ops: &[String], label: &str) -> NodeId {
	let node = |op: &str, before: &str| -> u32 {
		let id = op.split_once(before).expect("the op names the node").1;
		let id = id
			.split_once(')')
			.expect("a node id ends in a parenthesis")
			.0;
		id.parse().expect("a node id is a number")
	};
	let text = format!("Set(Text(\"{label}\"))");
	let text = ops.iter().find(|op| op.contains(&text));
	let text = node(text.expect("a node shows the label"), "node: NodeId(");
	let children = format!("children: [NodeId({text})]");
	let parent = ops.iter().find(|op| op.contains(&children));
	NodeId(node(
		parent.expect("the label is in a button"),
		"node: NodeId(",
	))
}

#[test]
fn the_boxes_have_their_transitions_and_a_click_gives_a_box_only_its_new_layout() {
	let mut app = TestApp::new();
	app.update(fixture_reflow::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	for transition in [
		"Transition { prop: Width, timing: Timing { kind: Tween, duration: 3000.0",
		"Transition { prop: Height, timing: Timing { kind: Tween, duration: 3000.0",
		"Transition { prop: PaddingLeft, timing: Timing { kind: Tween, duration: 3000.0",
		"Transition { prop: MarginLeft, timing: Timing { kind: Spring",
		"Transition { prop: ColumnGap, timing: Timing { kind: Spring",
	] {
		assert!(
			shown.iter().any(|op| op.contains(transition)),
			"a box moves with {transition}: {shown:#?}"
		);
	}
	assert!(
		shown
			.iter()
			.any(|op| op
				.contains("Set(Pressed([PaddingTop(Dp(12.0)), PaddingLeft(Fraction(0.05))]))")),
		"the padded box is sent its padding while it is pressed: {shown:#?}"
	);

	for (label, change) in [
		("Wide", "Set(Width(Dp(200.0)))"),
		("Half", "Set(Width(Fraction(0.5)))"),
		("Auto", "Reset(Width)"),
	] {
		app.click(button(&shown, label));
		let changed = ops(&mut app);
		assert!(
			changed
				.iter()
				.any(|op| op.contains(&format!("props: [{change}]"))),
			"{label} gives the first box {change} and nothing else: {changed:#?}"
		);
		assert!(
			changed.iter().all(|op| !op.contains("Transitions")),
			"the box keeps its transitions: {changed:#?}"
		);
	}
}
