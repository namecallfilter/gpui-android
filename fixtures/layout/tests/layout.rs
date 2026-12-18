use std::collections::HashMap;

use gpui::android::TestApp;
use gpui_android_layout::{Frame, LayoutTree, Size};
use gpui_android_wire::{Batch, NodeId, Op, Prop, PropChange};

#[test]
fn each_box_is_laid_out_where_its_styles_place_it() {
	let mut app = TestApp::new();
	app.update(fixture_layout::open)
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
	let mut parents = HashMap::new();
	for op in batch.ops() {
		match op {
			Op::SetProps { node, props } => {
				for change in props {
					if let PropChange::Set(Prop::Text(label)) = change {
						labels.insert(label, node);
					}
				}
			}
			Op::SetChildren { node, children } => {
				for child in children {
					parents.insert(child, node);
				}
			}
			_ => {}
		}
	}
	let frame = |label: &str| {
		let Frame {
			x,
			y,
			width,
			height,
		} = frames[&parents[&labels[label]]];
		[x, y, width, height]
	};

	assert_eq!(
		["A1", "A2", "A3"].map(frame),
		[[0., 0., 60., 60.], [70., 0., 60., 60.], [0., 80., 60., 60.]],
		"two boxes and a gap fit the row, and the third is on the next line, a gap below"
	);
	assert_eq!(
		["B1", "B2"].map(frame),
		[[0., 20., 20., 20.], [180., 20., 20., 20.]],
		"the boxes are at the ends of the row and in the middle across it"
	);
	assert_eq!(
		frame("C"),
		[80., 10., 40., 40.],
		"the auto margins put the box in the middle of its row"
	);
	assert_eq!(
		frame("D"),
		[0., 0., 120., 30.],
		"the box is kept to its largest width and its smallest height"
	);
	assert_eq!(
		frame("E"),
		[8., 330., 80., 40.],
		"the box is half as high as it is wide, below the boxes before it"
	);
	assert_eq!(
		["F1", "F2"].map(frame),
		[[0., 0., 20., 20.], [170., 35., 20., 20.]],
		"the absolute box is at its insets from its parent's corner, and takes no room from the box \
		 before it"
	);
	assert_eq!(
		["I1", "I2", "I3", "I4"].map(frame),
		[
			[0., 0., 130., 20.],
			[140., 0., 60., 20.],
			[0., 30., 60., 20.],
			[140., 30., 60., 20.]
		],
		"the columns share what the gaps leave, the first box spans two of them, and the last starts \
		 at the line before the grid's end"
	);
}
