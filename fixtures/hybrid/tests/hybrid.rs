use fixture_hybrid::GAP;
use gpui::android::{NodeId, TestApp};
use gpui_android_layout::{Frame, LayoutTree, Size};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn frames(compose_height: f32) -> (Frame, Frame) {
	let mut app = TestApp::new();
	app.update(fixture_hybrid::open)
		.expect("the app has no window yet");
	let mut tree = LayoutTree::new(1.);
	let mut compose = None;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		tree.apply(&batch)
			.expect("the engine sends a well-formed tree");
		for op in batch.ops() {
			if let Op::SetProps { node, mut props } = op
				&& props.any(|change| {
					matches!(change, PropChange::Set(Prop::NativeViewName("compose")))
				}) {
				compose = Some(node);
			}
		}
	}
	let compose = compose.expect("the app shows the Compose view");
	let screen = Size {
		width: Some(400.),
		height: Some(800.),
	};
	tree.compute(screen, |node, _| Size {
		width: 120.,
		height: if node == compose { compose_height } else { 20. },
	});
	let frame = |wanted: NodeId| {
		tree.frames()
			.find(|&(node, _)| node == wanted)
			.map(|(_, frame)| frame)
			.expect("each node is laid out")
	};
	(frame(compose), frame(NodeId(compose.0 + 1)))
}

#[test]
fn the_compose_view_is_as_wide_as_the_screen_inside_the_padding_and_as_high_as_it_measures() {
	for height in [40., 90.] {
		let (compose, below) = frames(height);
		assert_eq!(
			(compose.x, compose.y, compose.width, compose.height),
			(16., 16. + 20. + GAP, 368., height),
		);
		assert_eq!(
			below.y,
			compose.y + height + GAP,
			"the text under it follows it"
		);
	}
}
