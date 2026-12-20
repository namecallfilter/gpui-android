//! The app calls its own Android code and opens streams of what it tells, through a host that answers
//! in events. A request outlives the host's attachments, and dropping it cancels it.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::path::Path;

use gpui::Task;
use gpui::android::{
	AppDirs, AppExt, AttachmentId, CancelNotification, CheckPermissions, ContentInfo, ContentMode,
	CreateNotificationChannel, CreatePasskey, DeleteNotificationChannel, Environment, GetPasskey,
	HostBytes, HostError, HostEvent, HostItems, HostMethod, HostRequest, HostStream, Intent,
	Intents, KeepContentAccess, KeptContent, MediaKind, MemoryTrim, MemoryTrims,
	NotificationImportance, NotificationStatus, PasskeySignIn, PermissionStatus, PickFiles,
	PickMedia, PostNotification, QueryContent, ReadPreference, ReadSecret, ReleaseContentAccess,
	RequestId, RequestPermissions, RestoredState, SaveState, Share, TestApp, WritePreference,
	WriteSecret,
};
use gpui::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct Pick<'a> {
	kind: &'a str,
	limit: u32,
}

#[derive(Debug, PartialEq, Deserialize)]
struct Picked {
	uris: Vec<String>,
}

impl HostMethod for Pick<'_> {
	type Output = Picked;

	const NAME: &'static str = "pick";
}

/// A stream that is opened with no arguments.
#[derive(Serialize)]
struct Levels;

impl HostStream for Levels {
	type Item = u32;

	const NAME: &'static str = "levels";
}

const FIRST: RequestId = RequestId(1);
const SECOND: RequestId = RequestId(2);

/// Has the app call `pick`, which is the first request it makes, and returns what the call returns.
fn pick(app: &mut TestApp) -> Task<Result<Picked, HostError>> {
	let call = app.update(|cx| {
		let call = cx.call_host(&Pick {
			kind: "image",
			limit: 2,
		});
		cx.foreground_executor().spawn(call)
	});
	assert_eq!(app.take_host_requests(), [HostRequest::Call {
		request: FIRST,
		name: "pick",
		arguments: r#"{"kind":"image","limit":2}"#.to_owned(),
	}]);
	call
}

fn reply(request: RequestId, value: &str) -> HostEvent {
	HostEvent::Reply {
		request,
		value: value.to_owned(),
	}
}

fn item(request: RequestId, value: &str) -> HostEvent {
	HostEvent::StreamItem {
		request,
		value: value.to_owned(),
	}
}

#[test]
fn a_call_returns_what_the_host_replies_and_is_then_not_cancelled() {
	let mut app = TestApp::new();
	let call = pick(&mut app);

	app.send(reply(FIRST, r#"{"uris":["content://a"]}"#));

	assert_eq!(
		app.block_on(call),
		Ok(Picked {
			uris: vec!["content://a".to_owned()]
		})
	);
	assert_eq!(app.take_host_requests(), []);
}

#[test]
fn a_call_goes_on_while_one_host_detaches_and_another_attaches() {
	let mut app = TestApp::new();
	let call = pick(&mut app);

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	assert_eq!(app.take_host_requests(), [], "the call goes on as it was");
	app.send(reply(FIRST, r#"{"uris":[]}"#));

	assert_eq!(app.block_on(call), Ok(Picked { uris: Vec::new() }));
}

#[test]
fn a_call_made_and_answered_while_no_host_is_attached_returns() {
	let mut app = TestApp::new();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	let call = pick(&mut app);

	app.send(reply(FIRST, r#"{"uris":[]}"#));

	assert_eq!(app.block_on(call), Ok(Picked { uris: Vec::new() }));
}

#[test]
fn a_call_that_is_dropped_is_cancelled_and_what_the_host_still_replies_goes_nowhere() {
	let mut app = TestApp::new();
	let call = pick(&mut app);

	drop(call);
	app.run_until_parked();
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel {
		request: FIRST
	}]);

	app.send(reply(FIRST, r#"{"uris":[]}"#));
	assert_eq!(app.take_host_requests(), []);
}

#[test]
fn a_call_fails_as_the_host_says_or_if_the_reply_is_of_another_type() {
	let mut app = TestApp::new();
	let call = pick(&mut app);
	app.send(HostEvent::RequestFailed {
		request: FIRST,
		error: HostError::NoActivity,
	});
	assert_eq!(app.block_on(call), Err(HostError::NoActivity));

	let mut app = TestApp::new();
	let call = pick(&mut app);
	let denied = HostError::Coded {
		code: "denied".to_owned(),
		message: "the user said no".to_owned(),
		details: Some(r#"{"retry":false}"#.to_owned()),
	};
	app.send(HostEvent::RequestFailed {
		request: FIRST,
		error: denied.clone(),
	});
	assert_eq!(app.block_on(call), Err(denied));

	let mut app = TestApp::new();
	let call = pick(&mut app);
	app.send(reply(FIRST, "null"));
	let error = app.block_on(call).unwrap_err();
	assert!(matches!(error, HostError::Value(_)), "{error:?}");
}

/// A method that returns the bytes of a `ByteArray`.
#[derive(Serialize)]
struct Thumbnail;

impl HostMethod for Thumbnail {
	type Output = HostBytes;

	const NAME: &'static str = "thumbnail";
}

/// A method that returns a `T`, which a test gives bytes.
#[derive(Serialize)]
struct Takes<T>(#[serde(skip)] PhantomData<fn() -> T>);

impl<T: DeserializeOwned> HostMethod for Takes<T> {
	type Output = T;

	const NAME: &'static str = "takes";
}

/// What a [`Takes`] of `T` returns when the host gives it `bytes`.
fn given_bytes<T: DeserializeOwned + 'static>(bytes: Vec<u8>) -> Result<T, HostError> {
	let mut app = TestApp::new();
	let call = app.update(|cx| {
		let call = cx.call_host(&Takes::<T>(PhantomData));
		cx.foreground_executor().spawn(call)
	});
	app.send(HostEvent::BytesReply {
		request: FIRST,
		value: bytes,
	});
	app.block_on(call)
}

/// Bytes that an app gives a type of its own.
#[derive(Debug, PartialEq, Deserialize)]
struct Png(HostBytes);

/// A stream that emits the bytes of `ByteArray`s.
#[derive(Serialize)]
struct Chunks;

impl HostStream for Chunks {
	type Item = HostBytes;

	const NAME: &'static str = "chunks";
}

#[test]
fn bytes_that_the_host_gives_reach_what_takes_bytes_and_nothing_else() {
	let mut app = TestApp::new();
	let thumbnail = app.update(|cx| cx.foreground_executor().spawn(cx.call_host(&Thumbnail)));
	app.send(HostEvent::BytesReply {
		request: FIRST,
		value: vec![1, 2, 3],
	});
	assert_eq!(app.block_on(thumbnail), Ok(HostBytes(vec![1, 2, 3])));

	let mut app = TestApp::new();
	let thumbnail = app.update(|cx| cx.foreground_executor().spawn(cx.call_host(&Thumbnail)));
	app.send(reply(FIRST, "[1,2,3]"));
	let error = app.block_on(thumbnail).unwrap_err();
	assert!(matches!(error, HostError::Value(_)), "{error:?}");

	let mut app = TestApp::new();
	let call = pick(&mut app);
	app.send(HostEvent::BytesReply {
		request: FIRST,
		value: vec![1],
	});
	let error = app.block_on(call).unwrap_err();
	assert!(matches!(error, HostError::Value(_)), "{error:?}");

	let mut app = TestApp::new();
	let collected = app.update(|cx| {
		let mut chunks = cx.open_host_stream(&Chunks);
		cx.foreground_executor().spawn(async move {
			let mut collected = Vec::new();
			while let Some(chunk) = chunks.next().await {
				collected.push(chunk);
			}
			collected
		})
	});
	app.send(HostEvent::BytesStreamItem {
		request: FIRST,
		value: vec![4],
	});
	app.send(item(FIRST, "5"));
	app.send(HostEvent::BytesStreamItem {
		request: FIRST,
		value: Vec::new(),
	});
	app.send(HostEvent::StreamEnded { request: FIRST });
	let collected = app.block_on(collected);
	assert!(
		matches!(&collected[..], [Ok(first), Err(HostError::Value(_)), Ok(last)] if first.0 == [4] && last.0.is_empty()),
		"{collected:?}"
	);
}

#[test]
fn bytes_also_reach_a_vec_of_bytes_and_what_wraps_host_bytes() {
	assert_eq!(
		given_bytes::<Vec<u8>>(vec![1, 2]),
		Ok(vec![1, 2]),
		"as a `ByteArray` read when it crossed as JSON"
	);
	assert_eq!(
		given_bytes::<Option<HostBytes>>(vec![3]),
		Ok(Some(HostBytes(vec![3])))
	);
	assert_eq!(given_bytes::<Png>(vec![4]), Ok(Png(HostBytes(vec![4]))));
}

#[test]
fn a_call_whose_arguments_have_no_json_fails_and_does_not_reach_the_host() {
	/// JSON has no object whose keys are lists.
	#[derive(Serialize)]
	struct Keyed(HashMap<Vec<u32>, u32>);

	impl HostMethod for Keyed {
		type Output = ();

		const NAME: &'static str = "keyed";
	}

	let mut app = TestApp::new();
	let call = app.update(|cx| cx.call_host(&Keyed(HashMap::from([(vec![1], 1)]))));

	let error = app.block_on(call).unwrap_err();
	assert!(matches!(error, HostError::Arguments(_)), "{error:?}");
	assert_eq!(app.take_host_requests(), []);
}

/// Has the app open the stream `levels`, which is the first request it makes, and collect its items
/// until it ends.
fn levels(app: &mut TestApp) -> Task<Vec<Result<u32, HostError>>> {
	let collected = app.update(|cx| {
		let mut levels = cx.open_host_stream(&Levels);
		cx.foreground_executor().spawn(async move {
			let mut collected = Vec::new();
			while let Some(level) = levels.next().await {
				collected.push(level);
			}
			collected
		})
	});
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: FIRST,
		name: "levels",
		arguments: "null".to_owned(),
	}]);
	collected
}

#[test]
fn a_stream_gives_every_item_in_order_until_it_ends() {
	let mut app = TestApp::new();
	let collected = levels(&mut app);

	for level in ["3", "3", "5"] {
		app.send(item(FIRST, level));
	}
	app.send(HostEvent::StreamEnded { request: FIRST });

	assert_eq!(app.block_on(collected), [Ok(3), Ok(3), Ok(5)]);
	assert_eq!(
		app.take_host_requests(),
		[],
		"a stream that ended is not cancelled"
	);
}

#[test]
fn a_stream_that_fails_gives_the_error_last_and_goes_on_after_an_item_of_another_type() {
	let mut app = TestApp::new();
	let collected = levels(&mut app);

	app.send(item(FIRST, "-1"));
	app.send(item(FIRST, "5"));
	let failed = HostError::Failed("java.io.IOException".to_owned());
	app.send(HostEvent::RequestFailed {
		request: FIRST,
		error: failed.clone(),
	});

	let collected = app.block_on(collected);
	assert!(
		matches!(&collected[..], [Err(HostError::Value(_)), Ok(5), Err(last)] if *last == failed),
		"{collected:?}"
	);
}

#[test]
fn a_stream_is_closed_with_the_entity_that_holds_it_and_no_other_is() {
	let mut app = TestApp::new();
	let open = |app: &mut TestApp| {
		app.update(|cx| {
			let levels: HostItems<u32> = cx.open_host_stream(&Levels);
			cx.new(|_| levels)
		})
	};
	let dropped = open(&mut app);
	let _kept = open(&mut app);
	assert_eq!(app.take_host_requests().len(), 2);

	app.update(|_| drop(dropped));
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel {
		request: FIRST
	}]);

	app.send(item(FIRST, "3"));
	app.send(HostEvent::StreamEnded { request: SECOND });
	assert_eq!(app.take_host_requests(), []);
}

/// Calls `method`, which the host has as `name`, checks that it is given `arguments`, and returns what
/// the call returns for `value`.
fn answered<M: HostMethod>(method: &M, name: &str, arguments: &str, value: &str) -> M::Output
where
	M::Output: Debug + 'static,
{
	let mut app = TestApp::new();
	let call = app.update(|cx| {
		let call = cx.call_host(method);
		cx.foreground_executor().spawn(call)
	});
	let requests = app.take_host_requests();
	assert!(
		matches!(&requests[..], [HostRequest::Call { name: called, arguments: given, .. }]
			if *called == name && given == arguments),
		"{requests:?}"
	);
	app.send(reply(FIRST, value));
	app.block_on(call)
		.expect("the value is of the method's type")
}

#[test]
fn the_hosts_own_methods_are_called_as_it_has_them() {
	const CAMERA: &str = "android.permission.CAMERA";
	const CONTACTS: &str = "android.permission.READ_CONTACTS";
	const LOCATION: &str = "android.permission.ACCESS_FINE_LOCATION";
	let permissions: &[&str] = &[CAMERA, CONTACTS, LOCATION];
	let arguments = format!(r#"{{"permissions":["{CAMERA}","{CONTACTS}","{LOCATION}"]}}"#);
	let value =
		format!(r#"{{"{CAMERA}":"granted","{CONTACTS}":"show_rationale","{LOCATION}":"denied"}}"#);
	let statuses = BTreeMap::from([
		(CAMERA.to_owned(), PermissionStatus::Granted),
		(CONTACTS.to_owned(), PermissionStatus::ShowRationale),
		(LOCATION.to_owned(), PermissionStatus::Denied),
	]);
	let check = CheckPermissions { permissions };
	assert_eq!(
		answered(&check, "gpui.check_permissions", &arguments, &value),
		statuses
	);
	let request = RequestPermissions { permissions };
	assert_eq!(
		answered(&request, "gpui.request_permissions", &arguments, &value),
		statuses
	);

	for (kind, name) in [
		(MediaKind::Images, "images"),
		(MediaKind::Videos, "videos"),
		(MediaKind::ImagesAndVideos, "images_and_videos"),
	] {
		let arguments = format!(r#"{{"kind":"{name}","limit":2}}"#);
		let pick = PickMedia { kind, limit: 2 };
		assert_eq!(
			answered(&pick, "gpui.pick_media", &arguments, r#"["content://a"]"#),
			["content://a"]
		);
	}
	let pick = PickFiles {
		mime_types: &["application/pdf"],
		multiple: true,
	};
	let arguments = r#"{"mime_types":["application/pdf"],"multiple":true}"#;
	assert_eq!(
		answered(&pick, "gpui.pick_files", arguments, r#"["content://a"]"#),
		["content://a"]
	);

	let text = Share::text("hello");
	let arguments = r#"{"text":"hello","uris":[],"mime_type":null,"subject":null,"title":null}"#;
	answered(&text, "gpui.share", arguments, "null");
	let files = Share::files(&["content://a"], "image/png")
		.with_text("caption")
		.with_subject("Photos")
		.with_title("Beach");
	let arguments = r#"{"text":"caption","uris":["content://a"],"mime_type":"image/png","subject":"Photos","title":"Beach"}"#;
	answered(&files, "gpui.share", arguments, "null");
	let html = Share::text("<b>hello</b>").with_mime_type("text/html");
	let arguments =
		r#"{"text":"<b>hello</b>","uris":[],"mime_type":"text/html","subject":null,"title":null}"#;
	answered(&html, "gpui.share", arguments, "null");
}

#[test]
fn notifications_and_their_channels_are_asked_for_as_the_host_has_them() {
	for (importance, name) in [
		(NotificationImportance::Min, "min"),
		(NotificationImportance::Low, "low"),
		(NotificationImportance::Default, "default"),
		(NotificationImportance::High, "high"),
	] {
		let create = CreateNotificationChannel::new("a", "A", importance);
		let arguments =
			format!(r#"{{"id":"a","name":"A","description":null,"importance":"{name}"}}"#);
		answered(
			&create,
			"gpui.create_notification_channel",
			&arguments,
			"null",
		);
	}
	let described =
		CreateNotificationChannel::new("a", "A", NotificationImportance::Low).with_description("B");
	answered(
		&described,
		"gpui.create_notification_channel",
		r#"{"id":"a","name":"A","description":"B","importance":"low"}"#,
		"null",
	);
	let delete = DeleteNotificationChannel { id: "a" };
	answered(
		&delete,
		"gpui.delete_notification_channel",
		r#"{"id":"a"}"#,
		"null",
	);

	for (value, status) in [
		(r#""posted""#, NotificationStatus::Posted),
		(r#""blocked""#, NotificationStatus::Blocked),
	] {
		let post = PostNotification::new(1, "a", "b", "c").with_link("app:d");
		let arguments = r#"{"id":1,"channel":"a","title":"b","text":"c","link":"app:d"}"#;
		assert_eq!(
			answered(&post, "gpui.post_notification", arguments, value),
			status
		);
	}
	let cancel = CancelNotification { id: 1 };
	answered(&cancel, "gpui.cancel_notification", r#"{"id":1}"#, "null");
}

#[test]
fn an_intent_has_the_action_and_the_data_that_it_was_sent_with() {
	let mut app = TestApp::new();
	let collected = app.update(|cx| {
		let mut intents = cx.open_host_stream(&Intents);
		cx.foreground_executor().spawn(async move {
			let mut collected = Vec::new();
			while let Some(intent) = intents.next().await {
				let Intent { action, data, .. } = intent.unwrap();
				collected.push((action.unwrap(), data));
			}
			collected
		})
	});
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: FIRST,
		name: "gpui.intents",
		arguments: "null".to_owned(),
	}]);

	app.send(item(FIRST, r#"{"action":"MAIN","data":null}"#));
	app.send(item(FIRST, r#"{"action":"VIEW","data":"app:a"}"#));
	app.send(HostEvent::StreamEnded { request: FIRST });

	assert_eq!(app.block_on(collected), [
		("MAIN".to_owned(), None),
		("VIEW".to_owned(), Some("app:a".to_owned()))
	]);
}

#[test]
fn a_shared_intent_has_its_type_categories_files_and_extras() {
	let mut app = TestApp::new();
	let next = app.update(|cx| {
		let mut intents = cx.open_host_stream(&Intents);
		cx.foreground_executor()
			.spawn(async move { intents.next().await })
	});
	app.take_host_requests();

	app.send(item(
		FIRST,
		r#"{"action":"SEND","data":null,"mime_type":"image/*","categories":["DEFAULT"],"clip_uris":["content://a"],"extras":{"TEXT":"Hi","SIZES":[1,2.5],"FLAG":true}}"#,
	));

	let Intent {
		mime_type,
		categories,
		clip_uris,
		extras,
		..
	} = app.block_on(next).unwrap().unwrap();
	assert_eq!(mime_type.as_deref(), Some("image/*"));
	assert_eq!(categories, ["DEFAULT"]);
	assert_eq!(clip_uris, ["content://a"]);
	assert_eq!(
		serde_json::Value::Object(extras),
		serde_json::json!({"TEXT": "Hi", "SIZES": [1, 2.5], "FLAG": true})
	);
}

#[test]
fn memory_trims_are_told_from_the_least_to_the_most_by_the_names_the_host_has_them() {
	const NAMES: [&str; 7] = [
		"running_moderate",
		"running_low",
		"running_critical",
		"ui_hidden",
		"background",
		"moderate",
		"complete",
	];
	let mut app = TestApp::new();
	let collected = app.update(|cx| {
		let mut trims = cx.open_host_stream(&MemoryTrims);
		cx.foreground_executor().spawn(async move {
			let mut collected = Vec::new();
			while let Some(trim) = trims.next().await {
				collected.push(trim.unwrap());
			}
			collected
		})
	});
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: FIRST,
		name: "gpui.memory_trims",
		arguments: "null".to_owned(),
	}]);

	for name in NAMES {
		app.send(item(FIRST, &format!("{name:?}")));
	}
	app.send(HostEvent::StreamEnded { request: FIRST });

	let trims = app.block_on(collected);
	assert_eq!(trims, [
		MemoryTrim::RunningModerate,
		MemoryTrim::RunningLow,
		MemoryTrim::RunningCritical,
		MemoryTrim::UiHidden,
		MemoryTrim::Background,
		MemoryTrim::Moderate,
		MemoryTrim::Complete
	]);
	assert!(trims.is_sorted(), "{trims:?}");
}

#[test]
fn passkeys_are_made_and_signed_in_with_as_the_host_has_them() {
	let create = CreatePasskey::new("{}");
	assert_eq!(
		answered(
			&create,
			"gpui.create_passkey",
			r#"{"request_json":"{}"}"#,
			r#""{\"id\":\"a\"}""#
		),
		Some(r#"{"id":"a"}"#.to_owned())
	);
	assert_eq!(
		answered(
			&create,
			"gpui.create_passkey",
			r#"{"request_json":"{}"}"#,
			"null"
		),
		None
	);

	let get = GetPasskey::new("{}");
	let outcomes = [
		(
			r#"{"outcome":"signed","response_json":"{}"}"#,
			PasskeySignIn::Signed {
				response_json: "{}".to_owned(),
			},
		),
		(r#"{"outcome":"cancelled"}"#, PasskeySignIn::Cancelled),
		(r#"{"outcome":"no_passkey"}"#, PasskeySignIn::NoPasskey),
	];
	for (value, outcome) in outcomes {
		assert_eq!(
			answered(&get, "gpui.get_passkey", r#"{"request_json":"{}"}"#, value),
			outcome
		);
	}
}

#[test]
fn the_debug_output_of_a_sign_in_redacts_the_signed_response() {
	let signed = PasskeySignIn::Signed {
		response_json: "super-secret-value".to_owned(),
	};
	assert_eq!(
		format!("{signed:?}"),
		r#"Signed { response_json: "[redacted]" }"#
	);
}

#[test]
fn state_is_kept_and_restored_as_the_host_has_it() {
	let keep = SaveState { state: Some("a") };
	answered(&keep, "gpui.save_state", r#"{"state":"a"}"#, "null");
	let clear = SaveState { state: None };
	answered(&clear, "gpui.save_state", r#"{"state":null}"#, "null");

	assert_eq!(
		answered(&RestoredState, "gpui.restored_state", "null", r#""a""#),
		Some("a".to_owned())
	);
	assert_eq!(
		answered(&RestoredState, "gpui.restored_state", "null", "null"),
		None
	);
}

#[test]
fn storage_is_asked_for_as_the_host_has_it() {
	let dirs = answered(
		&AppDirs,
		"gpui.app_dirs",
		"null",
		r#"{"files":"/f","cache":"/c","no_backup":"/n","external_files":"/e","external_cache":null}"#,
	);
	assert_eq!(
		(
			dirs.files.to_str(),
			dirs.cache.to_str(),
			dirs.no_backup.to_str(),
			dirs.external_files.as_deref().and_then(Path::to_str),
			dirs.external_cache
		),
		(Some("/f"), Some("/c"), Some("/n"), Some("/e"), None)
	);

	let read = ReadPreference { key: "a" };
	assert_eq!(
		answered(&read, "gpui.read_preference", r#"{"key":"a"}"#, r#""b""#),
		Some("b".to_owned())
	);
	assert_eq!(
		answered(&read, "gpui.read_preference", r#"{"key":"a"}"#, "null"),
		None
	);
	let write = WritePreference {
		key: "a",
		value: Some("b"),
	};
	answered(
		&write,
		"gpui.write_preference",
		r#"{"key":"a","value":"b"}"#,
		"null",
	);
	let remove = WritePreference {
		key: "a",
		value: None,
	};
	answered(
		&remove,
		"gpui.write_preference",
		r#"{"key":"a","value":null}"#,
		"null",
	);

	let read = ReadSecret { key: "a" };
	assert_eq!(
		answered(&read, "gpui.read_secret", r#"{"key":"a"}"#, r#""b""#),
		Some("b".to_owned())
	);
	let write = WriteSecret {
		key: "a",
		value: Some("b"),
	};
	answered(
		&write,
		"gpui.write_secret",
		r#"{"key":"a","value":"b"}"#,
		"null",
	);
	let remove = WriteSecret {
		key: "a",
		value: None,
	};
	answered(
		&remove,
		"gpui.write_secret",
		r#"{"key":"a","value":null}"#,
		"null",
	);
}

#[test]
fn the_debug_output_of_a_secret_to_write_redacts_its_value() {
	let write = WriteSecret {
		key: "token",
		value: Some("super-secret-value"),
	};
	let output = format!("{write:?}");
	assert!(!output.contains("super-secret-value"), "{output}");
	assert_eq!(
		output,
		r#"WriteSecret { key: "token", value: Some("[redacted]") }"#
	);

	let remove = WriteSecret {
		key: "token",
		value: None,
	};
	assert_eq!(
		format!("{remove:?}"),
		r#"WriteSecret { key: "token", value: None }"#
	);
}

#[test]
fn content_is_asked_about_and_kept_as_the_host_has_it() {
	let query = QueryContent {
		uri: "content://a/1",
	};
	let info = answered(
		&query,
		"gpui.query_content",
		r#"{"uri":"content://a/1"}"#,
		r#"{"name":"a.txt","size":3,"mime_type":"text/plain"}"#,
	);
	assert_eq!(
		(info.name.as_deref(), info.size, info.mime_type.as_deref()),
		(Some("a.txt"), Some(3), Some("text/plain"))
	);
	assert_eq!(
		answered(
			&query,
			"gpui.query_content",
			r#"{"uri":"content://a/1"}"#,
			r#"{"name":null,"size":null,"mime_type":null}"#,
		),
		ContentInfo::default(),
		"a provider can leave each out"
	);
	assert_eq!(
		answered(
			&query,
			"gpui.query_content",
			r#"{"uri":"content://a/1"}"#,
			r#"{"mime_type":null}"#
		),
		ContentInfo::default(),
		"a provider that has no row for the file says nothing of its name and size"
	);

	for (mode, name) in [
		(ContentMode::Read, "read"),
		(ContentMode::Write, "write"),
		(ContentMode::ReadWrite, "read_write"),
	] {
		let keep = KeepContentAccess {
			uri: "content://a/1",
			mode,
		};
		let arguments = format!(r#"{{"uri":"content://a/1","mode":"{name}"}}"#);
		answered(&keep, "gpui.keep_content_access", &arguments, "null");
	}
	let release = ReleaseContentAccess {
		uri: "content://a/1",
	};
	answered(
		&release,
		"gpui.release_content_access",
		r#"{"uri":"content://a/1"}"#,
		"null",
	);
	assert_eq!(
		answered(
			&KeptContent,
			"gpui.kept_content",
			"null",
			r#"["content://a/1"]"#
		),
		["content://a/1"]
	);
}

#[test]
fn a_host_that_opens_no_content_fails_to_and_the_app_goes_on() {
	let mut app = TestApp::new();
	let open = app.update(|cx| cx.open_content("content://a/1"));

	let error = app
		.block_on(open)
		.expect_err("the test's host opens no content");

	assert_eq!(error.kind(), ErrorKind::Unsupported);
	assert_eq!(
		app.take_host_requests(),
		[],
		"a file is not opened through a call"
	);
}
