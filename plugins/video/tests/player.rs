//! A player is a stream that the host opens a Media3 player for and closes it with, and its views
//! and methods name it by the id that the plugin gave it.

use std::time::Duration;

use gpui::native::{HostEvent, HostRequest, RequestId, TestApp};
use gpui::prelude::*;
use gpui::{Window, WindowOptions};
use gpui_native_video::{
	Buffering, LivePosition, Media, NATIVE_VIEW, Playback, PlaybackError, PlaybackState, Player,
};
use gpui_native_wire::{Batch, Op, Prop, PropChange};

const MEDIA: Media<'static> = Media {
	looping: true,
	..Media::new("asset:///quadrants.mp4")
};

#[test]
fn a_player_is_open_while_its_playback_is_kept_and_tells_where_it_is() {
	let mut app = TestApp::new();
	let mut playback = app.update(|cx| Player::open(cx, &MEDIA).1);
	assert_eq!(app.take_host_requests(), [HostRequest::OpenStream {
		request: RequestId(1),
		name: "io.github.namecallfilter.gpui.video.playback",
		arguments: concat!(
			r#"{"player":1,"uri":"asset:///quadrants.mp4","looping":true,"playing":false,"#,
			r#""buffering":null}"#
		)
		.to_owned(),
	}]);

	app.send(HostEvent::StreamItem {
		request: RequestId(1),
		value: concat!(
			r#"{"playing":true,"is_playing":true,"state":"ready","position_millis":1500,"#,
			r#""buffered_millis":4000,"speed":1.25}"#
		)
		.to_owned(),
	});
	let first = app.block_on(async move {
		let first = playback.next().await;
		drop(playback);
		first
	});
	assert_eq!(
		first
			.expect("the stream has not ended")
			.expect("the item is a playback"),
		Playback {
			playing: true,
			is_playing: true,
			state: PlaybackState::Ready,
			ended: false,
			position: Duration::from_millis(1500),
			buffered: Duration::from_secs(4),
			duration: None,
			speed: 1.25,
			live: None,
			error: None,
		}
	);
	assert_eq!(
		app.take_host_requests(),
		[HostRequest::Cancel {
			request: RequestId(1)
		}],
		"the host closes the player as the app drops its playback"
	);
}

#[test]
fn a_player_is_asked_what_it_does_now_and_tells_of_its_live_edge_and_its_error() {
	let mut app = TestApp::new();
	let (asked, _playback) = app.update(|cx| {
		let (player, playback) = Player::open(cx, &MEDIA);
		(player.playback(cx), playback)
	});
	let request = app
		.take_host_requests()
		.into_iter()
		.find_map(|request| match request {
			HostRequest::Call {
				request,
				name: "io.github.namecallfilter.gpui.video.current_playback",
				arguments,
			} if arguments == r#"{"player":1}"# => Some(request),
			_ => None,
		})
		.expect("the app asks the player");
	app.send(HostEvent::Reply {
		request,
		value: concat!(
			r#"{"playing":true,"is_playing":false,"state":"idle","position_millis":20000,"#,
			r#""buffered_millis":20000,"duration_millis":30000,"speed":1,"#,
			r#""live":{"offset_millis":10500,"window_start_epoch_millis":1700000000123},"#,
			r#""error":{"code":1002,"message":"ERROR_CODE_BEHIND_LIVE_WINDOW"}}"#
		)
		.to_owned(),
	});
	assert_eq!(
		app.block_on(asked),
		Ok(Playback {
			playing: true,
			is_playing: false,
			state: PlaybackState::Idle,
			ended: false,
			position: Duration::from_secs(20),
			buffered: Duration::from_secs(20),
			duration: Some(Duration::from_secs(30)),
			speed: 1.,
			live: Some(LivePosition {
				offset: Duration::from_millis(10_500),
				window_start_epoch: Some(Duration::from_millis(1_700_000_000_123)),
			}),
			error: Some(PlaybackError {
				code: 1002,
				message: "ERROR_CODE_BEHIND_LIVE_WINDOW".to_owned(),
			}),
		})
	);
}

#[test]
fn media_says_how_much_to_buffer_and_its_debug_output_redacts_its_uri() {
	let media = Media {
		buffering: Some(Buffering {
			min: Duration::from_secs(4),
			max: Duration::from_secs(20),
			for_playback: Duration::from_millis(500),
			after_rebuffer: Duration::from_secs(2),
		}),
		..Media::new("https://example.com/live.m3u8?token=super-secret-value")
	};
	assert_eq!(
		format!("{media:?}"),
		concat!(
			r#"Media { uri: "[redacted]", looping: false, playing: false, "#,
			"buffering: Some(Buffering { min: 4s, max: 20s, for_playback: 500ms, after_rebuffer: 2s }) }"
		)
	);

	let mut app = TestApp::new();
	let _playback = app.update(|cx| Player::open(cx, &media).1);
	let [HostRequest::OpenStream { arguments, .. }] = &app.take_host_requests()[..] else {
		panic!("the app opens one stream");
	};
	assert!(
		arguments.ends_with(concat!(
			r#""buffering":{"min_millis":4000,"max_millis":20000,"#,
			r#""for_playback_millis":500,"after_rebuffer_millis":2000}}"#
		)),
		"{arguments}"
	);
}

#[test]
fn each_player_names_itself_by_its_own_id_in_its_views_and_its_methods() {
	let mut app = TestApp::new();
	let (_first, _second, player) = app.update(|cx| {
		let (_, first) = Player::open(cx, &MEDIA);
		let (player, second) = Player::open(cx, &MEDIA);
		(first, second, player)
	});
	app.take_host_requests();

	let _calls = app.update(|cx| {
		[
			player.set_playing(cx, true),
			player.seek_to(cx, Duration::from_millis(2500)),
			player.set_speed(cx, 1.5),
			player.seek_to_live(cx),
			player.prepare(cx),
		]
	});
	let arguments: Vec<_> = app
		.take_host_requests()
		.into_iter()
		.map(|request| match request {
			HostRequest::Call {
				name, arguments, ..
			} => format!("{name} {arguments}"),
			other => panic!("the app made another request: {other:?}"),
		})
		.collect();
	assert_eq!(arguments, [
		r#"io.github.namecallfilter.gpui.video.set_playing {"player":2,"playing":true}"#,
		r#"io.github.namecallfilter.gpui.video.seek_to {"player":2,"millis":2500}"#,
		r#"io.github.namecallfilter.gpui.video.set_speed {"player":2,"speed":1.5}"#,
		r#"io.github.namecallfilter.gpui.video.seek_to_live {"player":2}"#,
		r#"io.github.namecallfilter.gpui.video.prepare {"player":2}"#,
	]);
	assert_eq!(player.id(), 2);

	let view = app.update(|cx| {
		cx.open_window(WindowOptions::default(), move |_, cx| {
			cx.new(|_| Shows(player))
		})
	});
	view.expect("the app has no window yet");
	let mut sent = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				sent.extend(props.filter_map(|change| match change {
					PropChange::Set(Prop::NativeViewName(name)) => Some(name.to_owned()),
					PropChange::Set(Prop::NativeViewArguments(arguments)) => {
						Some(arguments.to_owned())
					}
					_ => None,
				}));
			}
		}
	}
	assert_eq!(sent, [NATIVE_VIEW, r#"{"player":2}"#]);
}

struct Shows(Player);

impl Render for Shows {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.0.view()
	}
}
