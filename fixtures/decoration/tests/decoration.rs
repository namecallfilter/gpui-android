use std::collections::HashMap;

use gpui::android::TestApp;
use gpui_android_layout::{Frame, LayoutTree, Size};
use gpui_android_wire::{Batch, NodeId, Op, Prop, PropChange};

#[test]
fn what_is_in_a_box_is_inside_its_border() {
	let mut app = TestApp::new();
	app.update(fixture_decoration::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let [bytes] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");

	let mut tree = LayoutTree::new(1.);
	tree.apply(&batch)
		.expect("the engine sends a well-formed tree");
	let screen = Size {
		width: Some(400.),
		height: Some(800.),
	};
	tree.compute(screen, |_, _| Size {
		width: 10.,
		height: 12.,
	});
	let frames: HashMap<NodeId, Frame> = tree.frames().collect();

	let mut labels = HashMap::new();
	let mut children = HashMap::new();
	for op in batch.ops() {
		match op {
			Op::SetProps { node, props } => {
				for change in props {
					if let PropChange::Set(Prop::Text(label)) = change {
						labels.insert(label, node);
					}
				}
			}
			Op::SetChildren {
				node,
				children: ids,
			} => {
				children.insert(node, ids.collect::<Vec<_>>());
			}
			_ => {}
		}
	}
	let frame = |node: NodeId| {
		let Frame {
			x,
			y,
			width,
			height,
		} = frames[&node];
		[x, y, width, height]
	};

	assert_eq!(
		frame(labels["Border"]),
		[8., 8., 84., 12.],
		"the label is inside the 8 dp border of its box"
	);
	let over = children
		.iter()
		.find(|(_, ids)| ids.first() == Some(&labels["Over"]))
		.map(|(_, ids)| ids[1])
		.expect("a box holds the label \"Over\" and then the box that reaches under its border");
	assert_eq!(
		frame(over),
		[-4., -4., 108., 48.],
		"the box is 10 dp past each edge inside the 6 dp border"
	);
}
