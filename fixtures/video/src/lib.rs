//! Exercises the `gpui-android-video` Media3 player plugin alongside custom native views
//! (`"poster"` and `"caption"`), dynamic width/padding layout, focus tracking, Android media
//! session controls, keep-screen-on, picture-in-picture, replacing the player instance, a player
//! that cannot read its video, and an HLS stream with two qualities and timed metadata.

use std::sync::Arc;
use std::time::Duration;

use gpui::android::{
	AppExt, HostCall, HostItems, MeasuredElement, MediaAction, MediaSession, PictureInPicture,
	PlaybackState, SafeAreaElement, native_view,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, ClickEvent, FocusHandle, Image, ImageFormat, Pixels, Result,
	SharedString, Task, Window, WindowHandle, WindowOptions, div, px, rgb, white,
};
use gpui_android_video::{
	Buffering, Id3Frame, Media, Playback, PlaybackState as PlayerState, Player, TimedMetadata,
	VideoSelection, VideoTrack,
};
use serde::de::DeserializeOwned;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The width of the video while it is large, in dp, which with the padding around it fits a
/// phone screen 320 dp wide.
pub const LARGE: f32 = 240.;
/// The width of the video while it is small, in dp.
pub const SMALL: f32 = 200.;
/// The padding that frames the video, in dp.
pub const FRAME: f32 = 8.;
const RATIO: f32 = 16. / 9.;
/// The media session's artwork, 16 by 9 pixels of one color, which the app has in memory.
const ARTWORK: &[u8] = include_bytes!("artwork.png");
/// Where in the video a player that the app opens again starts.
pub const REOPENED_AT: Duration = Duration::from_secs(1);
const VIDEO: Media<'static> = Media {
	looping: true,
	playing: true,
	..Media::new("asset:///quadrants.mp4")
};
/// Each of its segments of a second has an ID3 tag with the segment's number. It is loaded a little
/// ahead, so that another quality comes soon after the app picks it.
const STREAM: Media<'static> = Media {
	looping: true,
	playing: true,
	buffering: Some(Buffering {
		min: Duration::from_secs(2),
		max: Duration::from_secs(2),
		for_playback: Duration::from_millis(500),
		after_rebuffer: Duration::from_secs(1),
	}),
	id3_emsg_schemes: &["urn:example:id3"],
	..Media::new("asset:///stream/stream.m3u8")
};

struct Opened {
	player: Player,
	_followed: [Task<()>; 3],
}

impl Opened {
	fn new(cx: &mut Context<Video>, media: &Media<'_>) -> Self {
		let (player, playback) = Player::open(cx, media);
		Self {
			player,
			_followed: [
				follow(cx, playback, Video::played),
				follow(cx, player.video_tracks(cx), |video, tracks, _| {
					video.controls.tracks = tracks;
				}),
				follow(cx, player.metadata(cx), Video::came_to),
			],
		}
	}
}

struct Controls {
	opened: Opened,
	playing: bool,
	status: SharedString,
	tracks: Vec<VideoTrack>,
	segment: SharedString,
	in_picture_in_picture: bool,
	pops_out_on_leaving: bool,
	/// Where the video and its frame are in the window, once the host has laid them out.
	video_bounds: Option<Bounds<Pixels>>,
	_followed: [Task<()>; 2],
}

/// The app's one screen.
pub struct Video {
	large: bool,
	poster: bool,
	framed: bool,
	caption: FocusHandle,
	artwork: Arc<Image>,
	controls: Controls,
}

impl Video {
	fn new(cx: &mut Context<Self>) -> Self {
		let opened = Opened::new(cx, &VIDEO);
		let picture_in_picture = cx.picture_in_picture_changes();
		let actions = cx.media_actions();
		Self {
			large: true,
			poster: false,
			framed: false,
			caption: cx.focus_handle(),
			artwork: Arc::new(Image::from_bytes(ImageFormat::Png, ARTWORK.to_vec())),
			controls: Controls {
				opened,
				playing: false,
				status: SharedString::default(),
				tracks: Vec::new(),
				segment: SharedString::default(),
				in_picture_in_picture: false,
				pops_out_on_leaving: false,
				video_bounds: None,
				_followed: [
					follow(cx, picture_in_picture, |video, shown, _| {
						video.controls.in_picture_in_picture = shown;
					}),
					follow(cx, actions, |video, action, cx| {
						let player = video.controls.opened.player;
						match action {
							MediaAction::Play => tell(cx, player.set_playing(cx, true)),
							MediaAction::Pause | MediaAction::Stop => {
								tell(cx, player.set_playing(cx, false));
							}
							MediaAction::SeekTo(position) => tell(cx, player.seek_to(cx, position)),
							// There is one video, and its session offers neither.
							MediaAction::SkipToNext | MediaAction::SkipToPrevious | _ => {}
						}
					}),
				],
			},
		}
	}

	fn played(&mut self, playback: Playback, cx: &mut Context<Self>) {
		self.controls.playing = playback.playing;
		self.controls.status = match (playback.error, playback.state) {
			(Some(error), _) => format!("Error {}", error.code).into(),
			(None, PlayerState::Idle) => "Idle".into(),
			(None, PlayerState::Buffering) => "Buffering".into(),
			(None, PlayerState::Ready) => "Ready".into(),
			(None, PlayerState::Ended) => "Ended".into(),
		};
		cx.set_media_session(Some(&MediaSession {
			title: "Quadrants".into(),
			artist: "gpui-android".into(),
			artwork: Some(Arc::clone(&self.artwork).into()),
			duration: playback.duration,
			state: if playback.playing {
				PlaybackState::Playing
			} else {
				PlaybackState::Paused
			},
			position: playback.position,
			..MediaSession::default()
		}));
		cx.set_keep_screen_on(playback.playing);
		self.pop_out_on_leaving(cx);
	}

	fn came_to(&mut self, metadata: TimedMetadata, _cx: &mut Context<Self>) {
		for frame in metadata.frames {
			if let Id3Frame::Text { values, .. } = frame {
				self.controls.segment = format!("Segment {}", values.join(", ")).into();
			}
		}
	}

	fn select(&self, cx: &App, selection: VideoSelection) {
		tell(cx, self.controls.opened.player.select_video(cx, selection));
	}

	fn select_smallest(&mut self, cx: &mut Context<Self>) {
		let tracks = &self.controls.tracks;
		if let Some(smallest) = tracks.iter().min_by_key(|track| track.height) {
			self.select(cx, VideoSelection::Track(smallest.id.clone()));
		}
	}

	fn reopen(&mut self, cx: &mut Context<Self>) {
		let opened = Opened::new(cx, &Media {
			playing: false,
			..VIDEO
		});
		tell(cx, opened.player.seek_to(cx, REOPENED_AT));
		self.controls.opened = opened;
	}

	fn open_missing(&mut self, cx: &mut Context<Self>) {
		self.controls.opened = Opened::new(cx, &Media::new("asset:///missing.mp4"));
	}

	fn open_stream(&mut self, cx: &mut Context<Self>) {
		self.controls.opened = Opened::new(cx, &STREAM);
	}

	fn stream_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let tracks = self.controls.tracks.iter();
		let heights = tracks
			.filter(|track| track.selected)
			.filter_map(|track| track.height);
		let plays: Vec<_> = heights.map(|height| format!("{height}p")).collect();
		div()
			.flex()
			.flex_wrap()
			.items_center()
			.gap(px(16.))
			.child(button(cx, "stream", "Open stream", Self::open_stream))
			.child(button(cx, "smallest", "Smallest", Self::select_smallest))
			.child(button(cx, "audio", "Audio only", |video, cx| {
				video.select(cx, VideoSelection::Off);
			}))
			.child(if plays.is_empty() {
				"Plays no video".to_owned()
			} else {
				format!("Plays {}", plays.join(" or "))
			})
			.child(self.controls.segment.clone())
	}

	fn picture_in_picture(&self) -> PictureInPicture {
		PictureInPicture {
			aspect_ratio: RATIO,
			source_rect_hint: self.controls.video_bounds,
		}
	}

	fn pop_out_on_leaving(&self, cx: &App) {
		let pops_out = self.controls.playing && self.controls.pops_out_on_leaving;
		cx.set_picture_in_picture_on_leave(pops_out.then(|| self.picture_in_picture()));
	}

	fn player_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let Controls {
			playing,
			pops_out_on_leaving,
			..
		} = self.controls;
		div()
			.flex()
			.gap_x(px(16.))
			.child(button(
				cx,
				"play",
				if playing { "Pause" } else { "Play" },
				|video, cx| {
					let player = video.controls.opened.player;
					tell(cx, player.set_playing(cx, !video.controls.playing));
				},
			))
			.child(button(cx, "pop-out", "Pop out", |video, cx| {
				cx.foreground_executor()
					.spawn(cx.enter_picture_in_picture(video.picture_in_picture()))
					.detach_and_log_err(cx);
			}))
			.child(button(
				cx,
				"on-leaving",
				if pops_out_on_leaving {
					"Stay on leaving"
				} else {
					"Pop out on leaving"
				},
				|video, cx| {
					video.controls.pops_out_on_leaving ^= true;
					video.pop_out_on_leaving(cx);
				},
			))
	}
}

fn follow<T: DeserializeOwned + 'static>(
	cx: &mut Context<Video>, mut items: HostItems<T>,
	on_item: fn(&mut Video, T, &mut Context<Video>),
) -> Task<()> {
	cx.spawn(async move |video, cx| {
		while let Some(item) = items.next().await {
			let item = item.expect("the app's Android code gives what the app reads");
			let followed = video.update(cx, |video, cx| {
				on_item(video, item, cx);
				cx.notify();
			});
			if followed.is_err() {
				return;
			}
		}
	})
}

fn tell(cx: &App, call: HostCall<()>) {
	cx.foreground_executor().spawn(call).detach_and_log_err(cx);
}

impl Render for Video {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let video = if self.poster {
			native_view("poster")
		} else {
			let mut video = self.controls.opened.player.view();
			video.style().aspect_ratio = Some(RATIO);
			video
		};
		if self.controls.in_picture_in_picture {
			// The video is where it is in the tree on the whole screen, which keeps its Android view.
			return div()
				.size_full()
				.child(div().id("video").child(video.w_full()));
		}
		let video = video.w(px(if self.large { LARGE } else { SMALL }));
		let frame = px(if self.framed { FRAME } else { 0. });
		// The root is the whole window, so where its child is in it is where it is in the window.
		let laid_out = cx.listener(|video: &mut Self, bounds: &Bounds<Pixels>, _, cx| {
			video.controls.video_bounds = Some(*bounds);
			video.pop_out_on_leaving(cx);
		});
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			// The frame is the video's background showing through its padding. The device tests check
			// that a change of padding alone lays the video's view out again, so nothing else may: the
			// video is in a block, which does not measure a view whose size its style decides, and always
			// has its background, as a view's first background asks for a layout.
			.child(
				div()
					.id("video")
					.on_layout(laid_out)
					.child(video.p(frame).bg(white())),
			)
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.child(button(
						cx,
						"resize",
						if self.large { "Shrink" } else { "Grow" },
						|video, _| video.large ^= true,
					))
					.child(button(
						cx,
						"poster",
						if self.poster { "Video" } else { "Poster" },
						|video, _| video.poster ^= true,
					))
					.child(button(
						cx,
						"frame",
						if self.framed { "Unframe" } else { "Frame" },
						|video, _| video.framed ^= true,
					)),
			)
			.child(
				native_view("caption")
					.px(px(16.))
					.py(px(8.))
					.bg(rgb(0x2b_2d31))
					.track_focus(&self.caption),
			)
			.child(if self.caption.is_focused(window) {
				"Caption: focused"
			} else {
				"Caption: not focused"
			})
			.child(
				div()
					.id("focus-caption")
					.p(px(12.))
					.bg(rgb(0x58_65f2))
					.child("Focus caption")
					.on_click(
						cx.listener(|video: &mut Video, _: &ClickEvent, window, cx| {
							video.caption.focus(window, cx);
						}),
					),
			)
			.child(self.player_buttons(cx))
			.child(
				div()
					.flex()
					.items_center()
					.gap_x(px(16.))
					.child(button(cx, "reopen", "Reopen at 1 s", Self::reopen))
					.child(button(cx, "missing", "Open missing", Self::open_missing))
					.child(self.controls.status.clone()),
			)
			.child(self.stream_controls(cx))
	}
}

fn button(
	cx: &mut Context<Video>, id: &'static str, label: &'static str,
	click: fn(&mut Video, &mut Context<Video>),
) -> impl IntoElement + use<> {
	let on_click = cx.listener(move |video: &mut Video, _: &ClickEvent, _, cx| {
		click(video, cx);
		cx.notify();
	});
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.child(label)
		.on_click(on_click)
}

/// Opens the app's window, with the video large and neither a poster nor framed.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Video>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Video::new))
}
