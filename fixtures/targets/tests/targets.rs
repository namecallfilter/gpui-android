use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn props(bytes: &[u8]) -> Vec<(NodeId, Vec<Prop<'_>>)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut nodes = Vec::new();
	for op in batch.ops() {
		if let Op::SetProps { node, props } = op {
			let set = props.filter_map(|change| match change {
				PropChange::Set(prop) => Some(prop),
				_ => None,
			});
			nodes.push((node, set.collect()));
		}
	}
	nodes
}

#[test]
fn each_box_takes_touches_in_a_box_48_dp_square_and_a_click_on_one_counts() {
	let mut app = TestApp::new();
	app.update(fixture_targets::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [opened] = batches.as_slice() else {
		panic!("expected one batch");
	};
	let nodes = props(opened);
	let boxes: Vec<_> = nodes
		.iter()
		.filter(|(_, props)| props.contains(&Prop::TouchTarget(48.)))
		.collect();
	assert_eq!(boxes.len(), 6, "each box takes touches in a box: {nodes:?}");
	let (small, _) = boxes
		.iter()
		.find(|(_, props)| props.contains(&Prop::AccessibilityLabel("Small")))
		.expect("a box is labelled Small");

	app.click(*small);
	let batches = app.take_batches();
	assert!(
		batches.iter().any(|bytes| props(bytes)
			.iter()
			.any(|(_, props)| props.contains(&Prop::Text("Small: 1")))),
		"the click counts"
	);
}
