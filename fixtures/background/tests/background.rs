use gpui::android::{
	AppCallId, AttachmentId, Environment, HostEvent, HostRequest, RequestId, TestApp,
};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

const CALL: AppCallId = AppCallId(1);

fn started() -> TestApp {
	let mut app = TestApp::new();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.update(fixture_background::open)
		.expect("the app has no window yet");
	let requests = app.take_host_requests();
	let [
		HostRequest::Call { name: create, .. },
		HostRequest::OpenStream { name: intents, .. },
	] = &requests[..]
	else {
		panic!("the app creates its channel and follows its links, not {requests:?}");
	};
	assert_eq!(
		(*create, *intents),
		("gpui.create_notification_channel", "gpui.intents")
	);
	app
}

fn call(app: &mut TestApp, name: &str, arguments: &str) -> Vec<HostRequest> {
	app.send(HostEvent::MethodCalled {
		call: CALL,
		name: name.to_owned(),
		arguments: arguments.to_owned(),
	});
	app.take_host_requests()
}

fn assert_shows(app: &mut TestApp, lines: [&str; 2]) {
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				texts.extend(props.filter_map(|change| match change {
					PropChange::Set(Prop::Text(text)) => Some(text.to_owned()),
					_ => None,
				}));
			}
		}
	}
	assert!(
		lines
			.iter()
			.all(|line| texts.iter().any(|text| text == line)),
		"{texts:?}"
	);
}

#[test]
fn a_message_pushed_with_no_activity_is_posted_and_shown_once_there_is_one() {
	for (status, line) in [
		("posted", "Hello: posted"),
		("blocked", "Hello: not allowed to post"),
	] {
		let mut app = started();
		let post = RequestId(3);
		assert_eq!(call(&mut app, "background.push", r#"{"text":"Hello","link":"app:a"}"#), [
			HostRequest::Call {
				request: post,
				name: "gpui.post_notification",
				arguments: r#"{"id":1,"channel":"messages","title":"Message 1","text":"Hello","link":"app:a"}"#
					.to_owned(),
			}
		]);

		app.send(HostEvent::Reply {
			request: post,
			value: format!(r#""{status}""#),
		});
		assert_eq!(app.take_host_requests(), [HostRequest::Reply {
			call: CALL,
			value: "null".to_owned(),
		}]);
		assert_shows(&mut app, ["Messages: 1", line]);
	}
}

#[test]
fn a_check_that_android_stops_brings_no_message() {
	let mut app = started();
	assert_eq!(call(&mut app, "background.check", "null"), []);

	app.send(HostEvent::CallCancelled { call: CALL });

	assert_eq!(app.take_host_requests(), []);
	assert_shows(&mut app, ["Messages: 0", "Check stopped"]);
}
