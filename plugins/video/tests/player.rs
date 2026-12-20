//! A player is a stream that the host opens a Media3 player for and closes it with, and its views
//! and methods name it by the id that the plugin gave it.

use std::time::Duration;

use gpui::android::{HostEvent, HostRequest, RequestId, TestApp};
use gpui::prelude::*;
use gpui::{Window, WindowOptions, div, transparent_black};
use gpui_android_video::{
	Artwork, Audio, AudioContentType, AudioUsage, Background, Buffering, Cue, Decoder, Id3Frame,
	LivePosition, Media, NATIVE_TEXTURE_VIEW, NATIVE_VIEW, Playback, PlaybackError, PlaybackState,
	Player, PlayerViewOptions, ResizeMode, SurfaceType, TimedMetadata, Track, TrackKind,
	TrackSelection, VideoSize, WakeMode, decoders,
};
use gpui_android_wire::{Batch, Op, Prop, PropChange};
use serde_json::json;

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
			r#"{"player":1,"uri":"asset:///quadrants.mp4","mime_type":null,"headers":{},"#,
			r#""looping":true,"playing":false,"#,
			r#""audio":{"focus":true,"pause_when_noisy":true,"content_type":null,"usage":null},"#,
			r#""buffering":null,"wake_mode":null,"#,
			r#""id3_emsg_schemes":[],"background":null,"tag":null,"extras":null}"#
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
			video_size: None,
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
			r#""error":{"code":1002,"message":"ERROR_CODE_BEHIND_LIVE_WINDOW"},"#,
			r#""video_size":{"width":1440,"height":1080,"pixel_aspect_ratio":1.3333334}}"#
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
			video_size: Some(VideoSize {
				width: 1440,
				height: 1080,
				pixel_aspect_ratio: 1.333_333_4,
			}),
		})
	);
}

#[test]
fn a_player_tells_of_its_tracks() {
	let mut app = TestApp::new();
	let mut tracks = app.update(|cx| Player::open(cx, &MEDIA).0.tracks(cx, TrackKind::Video));
	let request = opened(
		&mut app,
		"io.github.namecallfilter.gpui.video.tracks",
		r#"{"player":1,"kind":"video"}"#,
	);
	app.send(HostEvent::StreamItem {
		request,
		value: concat!(
			r#"[{"id":"main:0","width":1280,"height":720,"frame_rate":59.94,"bitrate":3000000,"#,
			r#""codecs":"avc1.64001f","supported":true,"selected":true},"#,
			r#"{"id":"main:1","supported":false,"selected":false}]"#
		)
		.to_owned(),
	});
	assert_eq!(
		app.block_on(async move { tracks.next().await }),
		Some(Ok(vec![
			Track {
				width: Some(1280),
				height: Some(720),
				frame_rate: Some(59.94),
				bitrate: Some(3_000_000),
				codecs: Some("avc1.64001f".to_owned()),
				supported: true,
				selected: true,
				..track("main:0")
			},
			track("main:1"),
		]))
	);
}

#[test]
fn a_player_tells_of_the_languages_of_its_sound() {
	let mut app = TestApp::new();
	let mut tracks = app.update(|cx| Player::open(cx, &MEDIA).0.tracks(cx, TrackKind::Audio));
	let request = opened(
		&mut app,
		"io.github.namecallfilter.gpui.video.tracks",
		r#"{"player":1,"kind":"audio"}"#,
	);
	app.send(HostEvent::StreamItem {
		request,
		value: concat!(
			r#"[{"id":"main:audio:0","label":"English (Surround)","language":"en","channel_count":6,"#,
			r#""sample_rate":48000,"bitrate":384000,"codecs":"ac-3","supported":true,"selected":true}]"#
		)
		.to_owned(),
	});
	assert_eq!(
		app.block_on(async move { tracks.next().await }),
		Some(Ok(vec![Track {
			label: Some("English (Surround)".to_owned()),
			language: Some("en".to_owned()),
			channel_count: Some(6),
			sample_rate: Some(48_000),
			bitrate: Some(384_000),
			codecs: Some("ac-3".to_owned()),
			supported: true,
			selected: true,
			..track("main:audio:0")
		}]))
	);
}

/// A track that the phone cannot play, of which the video says nothing.
fn track(id: &str) -> Track {
	Track {
		id: id.to_owned(),
		label: None,
		language: None,
		width: None,
		height: None,
		frame_rate: None,
		channel_count: None,
		sample_rate: None,
		bitrate: None,
		codecs: None,
		supported: false,
		selected: false,
	}
}

#[test]
fn a_player_tells_of_the_subtitles_that_it_shows() {
	let mut app = TestApp::new();
	let mut cues = app.update(|cx| Player::open(cx, &MEDIA).0.cues(cx));
	let request = opened(
		&mut app,
		"io.github.namecallfilter.gpui.video.cues",
		r#"{"player":1}"#,
	);
	app.send(HostEvent::StreamItem {
		request,
		value: r#"[{"text":"Hello\nthere","line":0.1,"position":0.2},{"text":"Bonjour"}]"#
			.to_owned(),
	});
	assert_eq!(
		app.block_on(async move { cues.next().await }),
		Some(Ok(vec![
			Cue {
				text: "Hello\nthere".to_owned(),
				line: Some(0.1),
				position: Some(0.2),
			},
			Cue {
				text: "Bonjour".to_owned(),
				line: None,
				position: None,
			},
		]))
	);
}

#[test]
fn a_player_tells_of_the_id3_frames_that_it_comes_to() {
	let mut app = TestApp::new();
	let mut metadata = app.update(|cx| Player::open(cx, &MEDIA).0.metadata(cx));
	let request = opened(
		&mut app,
		"io.github.namecallfilter.gpui.video.metadata",
		r#"{"player":1}"#,
	);
	app.send(HostEvent::StreamItem {
		request,
		value: concat!(
			r#"{"position_millis":1250,"frames":["#,
			r#"{"text":{"id":"TXXX","description":"segment","values":["a","b"]}},"#,
			r#"{"text":{"id":"TIT2","values":["c"]}},"#,
			r#"{"private":{"owner":"example.com","data":[0,127,255]}}]}"#
		)
		.to_owned(),
	});
	assert_eq!(
		app.block_on(async move { metadata.next().await }),
		Some(Ok(TimedMetadata {
			position: Duration::from_millis(1250),
			frames: vec![
				Id3Frame::Text {
					id: "TXXX".to_owned(),
					description: Some("segment".to_owned()),
					values: vec!["a".to_owned(), "b".to_owned()],
				},
				Id3Frame::Text {
					id: "TIT2".to_owned(),
					description: None,
					values: vec!["c".to_owned()],
				},
				Id3Frame::Private {
					owner: "example.com".to_owned(),
					data: vec![0, 127, 255],
				},
			],
		}))
	);
}

#[test]
fn the_app_asks_for_the_phones_decoders_of_a_media_type() {
	let mut app = TestApp::new();
	let asked = app.update(|cx| decoders(cx, "video/hevc"));
	let [
		HostRequest::Call {
			request,
			name,
			arguments,
		},
	] = &app.take_host_requests()[..]
	else {
		panic!("the app calls one method");
	};
	assert_eq!(
		(*name, arguments.as_str()),
		(
			"io.github.namecallfilter.gpui.video.decoders",
			r#"{"mime":"video/hevc"}"#
		)
	);
	app.send(HostEvent::Reply {
		request: *request,
		value: concat!(
			r#"[{"name":"c2.vendor.hevc.decoder","hardware_accelerated":true},"#,
			r#"{"name":"c2.android.hevc.decoder","hardware_accelerated":false}]"#
		)
		.to_owned(),
	});
	assert_eq!(
		app.block_on(asked),
		Ok(vec![
			Decoder {
				name: "c2.vendor.hevc.decoder".to_owned(),
				hardware_accelerated: true,
			},
			Decoder {
				name: "c2.android.hevc.decoder".to_owned(),
				hardware_accelerated: false,
			},
		])
	);
}

/// The request for the stream named `name` that the app opened with `arguments`.
fn opened(app: &mut TestApp, name: &str, arguments: &str) -> RequestId {
	app.take_host_requests()
		.into_iter()
		.find_map(|request| match request {
			HostRequest::OpenStream {
				request,
				name: opened,
				arguments: given,
			} if opened == name && given == arguments => Some(request),
			_ => None,
		})
		.expect("the app opens the stream")
}

#[test]
fn media_says_how_it_plays_and_its_debug_output_redacts_its_uri_headers_and_extras() {
	let extras = json!({ "license_token": "super-secret-value" });
	let media = Media {
		mime_type: Some("application/x-mpegURL"),
		headers: &[
			("Authorization", "Bearer super-secret-value"),
			("X-Client", "tv"),
		],
		audio: Audio {
			focus: false,
			content_type: Some(AudioContentType::Speech),
			usage: Some(AudioUsage::Media),
			..Audio::new()
		},
		buffering: Some(Buffering {
			min: Duration::from_secs(4),
			max: Duration::from_secs(20),
			for_playback: Duration::from_millis(500),
			after_rebuffer: Duration::from_secs(2),
		}),
		wake_mode: Some(WakeMode::Network),
		id3_emsg_schemes: &["urn:example:id3"],
		background: Some(Background {
			title: "Episode 1",
			artist: "The Podcast",
			artwork: Some(Artwork::Uri(
				"https://example.com/art.png?token=super-secret-value",
			)),
		}),
		tag: Some("episode-1"),
		extras: Some(&extras),
		..Media::new("https://cdn.example.com/live?token=super-secret-value")
	};
	assert_eq!(
		format!("{media:?}"),
		concat!(
			r#"Media { uri: "[redacted]", mime_type: Some("application/x-mpegURL"), "#,
			r#"headers: {"Authorization": "[redacted]", "X-Client": "[redacted]"}, "#,
			"looping: false, playing: false, ",
			"audio: Audio { focus: false, pause_when_noisy: true, content_type: Some(Speech), usage: Some(Media) }, ",
			"buffering: Some(Buffering { min: 4s, max: 20s, for_playback: 500ms, after_rebuffer: 2s }), ",
			"wake_mode: Some(Network), ",
			r#"id3_emsg_schemes: ["urn:example:id3"], "#,
			r#"background: Some(Background { title: "Episode 1", artist: "The Podcast", "#,
			r#"artwork: Some(Uri("[redacted]")) }), "#,
			r#"tag: Some("episode-1"), extras: Some("[redacted]") }"#
		)
	);

	let mut app = TestApp::new();
	let _playback = app.update(|cx| Player::open(cx, &media).1);
	let [HostRequest::OpenStream { arguments, .. }] = &app.take_host_requests()[..] else {
		panic!("the app opens one stream");
	};
	assert!(
		arguments.ends_with(concat!(
			r#""uri":"https://cdn.example.com/live?token=super-secret-value","#,
			r#""mime_type":"application/x-mpegURL","#,
			r#""headers":{"Authorization":"Bearer super-secret-value","X-Client":"tv"},"#,
			r#""looping":false,"playing":false,"#,
			r#""audio":{"focus":false,"pause_when_noisy":true,"content_type":"speech","usage":"media"},"#,
			r#""buffering":{"min_millis":4000,"max_millis":20000,"#,
			r#""for_playback_millis":500,"after_rebuffer_millis":2000},"wake_mode":"network","#,
			r#""id3_emsg_schemes":["urn:example:id3"],"#,
			r#""background":{"title":"Episode 1","artist":"The Podcast","#,
			r#""artwork":{"uri":"https://example.com/art.png?token=super-secret-value"}},"#,
			r#""tag":"episode-1","extras":{"license_token":"super-secret-value"}}"#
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
			player.set_volume(cx, 0.25),
			player.set_looping(cx, false),
			player.seek_to_live(cx),
			player.prepare(cx),
			player.select_track(cx, TrackKind::Video, TrackSelection::Auto),
			player.select_track(
				cx,
				TrackKind::Audio,
				TrackSelection::Track("main:audio:1".to_owned()),
			),
			player.select_track(cx, TrackKind::Text, TrackSelection::Off),
			player.set_background(cx, &Background::new("Episode 2", "The Podcast")),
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
		r#"io.github.namecallfilter.gpui.video.set_volume {"player":2,"volume":0.25}"#,
		r#"io.github.namecallfilter.gpui.video.set_looping {"player":2,"looping":false}"#,
		r#"io.github.namecallfilter.gpui.video.seek_to_live {"player":2}"#,
		r#"io.github.namecallfilter.gpui.video.prepare {"player":2}"#,
		r#"io.github.namecallfilter.gpui.video.select_track {"player":2,"kind":"video","selection":"auto"}"#,
		r#"io.github.namecallfilter.gpui.video.select_track {"player":2,"kind":"audio","selection":{"track":"main:audio:1"}}"#,
		r#"io.github.namecallfilter.gpui.video.select_track {"player":2,"kind":"text","selection":"off"}"#,
		r#"io.github.namecallfilter.gpui.video.set_background {"player":2,"background":{"title":"Episode 2","artist":"The Podcast","artwork":null}}"#,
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
	assert_eq!(sent, [
		NATIVE_VIEW,
		r##"{"keep_screen_on":false,"player":2,"resize_mode":"fit","shutter_color":"#000000ff"}"##,
		NATIVE_TEXTURE_VIEW,
		r##"{"keep_screen_on":true,"player":2,"resize_mode":"zoom","shutter_color":"#00000000"}"##,
	]);
}

struct Shows(Player);

impl Render for Shows {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.child(self.0.view())
			.child(self.0.view_with(&PlayerViewOptions {
				resize_mode: ResizeMode::Zoom,
				surface_type: SurfaceType::Texture,
				keep_screen_on: true,
				shutter_color: transparent_black(),
			}))
	}
}
