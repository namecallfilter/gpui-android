//! What the host tells of its view and its screen reaches the window, and renders every view again.

mod batches;
mod support;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use std::{array, mem, thread};

use batches::batches;
use gpui::android::{
	self, AttachmentId, BatchSeq, ContextExt, Environment, Host, HostEvent, LayoutDirection,
	NodeId, PointerPhase, SafeAreaElement, Sides, SystemPalette, TestApp, TimedContent,
	TonalPalette, WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyView, Application, Corners, Edges, Entity, MouseButton, Subscription, Window,
	WindowAppearance, WindowOptions, div, px, size,
};

const TEXT: NodeId = NodeId(1);
/// What [`Screen`] shows in [`phone`].
const ON_THE_PHONE: &str = concat!(
	"400px by 800px at 2.5 with text at 1.3 and animations at 0.5, Dark, ",
	"24px/0px/0px/0px or 24px/0px/48px/0px with the bars shown, corners of 40px/40px/52px/52px, ",
	"the keyboard at 300px, timeouts 10s/30s/30s, dialogs at 360px, ",
	"touch exploration on, RightToLeft in ar-EG/en-US, status bars at 24px, navigation bars at 0px, ",
	"a cutout at 20px, gestures at 0px/30px/48px/30px, contrast 0.5, text 300 heavier, 24-hour clock"
);
/// How long the UI that [`Screen`] shows the timeouts of stays unless the user asked for longer.
const TIMEOUT: Duration = Duration::from_secs(4);
/// What the three UIs that [`Screen`] shows the timeouts of show.
const TIMED: [TimedContent; 3] = [
	TimedContent {
		icons: true,
		text: false,
		controls: false,
	},
	TimedContent {
		icons: false,
		text: false,
		controls: true,
	},
	TimedContent {
		icons: false,
		text: true,
		controls: true,
	},
];

/// A phone in portrait, in dark mode, with animations taking half as long as their own, UI that
/// hides itself kept 10 s or, with controls, 30 s, and touch exploration on, drawn under its
/// status bar and a cutout in it with its navigation bar hidden and the keyboard up, with rounded
/// corners larger at the bottom, which prefers dialogs 360 dp wide, of a user who reads Arabic and
/// then English, set the contrast to medium, made text bold and tells the time on the 24-hour clock.
fn phone() -> Environment {
	let mut phone = Environment::default();
	phone.viewport_size = size(px(400.), px(800.));
	phone.scale_factor = 2.5;
	phone.font_scale = 1.3;
	phone.animator_duration_scale = 0.5;
	phone.interactive_ui_timeout = Duration::from_secs(30);
	phone.non_interactive_ui_timeout = Duration::from_secs(10);
	phone.touch_exploration_enabled = true;
	phone.safe_area = Edges {
		top: px(24.),
		right: px(0.),
		bottom: px(0.),
		left: px(0.),
	};
	phone.window_insets.status_bars.top = px(24.);
	phone.window_insets.display_cutout.top = px(20.);
	phone.window_insets.system_gestures = Edges {
		top: px(0.),
		right: px(30.),
		bottom: px(48.),
		left: px(30.),
	};
	phone.window_insets.ime.bottom = px(300.);
	phone.window_insets.stable = Edges {
		top: px(24.),
		right: px(0.),
		bottom: px(48.),
		left: px(0.),
	};
	phone.display_corner_radii = Corners {
		top_left: px(40.),
		top_right: px(40.),
		bottom_right: px(52.),
		bottom_left: px(52.),
	};
	phone.preferred_dialog_width = px(360.);
	phone.appearance = WindowAppearance::Dark;
	phone.contrast = 0.5;
	phone.font_weight_adjustment = 300;
	phone.is_24_hour_format = true;
	phone.layout_direction = LayoutDirection::RightToLeft;
	phone.locales = vec!["ar-EG".into(), "en-US".into()];
	phone
}

/// Shows what the window says of its environment, and holds a view that shows nothing of it.
struct Screen {
	inner: AnyView,
	renders: usize,
	appearances: Vec<WindowAppearance>,
	locales: Vec<String>,
	_appearance: Subscription,
	_locales: Subscription,
}

impl Render for Screen {
	fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let viewport = window.viewport_size();
		let safe_area = window.safe_area_insets();
		let stable = window.stable_safe_area_insets();
		let corners = window.display_corner_radii();
		let text = format!(
			"{} by {} at {} with text at {} and animations at {}, {:?}, {}/{}/{}/{} or {}/{}/{}/{} \
			 with the bars shown, corners of {}/{}/{}/{}, the keyboard at {}, \
			 timeouts {:?}/{:?}/{:?}, dialogs at {}, touch exploration {}, {:?} in {}",
			viewport.width,
			viewport.height,
			window.scale_factor(),
			window.font_scale(),
			window.animator_duration_scale(),
			window.appearance(),
			safe_area.top,
			safe_area.right,
			safe_area.bottom,
			safe_area.left,
			stable.top,
			stable.right,
			stable.bottom,
			stable.left,
			corners.top_left,
			corners.top_right,
			corners.bottom_right,
			corners.bottom_left,
			window.keyboard_inset(),
			window.recommended_timeout(TIMEOUT, TIMED[0]),
			window.recommended_timeout(TIMEOUT, TIMED[1]),
			window.recommended_timeout(TIMEOUT, TIMED[2]),
			window.preferred_dialog_width(),
			if window.is_touch_exploration_enabled() {
				"on"
			} else {
				"off"
			},
			window.layout_direction(),
			window.locales().join("/"),
		);
		let insets = window.window_insets();
		let gestures = insets.system_gestures;
		let text = format!(
			"{text}, status bars at {}, navigation bars at {}, a cutout at {}, gestures at \
			 {}/{}/{}/{}, contrast {}, text {} heavier, {}-hour clock",
			insets.status_bars.top,
			insets.navigation_bars.bottom,
			insets.display_cutout.top,
			gestures.top,
			gestures.right,
			gestures.bottom,
			gestures.left,
			window.contrast(),
			window.font_weight_adjustment(),
			if window.is_24_hour_format() { 24 } else { 12 },
		);
		div().child(text).child(self.inner.clone())
	}
}

struct Inner {
	renders: usize,
}

impl Render for Inner {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		div()
	}
}

fn open(app: &mut TestApp) -> (Entity<Screen>, Entity<Inner>) {
	app.update(|cx| {
		let inner = cx.new(|_| Inner { renders: 0 });
		let mut screen = None;
		cx.open_window(WindowOptions::default(), |window, cx| {
			let entity = cx.new(|cx: &mut Context<Screen>| {
				let appearance = cx.observe_window_appearance(window, |screen, window, _| {
					screen.appearances.push(window.appearance());
				});
				let locales = cx.observe_locales(window, |screen, window, _| {
					screen.locales.push(window.locales().join("/"));
				});
				Screen {
					inner: inner.clone().into(),
					renders: 0,
					appearances: Vec::new(),
					locales: Vec::new(),
					_appearance: appearance,
					_locales: locales,
				}
			});
			screen = Some(entity.clone());
			entity
		})
		.expect("the app has no window yet");
		(screen.expect("`open_window` builds the root view"), inner)
	})
}

fn text(text: &str) -> String {
	format!("SetProps {{ node: {TEXT:?}, props: [Set(Text({text:?}))] }}")
}

fn renders(app: &mut TestApp, screen: &Entity<Screen>, inner: &Entity<Inner>) -> [usize; 2] {
	app.update(|cx| [screen.read(cx).renders, inner.read(cx).renders])
}

fn appearances(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<WindowAppearance> {
	app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.appearances)))
}

#[test]
fn a_window_opened_after_the_host_told_of_its_environment_starts_in_it() {
	let mut app = TestApp::new();
	app.environment_changed(phone());
	open(&mut app);
	let shown = batches(&mut app).concat();
	let text = format!("Set(Text({ON_THE_PHONE:?}))");
	assert!(
		shown.iter().any(|op| op.contains(&text)),
		"the first render reads the environment: {shown:#?}"
	);
}

#[test]
fn ui_that_hides_itself_stays_for_the_longest_of_its_own_timeout_and_each_the_user_asked_for() {
	let mut app = TestApp::new();
	open(&mut app);
	let shown = batches(&mut app).concat();
	assert!(
		shown.iter().any(|op| op.contains("timeouts 4s/4s/4s")),
		"UI stays for its own timeout where the user asked for none: {shown:#?}"
	);

	// The first is the timeout of UI without controls and the second of UI with them. UI with
	// icons stays for the first, UI with controls for the second, and UI with text and controls
	// for both.
	for (timeouts, stays) in [
		([2, 6], "4s/6s/6s"),
		([10, 5], "10s/5s/10s"),
		([0, 30], "4s/30s/30s"),
	] {
		app.environment_changed({
			let mut environment = Environment::default();
			environment.non_interactive_ui_timeout = Duration::from_secs(timeouts[0]);
			environment.interactive_ui_timeout = Duration::from_secs(timeouts[1]);
			environment
		});
		let shown = batches(&mut app).concat();
		assert!(
			shown
				.iter()
				.any(|op| op.contains(&format!("timeouts {stays}"))),
			"UI stays {stays} where the user asked for {timeouts:?}: {shown:#?}"
		);
	}
}

#[test]
fn a_host_tells_of_its_environment_as_it_attaches_and_a_host_that_is_gone_tells_nothing() {
	let mut app = TestApp::new();
	let (screen, _) = open(&mut app);
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::new(phone()),
	});
	let shown = batches(&mut app).concat();
	let text = format!("Set(Text({ON_THE_PHONE:?}))");
	assert!(
		shown.iter().any(|op| op.contains(&text)),
		"the new host is shown its environment: {shown:#?}"
	);
	assert_eq!(appearances(&mut app, &screen), [WindowAppearance::Dark]);

	app.send(HostEvent::Environment {
		attachment: AttachmentId(1),
		environment: Box::default(),
	});
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
	assert_eq!(appearances(&mut app, &screen), []);
}

#[test]
fn a_new_environment_renders_every_view_again_and_the_same_one_renders_nothing() {
	let mut app = TestApp::new();
	let (screen, inner) = open(&mut app);
	app.take_batches();
	assert_eq!(renders(&mut app, &screen, &inner), [1, 1]);

	app.environment_changed(phone());
	assert_eq!(batches(&mut app), [[text(ON_THE_PHONE)]]);
	assert_eq!(
		renders(&mut app, &screen, &inner),
		[2, 2],
		"a view that reads nothing of the environment is rendered again too"
	);

	app.environment_changed(phone());
	assert_eq!(renders(&mut app, &screen, &inner), [2, 2]);
	assert_eq!(batches(&mut app), Vec::<Vec<String>>::new());
}

#[test]
fn appearance_observers_hear_only_of_a_change_of_appearance() {
	let mut app = TestApp::new();
	let (screen, _) = open(&mut app);

	app.environment_changed({
		let mut environment = Environment::default();
		environment.font_scale = 2.;
		environment
	});
	assert_eq!(appearances(&mut app, &screen), []);

	app.environment_changed({
		let mut environment = Environment::default();
		environment.appearance = WindowAppearance::Dark;
		environment
	});
	assert_eq!(appearances(&mut app, &screen), [WindowAppearance::Dark]);

	app.environment_changed(Environment::default());
	assert_eq!(appearances(&mut app, &screen), [WindowAppearance::Light]);
}

#[test]
fn locale_observers_hear_only_of_a_change_of_locales() {
	let mut app = TestApp::new();
	let (screen, _) = open(&mut app);
	let heard = |app: &mut TestApp| {
		app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.locales)))
	};

	app.environment_changed(phone());
	assert_eq!(heard(&mut app), ["ar-EG/en-US"]);

	app.environment_changed({
		let mut environment = phone();
		environment.layout_direction = LayoutDirection::LeftToRight;
		environment
	});
	assert_eq!(heard(&mut app), [""; 0]);

	app.environment_changed({
		let mut environment = phone();
		environment.locales = vec!["en-US".into()];
		environment
	});
	assert_eq!(heard(&mut app), ["en-US"]);
}

#[test]
fn an_element_padded_by_the_safe_area_tells_the_host_at_which_sides() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(div().safe_area_padding())
			.child(div().safe_area_padding_at(Sides::RIGHT | Sides::BOTTOM | Sides::LEFT))
			.into_any_element()
	});
	let sent = batches(&mut app).concat();
	for padded in [
		"SetProps { node: NodeId(1), props: [Set(SafeAreaPadding({TOP, RIGHT, BOTTOM, LEFT}))] }",
		"SetProps { node: NodeId(2), props: [Set(SafeAreaPadding({RIGHT, BOTTOM, LEFT}))] }",
	] {
		assert!(
			sent.contains(&padded.to_owned()),
			"the host pads each element itself: {sent:#?}"
		);
	}

	support::show(&mut app, &screen, || {
		div().child(div()).child(div()).into_any_element()
	});
	assert_eq!(batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(SafeAreaPadding)] }",
		"SetProps { node: NodeId(2), props: [Reset(SafeAreaPadding)] }",
	]);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad that logs how wide the host's view is at each render. A mouse down on it waits at the
/// gate, so the test decides what is on the app's queue when the app comes back to it.
struct Gated {
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for Gated {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.log
			.send(format!("rendered at {}", window.viewport_size().width))
			.expect("the test outlives the app");
		div().on_mouse_down(
			MouseButton::Left,
			cx.listener(|gated, _, _, _| {
				gated
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				gated.gate.recv().expect("the test opens the gate");
			}),
		)
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_environment_that_it_missed() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			cx.open_window(WindowOptions::default(), |_, cx| {
				cx.new(|_| Gated {
					log: log_sender,
					gate,
				})
			})
			.expect("the app has no window yet");
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	let width = |width| HostEvent::Environment {
		attachment: ATTACHMENT,
		environment: Box::new({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(width), px(10.));
			environment
		}),
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	assert_eq!(logged(), "rendered at 0px");
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});
	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(0)),
		phase: PointerPhase::Down,
		under: Vec::new(),
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	send(width(1.));
	send(width(2.));
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "rendered at 2px");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
	assert!(
		log.try_recv().is_err(),
		"the app renders once for the environments it missed"
	);
}

/// Fills the window with shade 500 of the system's first accent palette, while it has a palette.
struct Swatch;

impl Render for Swatch {
	fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let accent = window
			.system_palette()
			.and_then(|palette| palette.accent1.shade(500));
		div().when_some(accent, Styled::bg)
	}
}

/// A palette whose colors are `rgb` and the 12 colors after it, from shade 0 on.
fn tonal(rgb: u32) -> TonalPalette {
	TonalPalette {
		shades: array::from_fn(|shade| {
			gpui::rgb(rgb + u32::try_from(shade).expect("a palette has 13 shades"))
		}),
	}
}

#[test]
fn the_system_palette_reaches_the_window_and_renders_it_again() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Swatch))
			.expect("the app has no window yet")
	});
	batches(&mut app);

	app.environment_changed({
		let mut environment = Environment::default();
		environment.system_palette = Some(Box::new(SystemPalette {
			accent1: tonal(0x3b_6ea0),
			accent2: tonal(0),
			accent3: tonal(0),
			neutral1: tonal(0),
			neutral2: tonal(0),
			error: None,
		}));
		environment
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(Background(Rgba(0x3b6ea7ff)))] }"
	]]);

	app.environment_changed(Environment::default());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(Background)] }"
	]]);
}
