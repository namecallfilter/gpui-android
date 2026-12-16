//! The icons that the app gives the system bars reach the host when they change, and again a host
//! that attaches later.

mod batches;

use batches::batches;
use gpui::native::{
	AttachmentId, Environment, HostEvent, NodeId, SystemBarIcons, TestApp, WindowExt,
};
use gpui::prelude::*;
use gpui::{Subscription, Window, WindowAppearance, WindowOptions, div};

/// Gives the status bar icons that show on a surface as light or as dark as the system's mode,
/// and the navigation bar light icons once it is clicked.
struct Screen {
	_appearance: Subscription,
}

impl Render for Screen {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div()
			.id("screen")
			.on_click(|_, window, _| window.set_navigation_bar_icons(SystemBarIcons::Light))
	}
}

/// Gives the system bars no icons.
struct Plain;

impl Render for Plain {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div()
	}
}

fn follow_appearance(window: &mut Window) {
	window.set_status_bar_icons(match window.appearance() {
		WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
		WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
	});
}

fn open(app: &mut TestApp) {
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |window, cx| {
			follow_appearance(window);
			cx.new(|cx| Screen {
				_appearance: cx.observe_window_appearance(window, |_, window, _| {
					follow_appearance(window);
				}),
			})
		})
		.expect("the app has no window yet");
	});
}

fn dark() -> Environment {
	Environment {
		appearance: WindowAppearance::Dark,
		..Environment::default()
	}
}

/// The system bar ops of each batch submitted since the last call.
fn icons(app: &mut TestApp) -> Vec<Vec<String>> {
	batches(app)
		.into_iter()
		.map(|ops| {
			ops.into_iter()
				.filter(|op| op.starts_with("SetSystemBarIcons"))
				.collect()
		})
		.collect()
}

fn op(status: Option<SystemBarIcons>, navigation: Option<SystemBarIcons>) -> String {
	format!(
		"SetSystemBarIcons {{ node: {:?}, status: {status:?}, navigation: {navigation:?} }}",
		NodeId(0)
	)
}

#[test]
fn bars_that_the_app_gives_no_icons_keep_the_themes_and_a_new_host_is_told_nothing() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Plain))
			.expect("the app has no window yet");
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	assert_eq!(icons(&mut app), [Vec::<String>::new(), Vec::new()]);
}

#[test]
fn icons_given_as_the_window_opens_go_out_in_its_first_batch_and_each_bar_apart() {
	let mut app = TestApp::new();
	open(&mut app);
	assert_eq!(icons(&mut app), [[op(Some(SystemBarIcons::Dark), None)]]);

	app.click(NodeId(0));
	assert_eq!(icons(&mut app), [[op(
		Some(SystemBarIcons::Dark),
		Some(SystemBarIcons::Light)
	)]]);
}

#[test]
fn the_icons_go_out_when_the_app_changes_them_and_only_then() {
	let mut app = TestApp::new();
	open(&mut app);
	app.click(NodeId(0));
	app.take_batches();

	app.environment_changed(dark());
	assert_eq!(icons(&mut app), [[op(
		Some(SystemBarIcons::Light),
		Some(SystemBarIcons::Light)
	)]]);

	app.click(NodeId(0));
	assert!(
		app.take_batches().is_empty(),
		"icons the bar has are not sent again"
	);
}

#[test]
fn a_host_that_attaches_later_is_given_the_icons_without_the_app_giving_them_again() {
	let mut app = TestApp::new();
	open(&mut app);
	app.click(NodeId(0));
	app.environment_changed(dark());
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: dark(),
	});
	assert_eq!(icons(&mut app), [[op(
		Some(SystemBarIcons::Light),
		Some(SystemBarIcons::Light)
	)]]);
}
