use gpui::android::{HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

// The root is node 0, each line is a node, and each button a node with its label after it.
const LINK: NodeId = NodeId(1);
const CONTACTS: NodeId = NodeId(2);
const ASK: NodeId = NodeId(3);
const PHOTOS: NodeId = NodeId(5);
const PICK_PHOTOS: NodeId = NodeId(6);
const FILE: NodeId = NodeId(8);
const PICK_FILE: NodeId = NodeId(9);
const READ_IT: NodeId = NodeId(13);
const KEEP_IT: NodeId = NodeId(15);
const KEPT: NodeId = NodeId(19);
const SHARE: NodeId = NodeId(21);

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

fn call(app: &mut TestApp, button: NodeId) -> (RequestId, String) {
	app.click(button);
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request, arguments, ..
		},
	] = &requests[..]
	else {
		panic!("the button makes one call, not {requests:?}");
	};
	(*request, arguments.clone())
}

fn reply(request: RequestId, value: &str) -> HostEvent {
	HostEvent::Reply {
		request,
		value: value.to_owned(),
	}
}

fn opened() -> (TestApp, RequestId, RequestId, RequestId) {
	let mut app = TestApp::new();
	app.update(fixture_intents::open)
		.expect("the app has no window yet");
	let requests = app.take_host_requests();
	let [
		HostRequest::Call { request: check, .. },
		HostRequest::OpenStream {
			request: intents, ..
		},
		HostRequest::Call {
			request: kept,
			name: "gpui.kept_content",
			..
		},
	] = &requests[..]
	else {
		panic!(
			"the app checks the permission, opens the intents and asks for its files, not \
			 {requests:?}"
		);
	};
	(app, *check, *intents, *kept)
}

#[test]
fn the_contacts_line_says_what_the_permission_is_at_first_and_once_asked_for() {
	let (mut app, check, ..) = opened();
	let status = |status: &str| format!(r#"{{"{}":"{status}"}}"#, fixture_intents::CONTACTS);
	app.send(reply(check, &status("show_rationale")));
	assert_eq!(
		text(&mut app, CONTACTS).as_deref(),
		Some("Contacts: denied, and to be explained")
	);

	let (ask, _) = call(&mut app, ASK);
	app.send(reply(ask, &status("granted")));
	assert_eq!(
		text(&mut app, CONTACTS).as_deref(),
		Some("Contacts: granted")
	);
}

#[test]
fn the_link_line_follows_the_intents_that_have_a_link() {
	let (mut app, _, intents, _) = opened();
	for (value, shown) in [
		(
			r#"{"action":"VIEW","data":"gpui-intents://a"}"#,
			Some("Link 1: gpui-intents://a"),
		),
		(r#"{"action":"MAIN","data":null}"#, None),
		(
			r#"{"action":"VIEW","data":"gpui-intents://b"}"#,
			Some("Link 2: gpui-intents://b"),
		),
		(
			r#"{"action":"SEND","data":null,"mime_type":"text/plain","clip_uris":["content://a"],"extras":{"TEXT":"Hi","N":[1]}}"#,
			Some(r#"Link 3: text/plain, content://a, N=[1], TEXT="Hi""#),
		),
	] {
		app.take_batches();
		app.send(HostEvent::StreamItem {
			request: intents,
			value: value.to_owned(),
		});
		assert_eq!(text(&mut app, LINK).as_deref(), shown);
	}
}

#[test]
fn the_photos_that_were_picked_are_shared_and_a_text_if_none_were() {
	let (mut app, ..) = opened();
	let (_, shared) = call(&mut app, SHARE);
	assert_eq!(
		shared,
		r#"{"text":"Shared from gpui-android","uris":[],"mime_type":null,"subject":null,"title":null}"#
	);

	let (pick, _) = call(&mut app, PICK_PHOTOS);
	app.send(reply(pick, r#"["content://a","content://b"]"#));
	assert_eq!(text(&mut app, PHOTOS).as_deref(), Some("Photos: 2 picked"));
	let (_, shared) = call(&mut app, SHARE);
	assert_eq!(
		shared,
		r#"{"text":null,"uris":["content://a","content://b"],"mime_type":"image/*","subject":null,"title":null}"#
	);
}

#[test]
fn a_file_that_was_kept_is_the_one_read_until_another_is_picked() {
	let (mut app, _, _, kept) = opened();
	app.send(reply(kept, r#"["content://kept"]"#));
	assert_eq!(
		text(&mut app, FILE).as_deref(),
		Some("File: content://kept")
	);

	let (pick, _) = call(&mut app, PICK_FILE);
	app.send(reply(pick, r#"["content://picked"]"#));
	assert_eq!(
		text(&mut app, FILE).as_deref(),
		Some("File: content://picked")
	);
	let (_, arguments) = call(&mut app, READ_IT);
	assert_eq!(arguments, r#"{"uri":"content://picked"}"#);
}

#[test]
fn keeping_a_file_shows_the_files_that_the_app_keeps() {
	let (mut app, _, _, kept) = opened();
	app.send(reply(kept, "[]"));
	assert_eq!(text(&mut app, KEPT).as_deref(), Some("Kept files: 0"));

	let (pick, _) = call(&mut app, PICK_FILE);
	app.send(reply(pick, r#"["content://a"]"#));
	let (keep, arguments) = call(&mut app, KEEP_IT);
	assert_eq!(arguments, r#"{"uri":"content://a","mode":"read"}"#);
	app.send(reply(keep, "null"));
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request: kept,
			name: "gpui.kept_content",
			..
		},
	] = &requests[..]
	else {
		panic!("the app asks which files it keeps, not {requests:?}");
	};
	app.send(reply(*kept, r#"["content://a"]"#));
	assert_eq!(text(&mut app, KEPT).as_deref(), Some("Kept files: 1"));
}
