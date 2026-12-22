use std::collections::BTreeSet;
use std::time::Duration;

use gpui::android::{
	DragReleased, HostEvent, HostRequest, NodeId, Pointer, PointerAction, PointerEvent,
	PointerSample, TestApp,
};
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange, PropId, Toggled, ValueId};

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
		Pointer::finger(0, grid.origin + place)
	};
	let mut picked = |action, finger| {
		app.pointer_event(photos, PointerEvent::new(action, 0, vec![finger]));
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

#[test]
fn a_signature_goes_through_every_place_that_the_screen_sensed_the_finger_at() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let signature = app.find_tag("signature").expect("the signature is tagged");
	let at = |x: f32| point(px(x), px(20.));
	let sampled = |millis, x| PointerSample::new(Duration::from_millis(millis), at(x));

	app.pointer_event(
		signature,
		PointerEvent::new(PointerAction::Down, 0, vec![Pointer::finger(0, at(10.))]),
	);
	let mut finger = Pointer::finger(0, at(40.));
	finger.history = vec![sampled(4, 20.), sampled(8, 30.)];
	app.pointer_event(
		signature,
		PointerEvent::new(PointerAction::Move, 0, vec![finger]),
	);
	assert_eq!(texts(&mut app, "Signed"), [
		"Signed in 1 points",
		"Signed in 4 points"
	]);
}

#[test]
fn the_motto_is_in_the_largest_size_that_fits() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let mut sizes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			let props: Vec<_> = props.into_iter().collect();
			if props.contains(&PropChange::Set(Prop::Text("Tea or sleep"))) {
				sizes.extend(props.into_iter().filter_map(|change| match change {
					PropChange::Set(Prop::TextSize(size)) => Some(size),
					_ => None,
				}));
			}
		}
	}
	// Its 12 letters, each 0.6 times as wide as it is high, are 324 px wide at the size before.
	assert_eq!(sizes, [36.]);
}

#[test]
fn a_message_lists_names_after_an_at_and_writes_the_one_that_is_tapped() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let batches = app.take_batches();
	let input = batches
		.iter()
		.flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
		.find_map(|op| match op {
			Op::SetProps { node, props } => props
				.into_iter()
				.any(|change| change == PropChange::Set(Prop::ReportsSelectionLayout(true)))
				.then_some(node),
			_ => None,
		})
		.expect("the message asks where its cursor is");

	app.edit_text(input, 1, "Tea with ada");
	let cursor = Bounds::new(point(px(120.), px(8.)), size(px(0.), px(19.)));
	app.selection_laid_out(input, Some(cursor), []);
	assert_eq!(app.find_tag("Ada"), None, "a name with no @");

	app.edit_text(input, 2, "Tea with @a");
	assert_eq!(app.find_tag("Grace"), None);
	assert!(app.find_tag("Ada").is_some());
	let alan = app.find_tag("Alan").expect("the name starts with an a");
	app.take_batches();
	app.click(alan);
	let batches = app.take_batches();
	let set: Vec<_> = batches
		.iter()
		.flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
		.filter_map(|op| match op {
			Op::SetText { node, text, .. } => Some((node, text)),
			_ => None,
		})
		.collect();
	assert_eq!(set, [(input, "Tea with @Alan ")]);
	assert_eq!(app.find_tag("Alan"), None, "the name is whole");
}

/// The texts whose layout the host is asked to report, with the most lines each is shown in.
fn reported_texts(app: &mut TestApp) -> Vec<(NodeId, Option<u32>)> {
	let mut reported = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			let mut lines = None;
			let mut reports = false;
			for change in props {
				match change {
					PropChange::Set(Prop::LineClamp(clamp)) => lines = clamp,
					PropChange::Set(Prop::ReportsTextLayout(true)) => reports = true,
					_ => {}
				}
			}
			if reports {
				reported.push((node, lines));
			}
		}
	}
	reported
}

#[test]
fn an_excerpt_shows_more_only_of_a_text_that_is_cut() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let texts = reported_texts(&mut app);
	let &[(long, Some(2)), (short, Some(2)), ..] = texts.as_slice() else {
		panic!("the two notes are cut to two lines, and not {texts:?}");
	};
	assert_eq!(app.find_tag("long-note-more"), None);

	app.text_laid_out(short, size(px(100.), px(48.)), 1, 15, false);
	app.text_laid_out(long, size(px(300.), px(96.)), 2, 60, true);
	assert_eq!(app.find_tag("short-note-more"), None);
	let more = app
		.find_tag("long-note-more")
		.expect("a note that is cut has a button that shows the rest");
	app.take_batches();

	app.click(more);
	let mut unclamped = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { node, props } = op
				&& props
					.into_iter()
					.any(|change| change == PropChange::Reset(PropId::LineClamp))
			{
				unclamped.push(node);
			}
		}
	}
	assert_eq!(unclamped, [long]);
	assert_eq!(app.find_tag("long-note-more"), None);
}

#[test]
fn a_larger_page_has_larger_texts_and_gaps() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	app.take_batches();

	app.click(app.find_tag("size-2").expect("each segment is tagged"));
	let mut text_sizes = BTreeSet::new();
	let mut gaps = BTreeSet::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				match change {
					PropChange::Set(Prop::TextSize(size)) => {
						text_sizes.insert(size.to_string());
					}
					PropChange::Set(Prop::RowGap(gap)) => {
						gaps.insert(format!("{gap:?}"));
					}
					_ => {}
				}
			}
		}
	}
	assert_eq!(text_sizes, BTreeSet::from(["20".to_owned()]));
	let expected = ["Dp(10.0)", "Dp(20.0)"].map(str::to_owned);
	assert_eq!(gaps, BTreeSet::from(expected), "`gap_2` and `gap_4`");
}

#[test]
fn a_timer_counts_the_seconds_that_the_user_has_the_window_in_front() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let wait = |app: &mut TestApp| {
		let timer = app.update(|cx| cx.background_executor().timer(Duration::from_millis(1_100)));
		app.block_on(timer);
	};
	assert_eq!(texts(&mut app, "Brew"), ["Brewed for 0 s"]);

	app.window_active(false);
	app.click(app.find_tag("brew").expect("the timer is tagged"));
	wait(&mut app);
	assert_eq!(texts(&mut app, "Brew"), ["Brewing for 0 s"]);

	app.window_active(true);
	wait(&mut app);
	app.click(app.find_tag("brew").expect("the timer is tagged"));
	assert_eq!(texts(&mut app, "Brew"), [
		"Brewing for 1 s",
		"Brewed for 1 s"
	]);
}

/// Signs with one touch.
fn sign(app: &mut TestApp) {
	let pad = app.find_tag("signature").expect("the pad is tagged");
	let finger = Pointer::finger(0, point(px(10.), px(10.)));
	app.pointer_event(pad, PointerEvent::new(PointerAction::Down, 0, vec![finger]));
}

#[test]
fn a_signature_is_cleared_once_the_user_says_so() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	sign(&mut app);
	assert_eq!(
		texts(&mut app, "Sign").last().map(String::as_str),
		Some("Signed in 1 points")
	);

	for (answer, shown) in [("1", None), ("0", Some("Sign here"))] {
		app.take_host_requests();
		app.click(
			app.find_tag("clear")
				.expect("what is signed can be cleared"),
		);
		let requests = app.take_host_requests();
		let [
			HostRequest::Call {
				request,
				name: "gpui.show_prompt",
				..
			},
		] = requests[..]
		else {
			panic!("the host is asked to show one prompt, and not {requests:?}");
		};
		app.send(HostEvent::Reply {
			request,
			value: answer.to_owned(),
		});
		assert_eq!(texts(&mut app, "Sign").last().map(String::as_str), shown);
	}
	assert_eq!(app.find_tag("clear"), None);
}

#[test]
fn a_prompt_of_the_app_s_own_is_a_sheet_whose_answers_are_tapped() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	app.click(app.find_tag("own-prompts").expect("the switch is tagged"));
	sign(&mut app);
	app.take_host_requests();

	app.click(
		app.find_tag("clear")
			.expect("what is signed can be cleared"),
	);
	assert_eq!(app.take_host_requests(), []);
	app.click(app.find_tag("answer-1").expect("each answer is tagged"));
	assert_eq!(app.find_tag("answer-1"), None);
	assert!(app.find_tag("clear").is_some(), "the signature is kept");

	app.click(
		app.find_tag("clear")
			.expect("what is signed can be cleared"),
	);
	app.click(app.find_tag("answer-0").expect("each answer is tagged"));
	assert_eq!(app.find_tag("clear"), None);
}
