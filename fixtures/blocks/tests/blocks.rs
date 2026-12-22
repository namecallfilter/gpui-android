use gpui::android::{DragReleased, PointerAction, TestApp};
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange, Toggled, ValueId};

/// Each text that the summary shows, which alone starts with "Wi-Fi ".
fn summaries(app: &mut TestApp) -> Vec<String> {
	texts(app, "Wi-Fi ")
}

/// Each text that the app shows that starts with `start`.
fn texts(app: &mut TestApp, start: &str) -> Vec<String> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(text)) = change
					&& text.starts_with(start)
				{
					texts.push(text.to_owned());
				}
			}
		}
	}
	texts
}

fn checked(app: &mut TestApp, tag: &str) -> Vec<Toggled> {
	let node = app.find_tag(tag).expect("each control is tagged");
	let mut states = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node: set, props } = op
				&& set == node
			{
				states.extend(props.filter_map(|change| match change {
					PropChange::Set(Prop::Checked(state)) => state,
					_ => None,
				}));
			}
		}
	}
	states
}

#[test]
fn the_switch_turns_on_and_says_so_to_accessibility() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	assert_eq!(checked(&mut app, "wifi"), [Toggled::False]);

	app.click(app.find_tag("wifi").expect("the switch is tagged"));
	assert_eq!(checked(&mut app, "wifi"), [Toggled::True]);
}

#[test]
fn the_controls_set_what_the_summary_shows() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	assert_eq!(summaries(&mut app), ["Wi-Fi off, Week, 2 cups"]);

	app.click(app.find_tag("wifi").expect("the switch is tagged"));
	app.click(app.find_tag("period-2").expect("each segment is tagged"));
	app.click(
		app.find_tag("cups-increase")
			.expect("the stepper's plus is tagged"),
	);
	assert_eq!(summaries(&mut app), [
		"Wi-Fi on, Week, 2 cups",
		"Wi-Fi on, Month, 2 cups",
		"Wi-Fi on, Month, 3 cups"
	]);
}

#[test]
fn the_stepper_stops_at_its_bound() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let increase = app
		.find_tag("cups-increase")
		.expect("the stepper's plus is tagged");
	app.take_batches();

	app.click(increase);
	let mut disabled = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node, props } = op
				&& node == increase
			{
				disabled.extend(props.filter_map(|change| match change {
					PropChange::Set(Prop::Disabled(disabled)) => Some(disabled),
					_ => None,
				}));
			}
		}
	}
	assert_eq!(disabled, [true], "the plus at 3 cups is disabled");
}

#[test]
fn the_slide_confirms_as_the_knob_is_let_go_toward_its_end() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	app.take_batches();
	// The knob's value is the first that the app makes.
	let knob = ValueId(0);

	app.drag_started(knob);
	app.drag_released(knob, DragReleased {
		snap: Some(0),
		target: 0.,
		velocity: -1.,
		cancelled: false,
	});
	assert!(
		texts(&mut app, "Confirmed").is_empty(),
		"a knob let go short of the end"
	);

	app.drag_started(knob);
	app.drag_released(knob, DragReleased {
		snap: Some(1),
		target: 1.,
		velocity: 0.,
		cancelled: true,
	});
	assert!(
		texts(&mut app, "Confirmed").is_empty(),
		"a touch near the end that the system cancelled"
	);

	app.drag_started(knob);
	app.drag_released(knob, DragReleased {
		snap: Some(1),
		target: 1.,
		velocity: 2.,
		cancelled: false,
	});
	assert_eq!(texts(&mut app, "Confirmed"), ["Confirmed"]);
}

#[test]
fn a_finger_that_holds_a_photo_picks_each_up_to_the_one_it_is_over() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let photos = app.find_tag("photos").expect("the photos are tagged");
	let grid = Bounds::new(point(px(16.), px(300.)), size(px(288.), px(144.)));
	app.laid_out_in_window(photos, grid);
	// The middle of the photo in `column` and `row`, of 72 dp each.
	let over = |column: f32, row: f32| {
		let place = point(px(72. * column + 36.), px(72. * row + 36.));
		[(0, grid.origin + place)]
	};
	let mut picked = |action, finger: [(u32, _); 1]| {
		app.pointer_event(photos, action, 0, &finger);
		texts(&mut app, "")
			.into_iter()
			.rfind(|text| text.ends_with("picked"))
	};

	assert_eq!(
		picked(PointerAction::Down, over(1., 0.)).as_deref(),
		Some("0 photos picked")
	);
	assert_eq!(
		picked(PointerAction::Move, over(2., 0.)),
		None,
		"it did not hold"
	);
	assert_eq!(
		picked(PointerAction::LongPress, over(1., 0.)).as_deref(),
		Some("1 photos picked")
	);
	assert_eq!(
		picked(PointerAction::Move, over(2., 1.)).as_deref(),
		Some("6 photos picked")
	);
	assert_eq!(
		picked(PointerAction::Move, over(0., 0.)).as_deref(),
		Some("2 photos picked")
	);
	assert_eq!(picked(PointerAction::Up, over(0., 0.)), None);

	assert_eq!(
		picked(PointerAction::LongPress, over(3., 1.)).as_deref(),
		Some("3 photos picked")
	);
	assert_eq!(
		picked(PointerAction::Cancel, over(3., 1.)).as_deref(),
		Some("2 photos picked")
	);
}
