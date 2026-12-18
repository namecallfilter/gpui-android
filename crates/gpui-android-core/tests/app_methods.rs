//! The app's Android code calls methods of the app, through a host that tells of each call in an event
//! and is given its answer, whether or not it is attached.

use anyhow::{Context as _, bail};
use gpui::android::{
	AppCallId, AppExt, AppMethod, AttachmentId, HostEvent, HostMethod, HostRequest, RequestId,
	TestApp,
};
use gpui::{App, Task, TaskExt as _};
use serde::{Deserialize, Serialize};

const CALL: AppCallId = AppCallId(7);
const SAVE: RequestId = RequestId(1);

#[derive(Deserialize)]
struct Divide {
	number: u32,
	by: u32,
}

impl AppMethod for Divide {
	type Output = u32;

	const NAME: &'static str = "divide";
}

/// A method that is called with no arguments.
#[derive(Deserialize)]
struct Sync;

impl AppMethod for Sync {
	type Output = ();

	const NAME: &'static str = "sync";
}

/// What the app asks of its Android code to answer a [`Sync`].
#[derive(Serialize)]
struct Save;

impl HostMethod for Save {
	type Output = ();

	const NAME: &'static str = "save";
}

fn divide(Divide { number, by }: Divide, cx: &mut App) -> Task<anyhow::Result<u32>> {
	cx.foreground_executor()
		.spawn(async move { number.checked_div(by).context("the divisor is 0") })
}

fn call(app: &mut TestApp, name: &str, arguments: &str) -> Vec<HostRequest> {
	app.send(HostEvent::MethodCalled {
		call: CALL,
		name: name.to_owned(),
		arguments: arguments.to_owned(),
	});
	app.take_host_requests()
}

fn reply(value: &str) -> HostRequest {
	HostRequest::Reply {
		call: CALL,
		value: value.to_owned(),
	}
}

fn save() -> HostRequest {
	HostRequest::Call {
		request: SAVE,
		name: "save",
		arguments: "null".to_owned(),
	}
}

#[test]
fn a_call_returns_what_the_method_last_registered_returns_while_no_host_is_attached() {
	let mut app = TestApp::new();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.update(|cx| {
		cx.register_method(|_: Divide, _| Task::ready(Ok(0)));
		cx.register_method(divide);
	});

	assert_eq!(call(&mut app, "divide", r#"{"number":6,"by":2}"#), [reply(
		"3"
	)]);
}

#[test]
fn a_call_is_answered_after_the_requests_that_its_method_made() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.register_method(|_: Sync, cx| {
			cx.foreground_executor()
				.spawn(cx.call_host(&Save))
				.detach_and_log_err(cx);
			Task::ready(Ok(()))
		});
	});

	assert_eq!(call(&mut app, "sync", "null"), [save(), reply("null")]);
}

#[test]
fn a_call_fails_with_why_it_has_no_value() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.register_method(divide);
		cx.register_method(|_: Sync, _| {
			Task::ready((|| bail!("no network"))().context("could not sync"))
		});
	});

	for (name, arguments, why) in [
		("add", "null", "the app has registered no method as `add`"),
		("divide", r#"{"number":6,"by":0}"#, "the divisor is 0"),
		(
			"divide",
			r#"{"number":6}"#,
			"the arguments are of another type: missing field `by` at line 1 column 12",
		),
		("sync", "null", "could not sync: no network"),
	] {
		assert_eq!(call(&mut app, name, arguments), [HostRequest::Fail {
			call: CALL,
			error: why.to_owned(),
		}]);
	}
}

#[test]
fn a_call_that_is_given_up_drops_its_task_and_is_not_answered() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.register_method(|_: Sync, cx| {
			let save = cx.call_host(&Save);
			cx.foreground_executor()
				.spawn(async move { Ok(save.await?) })
		});
	});
	assert_eq!(call(&mut app, "sync", "null"), [save()]);

	app.send(HostEvent::CallCancelled { call: CALL });
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel {
		request: SAVE
	}]);

	app.send(HostEvent::CallCancelled { call: CALL });
	assert_eq!(app.take_host_requests(), []);
}
