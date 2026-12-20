use gpui::android::{NodeId, TestApp};
use gpui_android_wire::Batch;

// The root is node 0, each box is in its stage after it, and each has its label in a node of its
// own, which the bordered box's and the framed box's are in the white inside them. Four lines
// follow, and then the "Move" button.
const MOVE: NodeId = NodeId(26);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

#[test]
fn the_boxes_move_with_their_transitions_and_the_app_sends_only_where_they_go() {
	let mut app = TestApp::new();
	app.update(fixture_transition::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	for transition in [
		"Transition { prop: TranslateX, timing: Timing { kind: Tween, duration: 1000.0, x1: 0.42, y1: \
		 0.0, x2: 1.0, y2: 1.0,",
		"Transition { prop: Background, timing: Timing { kind: Tween, duration: 1000.0",
		"Transition { prop: TextColor, timing: Timing { kind: Tween, duration: 1000.0",
		"Transition { prop: Opacity, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: \
		 0.0, x2: 0.0, y2: 0.0, stiffness: 16.0, damping_ratio: 0.4, delay: 0.0 } }",
		"Transition { prop: BorderTopWidth, timing: Timing { kind: Spring",
		"Transition { prop: BorderGapStart, timing: Timing { kind: Spring",
		"Transition { prop: BorderGapLength, timing: Timing { kind: Spring",
	] {
		assert!(
			shown.iter().any(|op| op.contains(transition)),
			"a box moves with {transition}: {shown:#?}"
		);
	}
	let pressed = "Set(Pressed([Background(Rgba(0x3b6ea5ff)), ScaleX(1.25), ScaleY(1.25)]))";
	assert!(
		shown.iter().any(|op| op.contains(pressed)),
		"the pressed box is sent what it shows pressed: {shown:#?}"
	);

	app.click(MOVE);
	let moved = ops(&mut app);
	for target in [
		"Set(TranslateX(Fraction(4.0)))",
		"Set(TranslateX(Dp(160.0)))",
		"Reset(Background)",
		"Set(TextColor(Rgba(0x3b6ea5ff)))",
		"Reset(BorderTopWidth)",
		"Set(BorderGapStart(60.0))",
	] {
		assert!(
			moved.iter().any(|op| op.contains(target)),
			"a box is given where it goes, {target}: {moved:#?}"
		);
	}
	assert!(
		moved.iter().all(|op| !op.contains("Transitions")),
		"the boxes keep their transitions: {moved:#?}"
	);
}
