//! A [`BackgroundSession`] opens a single host stream that keeps its `MediaSession` alive while
//! kept, forwards commands from Android's media controls, and accepts live metadata, player
//! handoff, navigation, and timeline updates.

use std::time::Duration;

use gpui::android::{HostEvent, HostRequest, RequestId, TestApp};
use gpui_android_video::{
	Artwork, Background, BackgroundSession, BackgroundSessionOptions, CommandHandling, Media,
	Player, SessionCommand, SessionNavigation, SessionPlaybackState, SessionTimeline,
};

#[test]
fn a_background_session_opens_updates_hands_off_and_closes_when_dropped() {
	let mut app = TestApp::new();
	let (player1, _playback1, player2, _playback2) = app.update(|cx| {
		let (p1, pb1) = Player::open(cx, &Media::new("asset:///first.mp4"));
		let (p2, pb2) = Player::open(cx, &Media::new("asset:///second.mp4"));
		(p1, pb1, p2, pb2)
	});
	app.take_host_requests();

	let (session, commands) = app.update(|cx| {
		BackgroundSession::open(cx, &BackgroundSessionOptions {
			metadata: Background {
				title: "Live Show",
				artist: "Channel 1",
				artwork: Some(Artwork::Bytes(b"foo")),
			},
			player: Some(player1),
			commands: CommandHandling::Intercept,
			navigation: SessionNavigation {
				has_next: true,
				has_previous: false,
			},
		})
	});
	assert_eq!(session.id(), 1);
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: RequestId(3),
		name: "io.github.namecallfilter.gpui.video.background_session",
		arguments: concat!(
			r#"{"session":1,"metadata":{"title":"Live Show","artist":"Channel 1","#,
			r#""artwork":{"bytes":"Zm9v"}},"player":1,"commands":"intercept","#,
			r#""navigation":{"has_next":true,"has_previous":false}}"#
		)
		.to_owned(),
	}]);

	let _calls = app.update(|cx| {
		[
			session.set_metadata(cx, &Background {
				title: "Segment 2",
				artist: "Channel 1",
				artwork: Some(Artwork::Uri("https://example.com/seg2.png")),
			}),
			session.set_player(cx, Some(player2)),
			session.set_player(cx, None),
			session.set_navigation(cx, SessionNavigation {
				has_next: false,
				has_previous: true,
			}),
		]
	});
	let calls: Vec<_> = app
		.take_host_requests()
		.into_iter()
		.map(|request| match request {
			HostRequest::Call {
				name, arguments, ..
			} => format!("{name} {arguments}"),
			other => panic!("unexpected request: {other:?}"),
		})
		.collect();
	assert_eq!(calls, [
		concat!(
			r#"io.github.namecallfilter.gpui.video.session_set_metadata "#,
			r#"{"session":1,"metadata":{"title":"Segment 2","artist":"Channel 1","#,
			r#""artwork":{"uri":"https://example.com/seg2.png"}}}"#
		),
		r#"io.github.namecallfilter.gpui.video.session_set_player {"session":1,"player":2}"#,
		r#"io.github.namecallfilter.gpui.video.session_set_player {"session":1,"player":null}"#,
		r#"io.github.namecallfilter.gpui.video.session_set_navigation {"session":1,"navigation":{"has_next":false,"has_previous":true}}"#,
	]);

	drop(commands);
	app.update(|_| {});
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel {
		request: RequestId(3),
	}]);
}

#[test]
fn a_background_session_defaults_to_direct_standby_and_delivers_all_commands() {
	let mut app = TestApp::new();
	let (_session, mut commands) =
		app.update(|cx| BackgroundSession::open(cx, &BackgroundSessionOptions::default()));
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: RequestId(1),
		name: "io.github.namecallfilter.gpui.video.background_session",
		arguments: concat!(
			r#"{"session":1,"metadata":{"title":"","artist":"","artwork":null},"#,
			r#""player":null,"commands":"direct","#,
			r#""navigation":{"has_next":false,"has_previous":false}}"#
		)
		.to_owned(),
	}]);

	let sent = [
		(r#"{"command":"play"}"#, SessionCommand::Play),
		(r#"{"command":"pause"}"#, SessionCommand::Pause),
		(r#"{"command":"stop"}"#, SessionCommand::Stop),
		(
			r#"{"command":"seek_to","position_millis":42500}"#,
			SessionCommand::SeekTo(Duration::from_millis(42_500)),
		),
		(r#"{"command":"seek_back"}"#, SessionCommand::SeekBack),
		(r#"{"command":"seek_forward"}"#, SessionCommand::SeekForward),
		(r#"{"command":"skip_to_next"}"#, SessionCommand::SkipToNext),
		(
			r#"{"command":"skip_to_previous"}"#,
			SessionCommand::SkipToPrevious,
		),
	];
	for (json, _) in sent {
		app.send(HostEvent::StreamItem {
			request: RequestId(1),
			value: json.to_owned(),
		});
	}
	app.send(HostEvent::StreamEnded {
		request: RequestId(1),
	});

	let received = app.block_on(async move {
		let mut items = Vec::new();
		while let Some(item) = commands.next().await {
			items.push(item.expect("valid session command"));
		}
		items
	});
	assert_eq!(received, sent.map(|(_, cmd)| cmd));
}

#[test]
fn a_background_session_shows_the_apps_timeline_until_it_is_cleared() {
	let mut app = TestApp::new();
	let (session, _commands) =
		app.update(|cx| BackgroundSession::open(cx, &BackgroundSessionOptions::default()));
	app.take_host_requests();

	let _calls = app.update(|cx| {
		let playing =
			SessionTimeline::new(Duration::from_millis(95_250), SessionPlaybackState::Playing)
				.with_duration(Duration::from_mins(30))
				.with_speed(1.5);
		[
			session.set_timeline(cx, Some(playing)),
			session.set_timeline(
				cx,
				Some(SessionTimeline::new(
					Duration::ZERO,
					SessionPlaybackState::Stopped,
				)),
			),
			session.set_timeline(cx, None),
		]
	});
	let calls: Vec<_> = app
		.take_host_requests()
		.into_iter()
		.map(|request| match request {
			HostRequest::Call {
				name, arguments, ..
			} => format!("{name} {arguments}"),
			other => panic!("unexpected request: {other:?}"),
		})
		.collect();
	assert_eq!(calls, [
		concat!(
			r#"io.github.namecallfilter.gpui.video.session_set_timeline "#,
			r#"{"session":1,"timeline":{"position_millis":95250,"duration_millis":1800000,"#,
			r#""state":"playing","speed":1.5}}"#
		),
		concat!(
			r#"io.github.namecallfilter.gpui.video.session_set_timeline "#,
			r#"{"session":1,"timeline":{"position_millis":0,"duration_millis":null,"#,
			r#""state":"stopped","speed":1.0}}"#
		),
		r#"io.github.namecallfilter.gpui.video.session_set_timeline {"session":1,"timeline":null}"#,
	]);
}

#[test]
fn artwork_debug_redacts_uri_and_summarizes_bytes() {
	let uri = Artwork::Uri("https://example.com/private.png?token=s3cret");
	assert_eq!(format!("{uri:?}"), r#"Uri("[redacted]")"#);
	assert!(!format!("{uri:#?}").contains("s3cret"));

	let bytes = Artwork::Bytes(b"\x89PNG\r\n\x1a\n");
	assert_eq!(format!("{bytes:?}"), "Bytes(8 bytes)");
}
