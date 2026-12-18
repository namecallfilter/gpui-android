use gpui::android::{HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::Batch;

// Root is node 0; status lines and the note input follow in render order.
const STATUS: NodeId = NodeId(1);
const NOTE: NodeId = NodeId(2);
const STARTS: NodeId = NodeId(3);
const TRIM: NodeId = NodeId(4);
const INPUT: NodeId = NodeId(5);

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn opened_request(app: &mut TestApp, name: &str) -> RequestId {
	app.update(fixture_lifecycle::open)
		.expect("the app has no window yet");
	let requests = app.take_host_requests();
	requests
		.iter()
		.find_map(|request| match request {
			HostRequest::Call {
				request,
				name: called,
				..
			}
			| HostRequest::OpenStream {
				request,
				name: called,
				..
			} if *called == name => Some(*request),
			_ => None,
		})
		.unwrap_or_else(|| panic!("the app asks for {name} as it opens, of {requests:?}"))
}

fn shows(node: NodeId, text: &str) -> String {
	format!("SetProps {{ node: {node:?}, props: [Set(Text({text:?}))] }}")
}

#[test]
fn the_top_line_says_when_the_activity_is_resumed_and_paused() {
	let mut app = TestApp::new();
	app.update(fixture_lifecycle::open)
		.expect("the app has no window yet");
	let opened = ops(&mut app);
	assert!(
		opened.contains(&shows(STATUS, "Paused: resumed 0 times, paused 0 times")),
		"{opened:?}"
	);
	app.activity_started(true);
	ops(&mut app);

	app.activity_resumed(true);
	assert_eq!(ops(&mut app), [shows(
		STATUS,
		"Resumed: resumed 1 times, paused 0 times"
	)]);
	app.activity_resumed(false);
	assert_eq!(ops(&mut app), [shows(
		STATUS,
		"Paused: resumed 1 times, paused 1 times"
	)]);
}

#[test]
fn the_lines_under_the_note_say_when_the_activity_is_started_and_stopped_and_what_to_free() {
	let mut app = TestApp::new();
	let request = opened_request(&mut app, "gpui.memory_trims");
	let opened = ops(&mut app);
	for shown in [
		shows(STARTS, "Stopped: started 0 times, stopped 0 times"),
		shows(TRIM, "Last memory trim: none"),
	] {
		assert!(opened.contains(&shown), "{shown} in {opened:?}");
	}

	app.activity_started(true);
	assert_eq!(ops(&mut app), [shows(
		STARTS,
		"Started: started 1 times, stopped 0 times"
	)]);
	app.activity_started(false);
	assert_eq!(ops(&mut app), [shows(
		STARTS,
		"Stopped: started 1 times, stopped 1 times"
	)]);
	app.send(HostEvent::StreamItem {
		request,
		value: r#""ui_hidden""#.to_owned(),
	});
	assert_eq!(ops(&mut app), [shows(TRIM, "Last memory trim: UiHidden")]);
}

#[test]
fn the_note_is_put_back_as_the_app_kept_it_before_android_killed_its_process() {
	let mut app = TestApp::new();
	let restored = opened_request(&mut app, "gpui.restored_state");
	ops(&mut app);

	app.send(HostEvent::Reply {
		request: restored,
		value: r#""kept""#.to_owned(),
	});
	let shown = ops(&mut app);
	assert!(shown.contains(&shows(NOTE, "Note: kept")), "{shown:?}");
	assert_eq!(
		app.take_host_requests(),
		[],
		"a note put back is kept already"
	);
}

#[test]
fn the_note_is_kept_as_the_user_changes_it() {
	let mut app = TestApp::new();
	let restored = opened_request(&mut app, "gpui.restored_state");
	app.send(HostEvent::Reply {
		request: restored,
		value: "null".to_owned(),
	});

	app.edit_text(INPUT, 1, "a");
	app.edit_text(INPUT, 2, "ab");
	let kept: Vec<String> = app
		.take_host_requests()
		.into_iter()
		.filter_map(|request| match request {
			HostRequest::Call {
				name: "gpui.save_state",
				arguments,
				..
			} => Some(arguments),
			_ => None,
		})
		.collect();
	assert_eq!(kept, [r#"{"state":"a"}"#, r#"{"state":"ab"}"#]);
}
