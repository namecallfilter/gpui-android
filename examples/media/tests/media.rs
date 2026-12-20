use std::collections::HashMap;
use std::time::Duration;
use std::{iter, thread};

use gpui::android::{Environment, HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui::{px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

const PLAYBACK: &str = "io.github.namecallfilter.gpui.video.playback";
const MEDIA_ACTIONS: &str = "gpui.media_actions";
const PICTURE_IN_PICTURE_CHANGES: &str = "gpui.picture_in_picture_changes";
const SEEK_TO: &str = "call io.github.namecallfilter.gpui.video.seek_to ";

struct Media {
	app: TestApp,
	batches: Vec<Vec<u8>>,
	streams: HashMap<&'static str, RequestId>,
}

impl Media {
	fn open() -> Self {
		let mut app = TestApp::new();
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(412.), px(915.));
			environment
		});
		app.update(media::open).expect("the app has no window yet");
		let mut media = Self {
			app,
			batches: Vec::new(),
			streams: HashMap::new(),
		};
		media.requests();
		media
	}

	fn requests(&mut self) -> Vec<String> {
		self.app
			.take_host_requests()
			.into_iter()
			.map(|request| match request {
				HostRequest::OpenStream {
					request,
					name,
					arguments,
				} => {
					self.streams.insert(name, request);
					format!("open {name} {arguments}")
				}
				HostRequest::Call {
					name, arguments, ..
				} => format!("call {name} {arguments}"),
				other => format!("{other:?}"),
			})
			.collect()
	}

	fn animations(&mut self) -> Vec<f32> {
		let batches = self.app.take_batches();
		let targets = batches
			.iter()
			.flat_map(|bytes| {
				let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
				batch
					.ops()
					.filter_map(|op| match op {
						Op::AnimateValue { target, .. } => Some(target),
						_ => None,
					})
					.collect::<Vec<_>>()
			})
			.collect();
		self.batches.extend(batches);
		targets
	}

	fn find(&mut self, label: &str, within: &str) -> NodeId {
		self.animations();
		let within = self
			.app
			.find_tag(within)
			.unwrap_or_else(|| panic!("nothing is tagged {within:?}"));
		let mut labels: HashMap<NodeId, String> = HashMap::new();
		let mut clickable: HashMap<NodeId, bool> = HashMap::new();
		let mut parents: HashMap<NodeId, NodeId> = HashMap::new();
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				match op {
					Op::SetProps { node, props } => {
						for change in props {
							match change {
								PropChange::Set(
									Prop::Text(text) | Prop::AccessibilityLabel(text),
								) => {
									labels.insert(node, text.to_owned());
								}
								PropChange::Set(Prop::Clickable(on)) => {
									clickable.insert(node, on);
								}
								_ => {}
							}
						}
					}
					Op::SetChildren { node, children } => {
						parents.extend(children.map(|child| (child, node)));
					}
					Op::Delete { node } => {
						labels.remove(&node);
						parents.remove(&node);
					}
					_ => {}
				}
			}
		}
		let ancestors = |node| iter::successors(Some(node), |node| parents.get(node).copied());
		let found: Vec<NodeId> = labels
			.iter()
			.filter(|(node, text)| *text == label && ancestors(**node).any(|node| node == within))
			.filter_map(|(&node, _)| {
				ancestors(node).find(|node| clickable.get(node) == Some(&true))
			})
			.collect();
		let [node] = found[..] else {
			panic!("one node reads {label:?}, not {found:?}");
		};
		node
	}

	fn press(&mut self, label: &str, within: &str) {
		let node = self.find(label, within);
		self.app.click(node);
	}

	fn tap_tag(&mut self, tag: &str) {
		let node = self
			.app
			.find_tag(tag)
			.unwrap_or_else(|| panic!("nothing is tagged {tag:?}"));
		self.app.click(node);
	}

	fn stream_item(&mut self, name: &str, value: &str) {
		let request = self.streams[name];
		self.app.send(HostEvent::StreamItem {
			request,
			value: value.to_owned(),
		});
	}
}

fn plays(requests: &[String]) -> bool {
	requests.iter().any(|request| {
		request.starts_with(&format!("open {PLAYBACK} "))
			&& request.contains(r#""uri":"asset:///media/sample.mp4""#)
			&& request.contains(r#""playing":true"#)
	})
}

fn session_title(requests: &[String]) -> Option<&str> {
	requests
		.iter()
		.rev()
		.filter(|request| request.starts_with("call gpui.set_media_session "))
		.find_map(|request| request.split(r#""title":""#).nth(1)?.split('"').next())
}

#[test]
fn tapping_an_episode_plays_it_and_tells_the_media_session() {
	let mut media = Media::open();
	media.tap_tag("episode-3");
	let requests = media.requests();
	assert!(plays(&requests), "{requests:#?}");
	assert_eq!(
		session_title(&requests),
		Some("Why coffee costs what it costs"),
		"{requests:#?}"
	);
	assert!(
		requests.iter().any(|request| request.starts_with("Cancel")),
		"the player of the episode that was on closes: {requests:#?}"
	);
}

#[test]
fn the_queue_plays_on_from_the_mini_player_and_from_the_media_session() {
	let mut media = Media::open();
	media.tap_tag("episode-3");
	media.requests();

	media.press("Next episode", "mini-player");
	let requests = media.requests();
	assert!(plays(&requests), "{requests:#?}");
	assert_eq!(
		session_title(&requests),
		Some("Harbor Lights, live in one take")
	);

	media.stream_item(MEDIA_ACTIONS, r#""skip_to_next""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("What the anemone knows")
	);

	media.stream_item(MEDIA_ACTIONS, r#""skip_to_previous""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("Harbor Lights, live in one take"),
		"previous goes back to the episode that was on before"
	);
}

#[test]
fn an_episode_plays_on_from_where_it_had_played_to() {
	let mut media = Media::open();
	media.tap_tag("episode-3");
	media.requests();
	media.stream_item(
		PLAYBACK,
		concat!(
			r#"{"playing":true,"is_playing":true,"state":"ready","position_millis":0,"#,
			r#""buffered_millis":60000,"duration_millis":60000,"speed":1}"#
		),
	);
	thread::sleep(Duration::from_millis(100));
	media.tap_tag("episode-0");
	media.requests();

	media.tap_tag("episode-3");
	let requests = media.requests();
	let millis: u64 = requests
		.iter()
		.find_map(|request| request.strip_prefix(SEEK_TO))
		.and_then(|arguments| arguments.split(r#""millis":"#).nth(1)?.strip_suffix('}'))
		.unwrap_or_else(|| panic!("the episode is moved to where it was: {requests:#?}"))
		.parse()
		.unwrap();
	assert!(millis >= 100, "it had played {millis} ms");
}

#[test]
fn going_back_to_an_episode_takes_it_out_of_the_queue() {
	let mut media = Media::open();
	for episode in ["episode-3", "episode-0", "episode-3"] {
		media.tap_tag(episode);
	}
	media.stream_item(MEDIA_ACTIONS, r#""skip_to_previous""#);
	media.stream_item(MEDIA_ACTIONS, r#""skip_to_previous""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("Why coffee costs what it costs")
	);

	media.stream_item(MEDIA_ACTIONS, r#""skip_to_next""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("The island that never was")
	);
	media.stream_item(MEDIA_ACTIONS, r#""skip_to_next""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("Harbor Lights, live in one take"),
		"the episode that was on is not queued again"
	);
}

#[test]
fn an_episode_that_ends_plays_the_next_in_the_queue() {
	let mut media = Media::open();
	media.tap_tag("episode-3");
	media.requests();

	media.stream_item(
		PLAYBACK,
		concat!(
			r#"{"playing":true,"is_playing":false,"state":"ended","position_millis":59950,"#,
			r#""buffered_millis":60000,"duration_millis":60000,"speed":1}"#
		),
	);
	let requests = media.requests();
	assert!(plays(&requests), "{requests:#?}");
	assert_eq!(
		session_title(&requests),
		Some("Harbor Lights, live in one take")
	);
}

#[test]
fn a_speed_holds_for_the_episodes_that_play_after_it() {
	let mut media = Media::open();
	media.press("1.5×", "now-playing");
	let requests = media.requests();
	assert!(
		requests.contains(
			&r#"call io.github.namecallfilter.gpui.video.set_speed {"player":1,"speed":1.5}"#
				.to_owned()
		),
		"{requests:#?}"
	);

	media.tap_tag("episode-3");
	let requests = media.requests();
	assert!(
		requests.contains(
			&r#"call io.github.namecallfilter.gpui.video.set_speed {"player":2,"speed":1.5}"#
				.to_owned()
		),
		"{requests:#?}"
	);
	assert!(
		requests.iter().any(
			|request| request.starts_with("call gpui.set_media_session ")
				&& request.contains(r#""speed":1.5"#)
		),
		"{requests:#?}"
	);
}

#[test]
fn the_mini_player_opens_the_sheet_and_back_closes_it() {
	let mut media = Media::open();
	media.animations();

	media.tap_tag("mini-player");
	assert_eq!(media.animations(), [1.]);

	let sheet = media
		.app
		.find_tag("now-playing")
		.expect("the sheet is on screen");
	media.app.back(sheet, false);
	assert_eq!(media.animations(), [0.]);
}

#[test]
fn a_button_in_a_row_or_the_mini_player_does_only_its_own_job() {
	let mut media = Media::open();
	media.animations();

	media.press("Play", "mini-player");
	assert!(media.animations().is_empty(), "the sheet stays closed");

	media.requests();
	media.press("Add to queue", "episode-0");
	let requests = media.requests();
	assert!(
		!plays(&requests),
		"the episode is queued, not played: {requests:#?}"
	);
}

#[test]
fn picture_in_picture_shows_only_the_video() {
	let mut media = Media::open();
	assert!(media.app.find_tag("mini-player").is_some());

	media.stream_item(PICTURE_IN_PICTURE_CHANGES, "true");
	assert_eq!(media.app.find_tag("mini-player"), None);
	assert_eq!(media.app.find_tag("episode-3"), None);

	media.stream_item(PICTURE_IN_PICTURE_CHANGES, "false");
	assert!(media.app.find_tag("mini-player").is_some());
}

#[test]
fn a_video_pauses_once_the_app_is_out_of_sight_and_a_podcast_plays_on() {
	let mut media = Media::open();
	media.app.activity_started(true);
	media.tap_tag("episode-3");
	media.requests();
	media.app.activity_started(false);
	let requests = media.requests();
	assert!(
		!requests
			.iter()
			.any(|request| request.contains(".set_playing ")),
		"{requests:#?}"
	);

	media.app.activity_started(true);
	media.stream_item(MEDIA_ACTIONS, r#""skip_to_next""#);
	assert_eq!(
		session_title(&media.requests()),
		Some("Harbor Lights, live in one take")
	);
	media.app.activity_started(false);
	let requests = media.requests();
	assert!(
		requests.contains(
			&r#"call io.github.namecallfilter.gpui.video.set_playing {"player":3,"playing":false}"#
				.to_owned()
		),
		"{requests:#?}"
	);
}
