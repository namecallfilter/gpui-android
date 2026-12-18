use gpui::android::{HostEvent, HostRequest, RequestId, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn opened() -> (TestApp, RequestId, RequestId) {
	let mut app = TestApp::new();
	app.update(fixture_navigation::open)
		.expect("the app has no window yet");
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request: restored,
			name: "gpui.restored_state",
			..
		},
		HostRequest::OpenStream {
			request: intents,
			name: "gpui.intents",
			..
		},
	] = &requests[..]
	else {
		panic!("the app asks for its state and opens the intents, not {requests:?}");
	};
	(app, *restored, *intents)
}

fn texts(app: &mut TestApp) -> Vec<String> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				texts.extend(props.into_iter().filter_map(|change| match change {
					PropChange::Set(Prop::Text(text)) => Some(text.to_owned()),
					_ => None,
				}));
			}
		}
	}
	texts
}

fn kept(app: &mut TestApp) -> Option<String> {
	let requests = app.take_host_requests();
	let mut saves = requests.into_iter().filter_map(|request| match request {
		HostRequest::Call {
			name: "gpui.save_state",
			arguments,
			..
		} => Some(arguments),
		_ => None,
	});
	let arguments = saves.next_back()?;
	let arguments: serde_json::Value =
		serde_json::from_str(&arguments).expect("the arguments are JSON");
	Some(arguments["state"].as_str()?.to_owned())
}

fn link(app: &mut TestApp, intents: RequestId, link: &str) {
	app.send(HostEvent::StreamItem {
		request: intents,
		value: format!(r#"{{"action":"android.intent.action.VIEW","data":"{link}"}}"#),
	});
}

#[test]
fn a_link_opens_the_screen_that_it_names_in_its_tab_with_its_parents_under_it() {
	let (mut app, _, intents) = opened();
	texts(&mut app);

	link(&mut app, intents, "gpui-navigation://contacts/3");
	assert!(texts(&mut app).contains(&"Contact 3".to_owned()));
	assert_eq!(
		kept(&mut app).as_deref(),
		Some(r#"{"tab":1,"stacks":[["Inbox"],["Contacts",{"Contact":3}],["Notes"]]}"#)
	);

	link(&mut app, intents, "gpui-navigation://inbox/7/reply");
	let shown = texts(&mut app);
	for title in ["Message 7", "Reply to message 7"] {
		assert!(shown.contains(&title.to_owned()), "{shown:?}");
	}
	assert_eq!(
		kept(&mut app).as_deref(),
		Some(
			r#"{"tab":0,"stacks":[["Inbox",{"Message":7},{"Reply":7}],["Contacts",{"Contact":3}],["Notes"]]}"#
		)
	);
	link(&mut app, intents, "gpui-navigation://contacts");
	assert_eq!(
		kept(&mut app).as_deref(),
		Some(r#"{"tab":1,"stacks":[["Inbox",{"Message":7},{"Reply":7}],["Contacts"],["Notes"]]}"#)
	);
}

#[test]
fn an_intent_with_no_link_of_the_app_changes_nothing() {
	let (mut app, _, intents) = opened();
	texts(&mut app);
	app.send(HostEvent::StreamItem {
		request: intents,
		value: r#"{"action":"android.intent.action.MAIN","data":null}"#.to_owned(),
	});
	link(&mut app, intents, "gpui-navigation://outbox/7");
	link(&mut app, intents, "gpui-navigation://inbox/seven");
	assert_eq!(texts(&mut app), Vec::<String>::new());
	assert_eq!(kept(&mut app), None);
}

#[test]
fn the_tabs_are_put_back_as_the_app_kept_them_before_android_killed_its_process() {
	let (mut app, restored, _) = opened();
	texts(&mut app);
	let state = r#"{"tab":1,"stacks":[["Inbox",{"Message":7},{"Reply":7}],["Contacts",{"Contact":2}],["Notes"]]}"#;

	app.send(HostEvent::Reply {
		request: restored,
		value: serde_json::to_string(state).expect("a text is written as JSON"),
	});
	let shown = texts(&mut app);
	for title in ["Message 7", "Reply to message 7", "Contact 2"] {
		assert!(shown.contains(&title.to_owned()), "{shown:?}");
	}
	assert_eq!(kept(&mut app).as_deref(), Some(state));
}

#[test]
fn a_kept_state_of_other_tabs_is_not_put_back() {
	for state in [
		r#"{"tab":3,"stacks":[["Inbox"],["Contacts"],["Notes"]]}"#,
		r#"{"tab":0,"stacks":[["Inbox"],[],["Notes"]]}"#,
		r#"{"tab":0,"stacks":[["Inbox"],["Contacts"]]}"#,
		r#"{"tab":0,"stacks":[["Inbox",{"Draft":1}],["Contacts"],["Notes"]]}"#,
	] {
		let (mut app, restored, _) = opened();
		texts(&mut app);
		app.send(HostEvent::Reply {
			request: restored,
			value: serde_json::to_string(state).expect("a text is written as JSON"),
		});
		assert_eq!(texts(&mut app), Vec::<String>::new(), "{state}");
		assert_eq!(kept(&mut app), None, "{state}");
	}
}
