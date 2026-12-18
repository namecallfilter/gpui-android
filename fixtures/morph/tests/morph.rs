use gpui::android::{NodeId, TestApp, ValueId};
use gpui_android_wire::{Batch, Mapping, Op, PropChange};

// The root is node 0, the ring's canvas node 1, the shape's canvas node 2 and the canvas that
// follows two values node 3. The line that counts how often the app has woken follows, then the
// "Star", "Shade" and "Block" buttons, each with its label.
const RING: NodeId = NodeId(1);
const SHAPE: NodeId = NodeId(2);
const MIXED: NodeId = NodeId(3);
const STAR: NodeId = NodeId(5);

fn bound(app: &mut TestApp) -> Vec<(NodeId, ValueId, String)> {
	let mut bound = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				let PropChange::Bind(binding) = change else {
					continue;
				};
				let drawn = match binding.mapping {
					Mapping::Drawings(drawings) => {
						let last = drawings
							.intervals()
							.last()
							.expect("drawings have an interval");
						format!("{:?}", last.to)
					}
					Mapping::DrawingGrid(grid) => format!("{:?}", grid.across),
					_ => continue,
				};
				bound.push((node, binding.value, drawn));
			}
		}
	}
	bound
}

#[test]
fn each_canvas_is_bound_to_its_value_and_a_click_on_star_binds_the_shape_s_again() {
	let mut app = TestApp::new();
	app.update(fixture_morph::open)
		.expect("the app has no window yet");
	let opened = bound(&mut app);
	let nodes: Vec<_> = opened
		.iter()
		.map(|&(node, value, _)| (node, value))
		.collect();
	assert_eq!(nodes, [
		(RING, ValueId(0)),
		(SHAPE, ValueId(1)),
		(MIXED, ValueId(2))
	]);
	assert_eq!(
		opened[2].2, "ValueId(1)",
		"the third canvas follows the shape's value too"
	);
	let blue = "Solid(Rgba(0x0000ffff))";
	assert!(
		opened[1].2.contains(blue),
		"the shape ends in the blue triangle: {opened:#?}"
	);

	app.click(STAR);
	let starred = bound(&mut app);
	let gold = "Solid(Rgba(0xffcc00ff))";
	assert!(
		matches!(&starred[..], [(SHAPE, ValueId(1), last)] if last.contains(gold)),
		"only the shape is bound again, to drawings that end in the gold star: {starred:#?}"
	);
}
