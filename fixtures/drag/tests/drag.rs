use gpui::android::{DragEnded, TestApp, ValueId};
use gpui_android_wire::Batch;

// First row value, after the sheet, note, and four sliders.
const ROW_1: ValueId = ValueId(6);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

#[test]
fn the_sheet_opens_upward_and_a_row_swiped_off_to_one_side_is_dismissed() {
	let mut app = TestApp::new();
	app.update(fixture_drag::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	assert!(
		shown.iter().any(|op| op.contains(
			"Drag { kind: Movement, axis: Vertical, value: ValueId(0), min: 0.0, max: 1.0, \
			 travel_unit: Dp, travel: -256.0, snap_points: [0.0, 1.0]"
		) && op.contains("scrolls_content_at: End")
			&& op.contains("velocity_threshold: Some(125.0), positional_threshold: Some(56.0)")),
		"moving up raises the sheet's value, its list scrolls once it is open, and it settles \
		 as Compose's sheet does: {shown:#?}"
	);
	assert!(
		shown
			.iter()
			.any(|op| op.contains("travel: 96.0, snap_points: [0.0, 1.0]")
				&& op.contains("scrolls_content_at: Start")),
		"the rows scroll while their header is hidden: {shown:#?}"
	);
	assert!(
		shown.iter().any(|op| op.contains(
			"Drag { kind: Steps, axis: Horizontal, value: ValueId(4), min: 0.0, max: 1.0, \
			 travel_unit: OwnSize, travel: 1.0, snap_points: [0.0, 0.25, 0.5, 0.75, 1.0]"
		) && op.contains("presses: [ValueId(")),
		"the brightness moves in quarters, and its drag presses a value: {shown:#?}"
	);

	app.drag_ended(ROW_1, DragEnded::Settled {
		snap: Some(1),
		number: 0.,
	});
	assert!(
		!ops(&mut app).iter().any(|op| op.starts_with("DeleteValue")),
		"a row that springs back stays"
	);
	app.drag_ended(ROW_1, DragEnded::Settled {
		snap: Some(2),
		number: 1.,
	});
	let dismissed = ops(&mut app);
	assert!(
		dismissed.contains(&format!("DeleteValue {{ value: {ROW_1:?} }}")),
		"{dismissed:#?}"
	);
}
