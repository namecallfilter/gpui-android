use gpui::android::{NodeId, TestApp};
use gpui::{bounds, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0 and the row node 1. The sidebar is node 2, the box node 3, and each button is
// in a node of its own, its label following it.
const MEASURED: NodeId = NodeId(5);
const NARROW: NodeId = NodeId(7);
const WIDE: NodeId = NodeId(9);
// The box in the strip, below the buttons and the bars, and its text the node after it.
const PLACED: NodeId = NodeId(23);

fn changes(app: &mut TestApp) -> Vec<String> {
	let mut changes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node, props } = op {
				for change in props {
					match change {
						PropChange::Set(Prop::Text(text)) => {
							changes.push(format!("{node:?} says {text}"));
						}
						PropChange::Set(Prop::ReportsLayout(true)) => {
							changes.push(format!("{node:?} reports its layout"));
						}
						PropChange::Set(Prop::ReportsLayoutInWindow(true)) => {
							changes.push(format!("{node:?} reports its place in the window"));
						}
						PropChange::Set(Prop::Width(width)) => {
							changes.push(format!("{node:?} is {width:?} wide"));
						}
						_ => {}
					}
				}
			}
		}
	}
	changes
}

fn laid_out(app: &mut TestApp, x: f32, width: f32) {
	app.laid_out(
		MEASURED,
		bounds(point(px(x), px(0.)), size(px(width), px(80.))),
	);
}

#[test]
fn the_box_asks_for_its_frame_and_says_none_until_it_has_one() {
	let mut app = TestApp::new();
	app.update(fixture_measure::open)
		.expect("the app has no window yet");
	let changes = changes(&mut app);
	assert!(
		changes.contains(&"NodeId(5) reports its layout".to_owned()),
		"{changes:?}"
	);
	assert!(
		changes.contains(&"NodeId(6) says Not laid out yet".to_owned()),
		"{changes:?}"
	);
}

#[test]
fn the_box_says_each_frame_it_is_laid_out_in() {
	let mut app = TestApp::new();
	app.update(fixture_measure::open)
		.expect("the app has no window yet");
	app.take_batches();

	laid_out(&mut app, 108., 276.);
	assert_eq!(changes(&mut app), [
		"NodeId(6) says 276.0 by 80.0 dp at 108.0, 0.0",
		"NodeId(13) says Frames the box was told of: 1"
	]);

	app.click(WIDE);
	assert_eq!(
		changes(&mut app),
		["NodeId(2) is Dp(200.0) wide"],
		"the box says the frame it was last given until it is laid out again"
	);

	laid_out(&mut app, 208., 175.5);
	assert_eq!(changes(&mut app), [
		"NodeId(6) says 175.5 by 80.0 dp at 208.0, 0.0",
		"NodeId(13) says Frames the box was told of: 2"
	]);

	app.click(NARROW);
	assert_eq!(changes(&mut app), ["NodeId(2) is Dp(100.0) wide"]);
}

#[test]
fn the_box_in_the_strip_says_where_it_is_in_the_window() {
	let mut app = TestApp::new();
	app.update(fixture_measure::open)
		.expect("the app has no window yet");
	let changes_at_open = changes(&mut app);
	assert!(
		changes_at_open.contains(&"NodeId(23) reports its place in the window".to_owned()),
		"{changes_at_open:?}"
	);

	app.laid_out_in_window(
		PLACED,
		bounds(point(px(32.), px(530.5)), size(px(372.), px(36.))),
	);
	assert_eq!(changes(&mut app), [
		"NodeId(24) says In the window: 372.0 by 36.0 dp at 32.0, 530.5"
	]);
}
