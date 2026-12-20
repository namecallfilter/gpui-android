//! What the app plays: the episode that is on and its player, the queue of episodes after it, how
//! far the user has got through each, and how fast it plays. Android's media session tells of it
//! and takes the buttons of the picture-in-picture window and of headsets, and a video that plays
//! can go into picture-in-picture as the user leaves the app.

use std::time::{Duration, Instant};

use gpui::android::{AppExt, HostCall, HostItems, MediaAction, MediaSession, PlaybackState};
use gpui::prelude::*;
use gpui::{App, Entity, Task, Window};
use gpui_android_video::{Media, Playback, Player};
use serde::de::DeserializeOwned;

use crate::catalog::{EpisodeId, Format, SAMPLE, VIDEO_RATIO};

/// How far back the skip back button moves.
pub const SKIP_BACK: Duration = Duration::from_secs(15);

/// How far forward the skip forward button moves.
pub const SKIP_FORWARD: Duration = Duration::from_secs(30);

const RESTART_AFTER: Duration = Duration::from_secs(3);

/// How fast the episodes play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Speed {
	#[default]
	Normal,
	Faster,
	Fast,
	Double,
}

impl Speed {
	pub const ALL: [Self; 4] = [Self::Normal, Self::Faster, Self::Fast, Self::Double];

	/// How many times its own speed an episode plays at.
	#[must_use]
	pub fn factor(self) -> f32 {
		match self {
			Self::Normal => 1.,
			Self::Faster => 1.25,
			Self::Fast => 1.5,
			Self::Double => 2.,
		}
	}

	#[must_use]
	pub fn label(self) -> &'static str {
		match self {
			Self::Normal => "1×",
			Self::Faster => "1.25×",
			Self::Fast => "1.5×",
			Self::Double => "2×",
		}
	}
}

/// How far the user has got through an episode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Progress {
	#[default]
	New,
	Started {
		position: Duration,
		duration: Duration,
	},
	Played,
}

struct Current {
	episode: EpisodeId,
	player: Player,
	// Last player snapshot and receipt time; player only emits on changes, so position is extrapolated.
	told: Option<(Playback, Instant)>,
	_playback: Task<()>,
}

impl Current {
	fn open(episode: EpisodeId, playing: bool, cx: &mut Context<Session>) -> Self {
		let (player, playback) = Player::open(cx, &Media {
			playing,
			..Media::new(SAMPLE)
		});
		Self {
			episode,
			player,
			told: None,
			_playback: follow(cx, playback, move |session, playback, cx| {
				session.played(episode, playback, cx);
			}),
		}
	}

	fn duration(&self) -> Option<Duration> {
		self.told
			.as_ref()
			.and_then(|(playback, _)| playback.duration)
	}

	fn position(&self, speed: Speed) -> Duration {
		let Some((playback, at)) = &self.told else {
			return Duration::ZERO;
		};
		let position = if playback.playing && !playback.ended {
			playback.position + at.elapsed().mul_f32(speed.factor())
		} else {
			playback.position
		};
		playback.duration.map_or(position, |end| position.min(end))
	}

	fn ended(&self) -> bool {
		self.told
			.as_ref()
			.is_some_and(|(playback, _)| playback.ended)
	}
}

/// What the app plays.
pub struct Session {
	current: Option<Current>,
	queue: Vec<EpisodeId>,
	history: Vec<EpisodeId>,
	progress: Vec<Progress>,
	speed: Speed,
	// No Android media session is published until the user plays something.
	started: bool,
	in_picture_in_picture: bool,
	picture_in_picture_on_leave: bool,
	_followed: [Task<()>; 2],
}

impl Session {
	/// A session with `current` ready to play, paused, and `queue` after it.
	pub fn new(current: EpisodeId, queue: Vec<EpisodeId>, cx: &mut Context<Self>) -> Self {
		let picture_in_picture = cx.picture_in_picture_changes();
		let actions = cx.media_actions();
		Self {
			current: Some(Current::open(current, false, cx)),
			queue,
			history: Vec::new(),
			progress: vec![Progress::New; EpisodeId::all().count()],
			speed: Speed::default(),
			started: false,
			in_picture_in_picture: false,
			picture_in_picture_on_leave: true,
			_followed: [
				follow(cx, picture_in_picture, |session, shown, cx| {
					session.in_picture_in_picture = shown;
					cx.notify();
				}),
				follow(cx, actions, Self::act),
			],
		}
	}

	#[must_use]
	pub fn current(&self) -> Option<EpisodeId> {
		self.current.as_ref().map(|current| current.episode)
	}

	/// The player of the current episode, which a video's view shows.
	#[must_use]
	pub fn player(&self) -> Option<Player> {
		self.current.as_ref().map(|current| current.player)
	}

	#[must_use]
	pub fn queue(&self) -> &[EpisodeId] {
		&self.queue
	}

	#[must_use]
	pub fn progress(&self, episode: EpisodeId) -> Progress {
		self.progress[episode.index()]
	}

	#[must_use]
	pub fn speed(&self) -> Speed {
		self.speed
	}

	/// Whether the current episode plays, which it does not once it has ended.
	#[must_use]
	pub fn is_playing(&self) -> bool {
		self.current.as_ref().is_some_and(|current| {
			current
				.told
				.as_ref()
				.is_some_and(|(playback, _)| playback.playing)
				&& !current.ended()
		})
	}

	/// Where the current episode is now.
	#[must_use]
	pub fn position(&self) -> Duration {
		self.current
			.as_ref()
			.map_or(Duration::ZERO, |current| current.position(self.speed))
	}

	/// How long the current episode is, once its player has read it.
	#[must_use]
	pub fn duration(&self) -> Option<Duration> {
		self.current.as_ref().and_then(Current::duration)
	}

	#[must_use]
	pub fn in_picture_in_picture(&self) -> bool {
		self.in_picture_in_picture
	}

	#[must_use]
	pub fn picture_in_picture_on_leave(&self) -> bool {
		self.picture_in_picture_on_leave
	}

	/// Plays `episode`, from where the user left it, taking it out of the queue. The episode that
	/// was on goes into the history that "previous" goes back through.
	pub fn play(&mut self, episode: EpisodeId, cx: &mut Context<Self>) {
		if self.current() == Some(episode) {
			self.set_playing(true, cx);
			return;
		}
		if let Some(previous) = self.current() {
			self.history.push(previous);
		}
		self.queue.retain(|queued| *queued != episode);
		self.open(episode, cx);
	}

	/// Plays the current episode if it is paused or has ended, and pauses it if it plays.
	pub fn toggle_playing(&mut self, cx: &mut Context<Self>) {
		let playing = self.is_playing();
		self.set_playing(!playing, cx);
	}

	/// Moves the current episode to `position`.
	pub fn seek_to(&mut self, position: Duration, cx: &mut Context<Self>) {
		let Some(current) = &mut self.current else {
			return;
		};
		tell(cx, current.player.seek_to(cx, position));
		// The slider stays where the user put it until the player tells of the seek.
		if let Some((playback, at)) = &mut current.told {
			playback.position = playback
				.duration
				.map_or(position, |duration| position.min(duration));
			*at = Instant::now();
		}
		cx.notify();
	}

	/// Moves the current episode back [`SKIP_BACK`].
	pub fn skip_back(&mut self, cx: &mut Context<Self>) {
		self.seek_to(self.position().saturating_sub(SKIP_BACK), cx);
	}

	/// Moves the current episode forward [`SKIP_FORWARD`].
	pub fn skip_forward(&mut self, cx: &mut Context<Self>) {
		self.seek_to(self.position() + SKIP_FORWARD, cx);
	}

	/// Plays the first episode of the queue, if it has one.
	pub fn next(&mut self, cx: &mut Context<Self>) {
		if let Some(&next) = self.queue.first() {
			self.play(next, cx);
		}
	}

	/// Starts the current episode again if it has played a while or nothing played before it, and
	/// otherwise plays the one before it, putting the current one back at the head of the queue.
	pub fn previous(&mut self, cx: &mut Context<Self>) {
		if self.position() > RESTART_AFTER {
			self.seek_to(Duration::ZERO, cx);
			return;
		}
		let (Some(previous), Some(current)) = (self.history.pop(), self.current()) else {
			self.seek_to(Duration::ZERO, cx);
			return;
		};
		self.queue.retain(|queued| *queued != previous);
		self.queue.insert(0, current);
		self.open(previous, cx);
	}

	/// Whether `episode` is in the queue.
	#[must_use]
	pub fn is_queued(&self, episode: EpisodeId) -> bool {
		self.queue.contains(&episode)
	}

	/// Puts `episode` at the end of the queue, or takes it out if it is there. The current episode
	/// is not queued.
	pub fn toggle_queued(&mut self, episode: EpisodeId, cx: &mut Context<Self>) {
		if self.is_queued(episode) {
			self.queue.retain(|queued| *queued != episode);
		} else if self.current() != Some(episode) {
			self.queue.push(episode);
		}
		self.publish(cx);
		cx.notify();
	}

	pub fn clear_queue(&mut self, cx: &mut Context<Self>) {
		self.queue.clear();
		self.publish(cx);
		cx.notify();
	}

	pub fn set_speed(&mut self, speed: Speed, cx: &mut Context<Self>) {
		// Where the episode is moves on at the new speed from here.
		let position = self.position();
		self.speed = speed;
		if let Some(current) = &mut self.current {
			tell(cx, current.player.set_speed(cx, speed.factor()));
			if let Some((playback, at)) = &mut current.told {
				playback.position = position;
				*at = Instant::now();
			}
		}
		self.publish(cx);
		cx.notify();
	}

	/// Shows the current episode's video in picture-in-picture.
	pub fn enter_picture_in_picture(&self, cx: &App) {
		cx.foreground_executor()
			.spawn(cx.enter_picture_in_picture(VIDEO_RATIO))
			.detach_and_log_err(cx);
	}

	pub fn set_picture_in_picture_on_leave(&mut self, on_leave: bool, cx: &mut Context<Self>) {
		self.picture_in_picture_on_leave = on_leave;
		self.follow_playing(cx);
		cx.notify();
	}

	/// Pauses the current episode if it is a video, which no one sees while the app is stopped, as
	/// once the user closes its picture-in-picture window.
	pub fn pause_video(&mut self, cx: &mut Context<Self>) {
		if self
			.current()
			.is_some_and(|episode| episode.show().format == Format::Video)
		{
			self.set_playing(false, cx);
		}
	}

	fn open(&mut self, episode: EpisodeId, cx: &mut Context<Self>) {
		self.note_progress();
		let current = Current::open(episode, true, cx);
		if let Progress::Started { position, .. } = self.progress(episode) {
			tell(cx, current.player.seek_to(cx, position));
		}
		if self.speed != Speed::Normal {
			tell(cx, current.player.set_speed(cx, self.speed.factor()));
		}
		self.current = Some(current);
		self.started = true;
		self.publish(cx);
		self.follow_playing(cx);
		cx.notify();
	}

	fn set_playing(&mut self, playing: bool, cx: &mut Context<Self>) {
		let Some(current) = &self.current else {
			return;
		};
		if playing && current.ended() {
			tell(cx, current.player.seek_to(cx, Duration::ZERO));
		}
		tell(cx, current.player.set_playing(cx, playing));
		self.started |= playing;
	}

	fn played(&mut self, episode: EpisodeId, playback: Playback, cx: &mut Context<Self>) {
		let Some(current) = self
			.current
			.as_mut()
			.filter(|current| current.episode == episode)
		else {
			return;
		};
		current.told = Some((playback, Instant::now()));
		let ended = current.ended();
		self.note_progress();
		if ended && !self.queue.is_empty() {
			self.next(cx);
			return;
		}
		self.publish(cx);
		self.follow_playing(cx);
		cx.notify();
	}

	fn note_progress(&mut self) {
		let Some(current) = &self.current else {
			return;
		};
		let position = current.position(self.speed);
		self.progress[current.episode.index()] = match (current.ended(), current.duration()) {
			(true, _) => Progress::Played,
			(false, Some(duration)) if position > Duration::ZERO => {
				Progress::Started { position, duration }
			}
			(false, _) => return,
		};
	}

	fn act(&mut self, action: MediaAction, cx: &mut Context<Self>) {
		match action {
			MediaAction::Play => self.set_playing(true, cx),
			MediaAction::Pause | MediaAction::Stop => self.set_playing(false, cx),
			MediaAction::SeekTo(position) => self.seek_to(position, cx),
			MediaAction::SkipToNext => self.next(cx),
			MediaAction::SkipToPrevious => self.previous(cx),
			// The session offers no other.
			_ => {}
		}
	}

	fn publish(&self, cx: &App) {
		let Some(current) = self.current.as_ref().filter(|_| self.started) else {
			return;
		};
		let episode = current.episode.episode();
		let show = current.episode.show();
		let state = if self.is_playing() {
			PlaybackState::Playing
		} else {
			PlaybackState::Paused
		};
		let session = MediaSession::new(episode.title, show.title)
			.with_artwork(show.cover())
			.with_duration(current.duration())
			.with_state(state)
			.with_position(current.position(self.speed))
			.with_speed(self.speed.factor())
			.with_next(!self.queue.is_empty())
			.with_previous(true);
		cx.set_media_session(Some(&session));
	}

	fn follow_playing(&self, cx: &App) {
		let video_plays = self.is_playing()
			&& self
				.current()
				.is_some_and(|episode| episode.show().format == Format::Video);
		cx.set_keep_screen_on(video_plays);
		cx.set_picture_in_picture_on_leave(
			(video_plays && self.picture_in_picture_on_leave).then_some(VIDEO_RATIO.into()),
		);
	}
}

pub(crate) fn command<E: ?Sized>(
	session: &Entity<Session>, command: impl Fn(&mut Session, &E, &mut Context<Session>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	let session = session.clone();
	move |event, _, cx| {
		// Prevent clicks on nested controls from triggering the parent row or mini-player.
		cx.stop_propagation();
		session.update(cx, |session, cx| command(session, event, cx));
	}
}

fn follow<T: DeserializeOwned + 'static>(
	cx: &mut Context<Session>, mut items: HostItems<T>,
	on_item: impl Fn(&mut Session, T, &mut Context<Session>) + 'static,
) -> Task<()> {
	cx.spawn(async move |session, cx| {
		while let Some(item) = items.next().await {
			let item = item.expect("the host gives what the app reads");
			if session
				.update(cx, |session, cx| on_item(session, item, cx))
				.is_err()
			{
				return;
			}
		}
	})
}

fn tell(cx: &App, call: HostCall<()>) {
	cx.foreground_executor().spawn(call).detach_and_log_err(cx);
}
