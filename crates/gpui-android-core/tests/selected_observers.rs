//! An observer of a part of an entity is told of a notify of the entity only when it changed the
//! part, so a view that keeps the part is rendered only for that.

use gpui::android::{AppExt, ContextExt, NotifySource, RenderCause, TestApp};
use gpui::prelude::*;
use gpui::{App, Entity, Subscription, Window, WindowOptions, div};

/// What a player plays, and how far into it.
struct Player {
	track: u32,
	position: u32,
}

fn new_player(cx: &mut App) -> Entity<Player> {
	cx.new(|_| Player {
		track: 1,
		position: 0,
	})
}

fn play(player: &Entity<Player>, track: u32, cx: &mut App) {
	player.update(cx, |player, cx| {
		player.track = track;
		cx.notify();
	});
}

fn seek(player: &Entity<Player>, position: u32, cx: &mut App) {
	player.update(cx, |player, cx| {
		player.position = position;
		cx.notify();
	});
}

/// Shows the track that a player plays, which it keeps rather than reading the player in its
/// render, and logs the tracks that its observers of the track are told of: one of them with the
/// window.
struct TrackTitle {
	track: u32,
	told: Vec<u32>,
	told_in_window: Vec<u32>,
	renders: usize,
	_player: [Subscription; 2],
}

impl TrackTitle {
	fn new(player: &Entity<Player>, window: &mut Window, cx: &mut Context<Self>) -> Self {
		let track = |player: &Player, _: &App| player.track;
		Self {
			track: player.read(cx).track,
			told: Vec::new(),
			told_in_window: Vec::new(),
			renders: 0,
			_player: [
				cx.observe_selected(player, track, |title, _, track, cx| {
					title.track = *track;
					title.told.push(*track);
					cx.notify();
				}),
				cx.observe_selected_in(player, window, track, |title, _, track, _, _| {
					title.told_in_window.push(*track);
				}),
			],
		}
	}
}

impl Render for TrackTitle {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div().child(format!("track {}", self.track))
	}
}

fn open_title(app: &mut TestApp) -> (Entity<Player>, Entity<TrackTitle>) {
	app.update(|cx| {
		let player = new_player(cx);
		let mut title = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let root = cx.new(|cx| TrackTitle::new(&player, window, cx));
			title.insert(root).clone()
		})
		.expect("the app has no window yet");
		(player, title.expect("the window is opened with its root"))
	})
}

/// The tracks that the title was told of, and how many times it was rendered.
fn told_and_renders(app: &mut TestApp, title: &Entity<TrackTitle>) -> (Vec<u32>, usize) {
	app.update(|cx| {
		let title = title.read(cx);
		assert_eq!(
			title.told_in_window, title.told,
			"both observers are told of the same changes"
		);
		(title.told.clone(), title.renders)
	})
}

#[test]
fn a_change_to_another_part_is_told_to_no_one_and_renders_nothing() {
	let mut app = TestApp::new();
	let (player, title) = open_title(&mut app);

	app.update(|cx| seek(&player, 30, cx));

	assert_eq!(told_and_renders(&mut app, &title), (vec![], 1));
}

#[test]
fn a_change_to_the_part_is_told_with_it_and_renders_the_view_that_keeps_it() {
	let mut app = TestApp::new();
	let (player, title) = open_title(&mut app);

	app.update(|cx| play(&player, 2, cx));

	assert_eq!(told_and_renders(&mut app, &title), (vec![2], 2));
	let renders = app.update(|cx| cx.last_renders().to_vec());
	let [render] = renders.as_slice() else {
		panic!("only the title was notified, and the window rendered {renders:?}");
	};
	assert_eq!(render.view, title.entity_id());
	let RenderCause::Notified(notifications) = &render.cause else {
		panic!(
			"the title notified itself, and was rendered for {:?}",
			render.cause
		);
	};
	let sources: Vec<NotifySource> = notifications.iter().map(|n| n.source).collect();
	assert!(
		matches!(sources.as_slice(), [NotifySource::Observer { entity, .. }] if *entity == player.entity_id()),
		"{sources:?}"
	);
}

#[test]
fn a_part_changed_and_changed_back_in_one_turn_is_told_to_no_one() {
	let mut app = TestApp::new();
	let (player, title) = open_title(&mut app);

	app.update(|cx| {
		play(&player, 2, cx);
		play(&player, 1, cx);
	});

	assert_eq!(told_and_renders(&mut app, &title), (vec![], 1));
}

#[test]
fn a_part_changed_and_changed_back_in_two_turns_is_told_both_times() {
	let mut app = TestApp::new();
	let (player, title) = open_title(&mut app);

	app.update(|cx| play(&player, 2, cx));
	app.update(|cx| play(&player, 1, cx));

	assert_eq!(told_and_renders(&mut app, &title), (vec![2, 1], 3));
}

#[test]
fn of_changes_to_the_part_in_one_turn_the_last_is_told() {
	let mut app = TestApp::new();
	let (player, title) = open_title(&mut app);

	app.update(|cx| {
		play(&player, 2, cx);
		seek(&player, 30, cx);
		play(&player, 3, cx);
	});

	assert_eq!(told_and_renders(&mut app, &title), (vec![3], 2));
}

/// The tracks that `told` was given.
fn told_tracks(app: &mut TestApp, told: &Entity<Vec<u32>>) -> Vec<u32> {
	app.update(|cx| told.read(cx).clone())
}

#[test]
fn a_change_that_the_callback_makes_to_the_part_is_told_after_it() {
	const LAST_TRACK: u32 = 10;
	let mut app = TestApp::new();
	let (player, told) = app.update(|cx| {
		let player = new_player(cx);
		let told = cx.new(|_| Vec::new());
		let log = told.clone();
		let track = |player: &Player, _: &App| player.track;
		cx.observe_selected(&player, track, move |player, track, cx| {
			log.update(cx, |log, _| log.push(*track));
			if *track > LAST_TRACK {
				play(&player, LAST_TRACK, cx);
			}
		})
		.detach();
		(player, told)
	});

	app.update(|cx| play(&player, 12, cx));

	assert_eq!(told_tracks(&mut app, &told), [12, LAST_TRACK]);
	assert_eq!(app.update(|cx| player.read(cx).track), LAST_TRACK);
}

#[test]
fn a_dropped_subscription_is_told_of_no_more_changes() {
	let mut app = TestApp::new();
	let (player, told, subscription) = app.update(|cx| {
		let player = new_player(cx);
		let told = cx.new(|_| Vec::new());
		let log = told.clone();
		let track = |player: &Player, _: &App| player.track;
		let subscription = cx.observe_selected(&player, track, move |_, track, cx| {
			log.update(cx, |log, _| log.push(*track));
		});
		(player, told, subscription)
	});
	app.update(|cx| play(&player, 2, cx));

	drop(subscription);
	app.update(|cx| play(&player, 3, cx));

	assert_eq!(told_tracks(&mut app, &told), [2]);
}
