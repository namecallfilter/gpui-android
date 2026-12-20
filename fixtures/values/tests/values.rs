use gpui::android::{NodeId, Settled, TestApp, ValueId};
use gpui_android_wire::Batch;

// The root is node 0, the stage, the scrim, the panel and the bar follow, each with its label after
// it, then the line that counts renders, and then the buttons, each with its label after it.
const PANEL: NodeId = NodeId(4);
const BAR: NodeId = NodeId(6);
const HALF: NodeId = NodeId(11);
const SLIDE: NodeId = NodeId(15);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

#[test]
fn the_scrim_and_the_panel_follow_one_value_that_a_click_moves_without_a_render() {
	let mut app = TestApp::new();
	app.update(fixture_values::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	let create = shown
		.iter()
		.position(|op| op == "CreateValue { value: ValueId(0), number: 0.0, source: Free }")
		.expect("the host is given the value");
	let scrim = shown
		.iter()
		.position(|op| op.starts_with("SetProps { node: NodeId(2),"))
		.expect("the scrim is given its props");
	assert!(
		create < scrim,
		"the value is created before the scrim binds it: {shown:#?}"
	);
	let bound = |node: u32| {
		let prefix = format!("SetProps {{ node: NodeId({node}),");
		shown
			.iter()
			.find(|op| op.starts_with(&prefix))
			.expect("the node is given its props")
			.matches("Bind(Binding { value: ValueId(0)")
			.count()
	};
	assert_eq!(bound(2), 1, "the scrim's opacity follows the value");
	assert_eq!(
		bound(PANEL.0),
		3,
		"the panel's translation, background and visibility follow it"
	);
	assert_eq!(bound(BAR.0), 1, "the bar's width follows it");

	for op in [
		"CreateValue { value: ValueId(1), number: 0.0, source: Looping { period: 1000.0, repeat: \
		 Restart } }",
		"ObserveValue { value: ValueId(1), observed: true }",
	] {
		assert!(shown.iter().any(|shown| shown == op), "{shown:#?}");
	}

	app.click(HALF);
	assert_eq!(ops(&mut app), [
		"SetValue { value: ValueId(0), number: 0.5 }"
	]);
}

#[test]
fn sliding_in_animates_the_value_and_the_app_says_how_the_animation_ended() {
	let mut app = TestApp::new();
	app.update(fixture_values::open)
		.expect("the app has no window yet");
	assert!(ops(&mut app).iter().any(|op| op.contains("\"Slides: 0\"")));

	app.click(SLIDE);
	assert_eq!(ops(&mut app), [
		"AnimateValue { value: ValueId(0), token: 1, target: 1.0, timing: Timing { kind: Tween, \
		 duration: 2000.0, x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }"
	]);

	app.value_settled(ValueId(0), 1, Settled::Completed(1.));
	let shown = ops(&mut app);
	assert!(
		shown
			.iter()
			.any(|op| op.contains("\"Slides: 1, completed at 1.00\"")),
		"{shown:#?}"
	);
}
