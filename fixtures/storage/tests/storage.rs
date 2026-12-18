use gpui::android::{HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0, and each line and button a node, in the order they were first rendered: the
// note, its two buttons with their labels, the secret and its two buttons. The directories come
// later, once the host gives them, and the lines then take the nodes in their order.
const NOTE: NodeId = NodeId(1);
const SAVE_NOTE: NodeId = NodeId(2);
const SECRET: NodeId = NodeId(6);
const FORGET_SECRET: NodeId = NodeId(9);

fn texts(app: &mut TestApp) -> Vec<(NodeId, String)> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(text)) = change {
					texts.push((node, text.to_owned()));
				}
			}
		}
	}
	texts
}

fn calls(requests: &[HostRequest]) -> Vec<(RequestId, &str, &str)> {
	requests
		.iter()
		.map(|request| match request {
			HostRequest::Call {
				request,
				name,
				arguments,
			} => (*request, *name, arguments.as_str()),
			request => panic!("the app only calls methods, not {request:?}"),
		})
		.collect()
}

fn reply(request: RequestId, value: &str) -> HostEvent {
	HostEvent::Reply {
		request,
		value: value.to_owned(),
	}
}

fn opened() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_storage::open)
		.expect("the app has no window yet");
	app
}

#[test]
fn the_app_shows_its_directories_note_and_secret_as_the_host_gives_them() {
	let mut app = opened();
	let requests = app.take_host_requests();
	let [
		(dirs, "gpui.app_dirs", "null"),
		(note, "gpui.read_preference", r#"{"key":"note"}"#),
		(secret, "gpui.read_secret", r#"{"key":"token"}"#),
	] = calls(&requests)[..]
	else {
		panic!("the app asks for its directories, its note and its secret, not {requests:?}");
	};

	app.send(reply(
		dirs,
		r#"{"files":"/f","cache":"/c","no_backup":"/n","external_files":null,"external_cache":"/ec"}"#,
	));
	app.send(reply(note, r#""a""#));
	app.send(reply(secret, "null"));

	let texts = texts(&mut app);
	let shown: Vec<&str> = texts.iter().map(|(_, text)| text.as_str()).collect();
	for line in [
		"Files: /f",
		"Cache: /c",
		"No backup: /n",
		"External files: none",
		"External cache: /ec",
		"Note: a",
		"Secret: none",
	] {
		assert!(shown.contains(&line), "{line:?} is not among {shown:?}");
	}
}

#[test]
fn a_note_is_written_and_then_read_back() {
	let mut app = opened();
	app.take_host_requests();

	app.click(SAVE_NOTE);
	let requests = app.take_host_requests();
	let [
		(write, "gpui.write_preference", r#"{"key":"note","value":"Note 1"}"#),
		(read, "gpui.read_preference", r#"{"key":"note"}"#),
	] = calls(&requests)[..]
	else {
		panic!("the app writes the note and then reads it, not {requests:?}");
	};
	app.send(reply(write, "null"));
	app.send(reply(read, r#""Note 1""#));

	assert!(texts(&mut app).contains(&(NOTE, "Note: Note 1".to_owned())));
}

#[test]
fn a_secret_that_is_forgotten_is_removed() {
	let mut app = opened();
	app.take_host_requests();

	app.click(FORGET_SECRET);
	let requests = app.take_host_requests();
	let [
		(write, "gpui.write_secret", r#"{"key":"token","value":null}"#),
		(read, "gpui.read_secret", r#"{"key":"token"}"#),
	] = calls(&requests)[..]
	else {
		panic!("the app removes the secret and then reads it, not {requests:?}");
	};
	app.send(reply(write, "null"));
	app.send(reply(read, "null"));

	assert!(texts(&mut app).contains(&(SECRET, "Secret: none".to_owned())));
}
