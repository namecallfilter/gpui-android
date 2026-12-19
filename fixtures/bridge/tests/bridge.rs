use fixture_bridge::CHARGED;
use gpui::android::{HostError, HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0, each line is a node, and each button a node with its label after it.
const DEVICE: NodeId = NodeId(1);
const BATTERY: NodeId = NodeId(2);
const WATCH: NodeId = NodeId(3);
const CHARGE: NodeId = NodeId(5);
const WAIT: NodeId = NodeId(6);
const ANSWER: NodeId = NodeId(8);
const ASK: NodeId = NodeId(9);

fn text(app: &mut TestApp, line: NodeId) -> Option<String> {
	let mut text = None;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(set)) = change
					&& node == line
				{
					text = Some(set.to_owned());
				}
			}
		}
	}
	text
}

fn request(app: &mut TestApp, button: NodeId) -> (RequestId, &'static str, String) {
	app.click(button);
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request,
			name,
			arguments,
		}
		| HostRequest::OpenStream {
			request,
			name,
			arguments,
		},
	] = &requests[..]
	else {
		panic!("the button makes one request, not {requests:?}");
	};
	(*request, name, arguments.clone())
}

fn opened() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_bridge::open)
		.expect("the app has no window yet");
	let asked = ["bridge.device", "bridge.signature", "bridge.unlock"];
	let calls: Vec<HostRequest> = asked
		.into_iter()
		.zip(1..)
		.map(|(name, request)| HostRequest::Call {
			request: RequestId(request),
			name,
			arguments: "null".to_owned(),
		})
		.collect();
	assert_eq!(app.take_host_requests(), calls);
	app.send(HostEvent::Reply {
		request: RequestId(1),
		value: r#"{"sdk":29}"#.to_owned(),
	});
	assert_eq!(text(&mut app, DEVICE).as_deref(), Some("Android API 29"));
	app
}

#[test]
fn the_battery_line_follows_the_stream_until_the_button_drops_it() {
	let mut app = opened();
	let (request, name, _) = request(&mut app, WATCH);
	assert_eq!(name, "bridge.battery_levels");

	for level in [42, 43] {
		app.send(HostEvent::StreamItem {
			request,
			value: level.to_string(),
		});
		assert_eq!(text(&mut app, BATTERY), Some(format!("Battery: {level}%")));
	}

	app.click(WATCH);
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel { request }]);
	assert_eq!(
		text(&mut app, BATTERY).as_deref(),
		Some("Battery: not watched")
	);
}

#[test]
fn the_charge_line_waits_for_the_battery_and_the_answer_line_says_why_there_is_no_answer() {
	let mut app = opened();
	let (wait, name, arguments) = request(&mut app, WAIT);
	assert_eq!(
		(name, arguments),
		(
			"bridge.wait_for_battery",
			format!(r#"{{"level":{CHARGED}}}"#)
		)
	);
	assert_eq!(text(&mut app, CHARGE).as_deref(), Some("Charge: waiting"));
	app.send(HostEvent::Reply {
		request: wait,
		value: "81".to_owned(),
	});
	assert_eq!(
		text(&mut app, CHARGE).as_deref(),
		Some("Charge: reached 81%")
	);

	let (ask, name, _) = request(&mut app, ASK);
	assert_eq!(name, "bridge.confirm");
	app.send(HostEvent::RequestFailed {
		request: ask,
		error: HostError::NoActivity,
	});
	assert_eq!(
		text(&mut app, ANSWER),
		Some(format!("Answer: {}", HostError::NoActivity))
	);
}
