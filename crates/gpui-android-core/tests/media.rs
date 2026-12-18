//! The app asks the host for picture-in-picture, tells it what it plays, and is told of changes to the
//! one and of what the user asks of the other. The host registers the methods and the streams by these
//! names, reads these arguments and gives these items.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::android::{
	AppExt, HostEvent, HostRequest, MediaAction, MediaSession, PictureInPicture, PlaybackState,
	TestApp,
};
use gpui::{App, Bounds, Image, ImageFormat, point, px, size};

/// What `ask` asks the host for, by name and with its arguments.
fn asked(ask: impl FnOnce(&App)) -> Vec<(&'static str, String)> {
	let mut app = TestApp::new();
	app.update(|cx| ask(cx));
	app.take_host_requests()
		.into_iter()
		.map(|request| match request {
			HostRequest::Call {
				name, arguments, ..
			} => (name, arguments),
			HostRequest::OpenStream { .. }
			| HostRequest::Cancel { .. }
			| HostRequest::Reply { .. }
			| HostRequest::Fail { .. } => {
				panic!("the host is asked for calls that go on, not {request:?}")
			}
		})
		.collect()
}

#[test]
fn the_host_is_asked_to_enter_picture_in_picture_on_leaving_or_not() {
	assert_eq!(
		asked(|cx| {
			cx.set_picture_in_picture_on_leave(Some(PictureInPicture {
				aspect_ratio: 1.5,
				source_rect_hint: Some(Bounds::new(
					point(px(16.), px(24.)),
					size(px(320.), px(180.)),
				)),
			}));
			cx.set_picture_in_picture_on_leave(None);
		}),
		[
			concat!(
				r#"{"picture":{"aspect_ratio":1.5,"source_rect_hint":"#,
				r#"{"origin":{"x":16.0,"y":24.0},"size":{"width":320.0,"height":180.0}}}}"#
			),
			r#"{"picture":null}"#,
		]
		.map(|arguments| { ("gpui.set_picture_in_picture_on_leave", arguments.to_owned(),) })
	);
}

#[test]
fn entering_picture_in_picture_returns_whether_android_took_the_app_there() {
	let mut app = TestApp::new();
	let entered = Rc::new(RefCell::new(None));
	app.update(|cx| {
		let call = cx.enter_picture_in_picture(1.5);
		let entered = Rc::clone(&entered);
		cx.spawn(async move |_| *entered.borrow_mut() = Some(call.await))
			.detach();
	});
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request,
			name: "gpui.enter_picture_in_picture",
			arguments,
		},
	] = &requests[..]
	else {
		panic!("the host is asked for picture-in-picture, not {requests:?}");
	};
	assert_eq!(
		arguments,
		r#"{"picture":{"aspect_ratio":1.5,"source_rect_hint":null}}"#
	);

	app.send(HostEvent::Reply {
		request: *request,
		value: "false".to_owned(),
	});

	assert_eq!(*entered.borrow(), Some(Ok(false)));
}

#[test]
fn the_host_is_told_of_the_media_that_plays_and_of_its_end() {
	let film = MediaSession {
		title: "Film".into(),
		artist: "Studio".into(),
		artwork: Some("https://example.com/film.png".into()),
		duration: Some(Duration::from_secs(90)),
		state: PlaybackState::Playing,
		position: Duration::from_millis(1_500),
		speed: 2.,
		has_next: true,
		has_previous: false,
	};
	assert_eq!(
		asked(|cx| {
			cx.set_media_session(Some(&film));
			cx.set_media_session(Some(&MediaSession::default()));
			cx.set_media_session(Some(&MediaSession {
				artwork: Some("embedded.png".into()),
				..MediaSession::default()
			}));
			cx.set_media_session(None);
		}),
		[
			concat!(
				r#"{"session":{"title":"Film","artist":"Studio","duration":{"secs":90,"nanos":0},"#,
				r#""state":"playing","position":{"secs":1,"nanos":500000000},"speed":2.0,"#,
				r#""has_next":true,"has_previous":false},"artwork":"https://example.com/film.png"}"#
			),
			concat!(
				r#"{"session":{"title":"","artist":"","duration":null,"#,
				r#""state":"paused","position":{"secs":0,"nanos":0},"speed":1.0,"#,
				r#""has_next":false,"has_previous":false},"artwork":null}"#
			),
			concat!(
				r#"{"session":{"title":"","artist":"","duration":null,"#,
				r#""state":"paused","position":{"secs":0,"nanos":0},"speed":1.0,"#,
				r#""has_next":false,"has_previous":false},"artwork":null}"#
			),
			r#"{"session":null,"artwork":null}"#,
		]
		.map(|arguments| ("gpui.set_media_session", arguments.to_owned()))
	);
}

#[test]
fn artwork_in_memory_is_held_for_the_host_until_it_has_been_told_of_it() {
	let cover = Arc::new(Image::from_bytes(ImageFormat::Png, b"a cover".to_vec()));
	let held = Arc::downgrade(&cover);
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.set_media_session(Some(&MediaSession {
			artwork: Some(cover.into()),
			..MediaSession::default()
		}));
	});
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			request,
			name: "gpui.set_media_session",
			arguments,
		},
	] = &requests[..]
	else {
		panic!("the host is told of the session, not {requests:?}");
	};
	assert!(
		arguments.contains(r#""artwork":"gpui-image:encoded/"#),
		"{arguments}"
	);
	assert!(
		held.strong_count() > 0,
		"the host reads it while it is told"
	);

	app.send(HostEvent::Reply {
		request: *request,
		value: "null".to_owned(),
	});

	assert_eq!(held.strong_count(), 0, "the host has read it");
}

#[test]
fn the_app_is_told_what_the_user_asks_of_the_media() {
	let mut app = TestApp::new();
	let actions = Rc::new(RefCell::new(Vec::new()));
	app.update(|cx| {
		let mut items = cx.media_actions();
		let actions = Rc::clone(&actions);
		cx.spawn(async move |_| {
			while let Some(action) = items.next().await {
				actions
					.borrow_mut()
					.push(action.expect("the host gives actions"));
			}
		})
		.detach();
	});
	let requests = app.take_host_requests();
	let [
		HostRequest::OpenStream {
			request,
			name: "gpui.media_actions",
			..
		},
	] = requests[..]
	else {
		panic!("the host is asked for the actions, not {requests:?}");
	};

	for value in [
		r#""play""#,
		r#""pause""#,
		r#""stop""#,
		r#""skip_to_next""#,
		r#""skip_to_previous""#,
		r#"{"seek_to":{"secs":2,"nanos":250000000}}"#,
	] {
		app.send(HostEvent::StreamItem {
			request,
			value: value.to_owned(),
		});
	}

	assert_eq!(*actions.borrow(), [
		MediaAction::Play,
		MediaAction::Pause,
		MediaAction::Stop,
		MediaAction::SkipToNext,
		MediaAction::SkipToPrevious,
		MediaAction::SeekTo(Duration::from_millis(2_250)),
	]);
}
