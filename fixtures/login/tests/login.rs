use gpui::android::{HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0, and each text, input and button a node, in the order they were first
// rendered: the title, the two inputs, the passkey's line and the two buttons with their labels.
const PASSKEY: NodeId = NodeId(4);
const MAKE_PASSKEY: NodeId = NodeId(5);
const SIGN_IN_WITH_PASSKEY: NodeId = NodeId(7);

fn opened() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_login::open)
		.expect("the app has no window yet");
	app
}

fn props(app: &mut TestApp, mut each: impl FnMut(NodeId, Prop<'_>)) {
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(prop) = change {
					each(node, prop);
				}
			}
		}
	}
}

fn passkey_line(button: NodeId, method: &str, arguments: &str, value: &str) -> String {
	let mut app = opened();
	app.take_batches();
	app.click(button);
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request,
			name,
			arguments: asked,
		},
	] = &requests[..]
	else {
		panic!("the button makes one call, not {requests:?}");
	};
	assert_eq!((*name, asked.as_str()), (method, arguments));
	app.send(reply(*request, value));

	let mut line = None;
	props(&mut app, |node, prop| {
		if let (PASSKEY, Prop::Text(text)) = (node, prop) {
			line = Some(text.to_owned());
		}
	});
	line.expect("the passkey's line changes")
}

fn reply(request: RequestId, value: &str) -> HostEvent {
	HostEvent::Reply {
		request,
		value: value.to_owned(),
	}
}

#[test]
fn each_input_has_the_autofill_hints_of_what_it_holds() {
	let mut app = opened();
	let mut hints = Vec::new();
	props(&mut app, |_, prop| {
		if let Prop::AutofillHints(names) = prop {
			hints.push(names.to_owned());
		}
	});
	assert_eq!(hints, ["username emailAddress", "password"]);
}

#[test]
fn a_passkey_is_made_with_the_creation_options() {
	let arguments = serde_json::json!({ "request_json": fixture_login::CREATION }).to_string();
	assert_eq!(
		passkey_line(MAKE_PASSKEY, "gpui.create_passkey", &arguments, r#""{}""#),
		"Passkey: made"
	);
	assert_eq!(
		passkey_line(MAKE_PASSKEY, "gpui.create_passkey", &arguments, "null"),
		"Passkey: cancelled"
	);
}

#[test]
fn a_sign_in_with_a_passkey_shows_how_it_ended() {
	let arguments = serde_json::json!({ "request_json": fixture_login::REQUEST }).to_string();
	for (value, line) in [
		(
			r#"{"outcome":"signed","response_json":"{}"}"#,
			"Passkey: signed in",
		),
		(r#"{"outcome":"cancelled"}"#, "Passkey: cancelled"),
		(
			r#"{"outcome":"no_passkey"}"#,
			"Passkey: none for example.com",
		),
	] {
		assert_eq!(
			passkey_line(SIGN_IN_WITH_PASSKEY, "gpui.get_passkey", &arguments, value),
			line
		);
	}
}
