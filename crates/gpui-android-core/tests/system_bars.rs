//! The icons of the system bars reach the host when they change, and again a host that attaches
//! later: those that the app gave a bar, and for a bar that it gave none, those that show on a
//! surface of the window's appearance.

use gpui::android::{
	AccessibleElement, AttachmentId, Environment, HostEvent, NodeId, SystemBarIcons,
	SystemBarsStyle, TestApp, WindowExt,
};
use gpui::prelude::*;
use gpui::{Window, WindowAppearance, WindowOptions, div};
use gpui_android_wire::{Batch, Op};

/// Gives the status bar light icons once "status" is clicked, the navigation bar dark icons once
/// "navigation" is, and both bars automatic icons once "auto" is.
struct Screen;

impl Render for Screen {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		div()
			.child(
				div()
					.id("status")
					.test_tag("status")
					.on_click(|_, window, _| window.set_status_bar_icons(SystemBarIcons::Light)),
			)
			.child(
				div()
					.id("navigation")
					.test_tag("navigation")
					.on_click(|_, window, _| window.set_navigation_bar_icons(SystemBarIcons::Dark)),
			)
			.child(div().id("auto").test_tag("auto").on_click(|_, window, _| {
				window.set_system_bars_style(SystemBarsStyle::default());
			}))
	}
}

fn open(app: &mut TestApp) {
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Screen))
			.expect("the app has no window yet");
	});
}

fn click(app: &mut TestApp, tag: &str) {
	let node = app.find_tag(tag).expect("the screen has the button");
	app.click(node);
}

fn environment(appearance: WindowAppearance) -> Environment {
	let mut environment = Environment::default();
	environment.appearance = appearance;
	environment
}

/// The system bar ops of each batch submitted since the last call.
fn icons(app: &mut TestApp) -> Vec<Vec<String>> {
	let icons = |bytes: &Vec<u8>| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch
			.ops()
			.filter(|op| matches!(op, Op::SetSystemBarIcons { .. }))
			.map(|op| format!("{op:?}"))
			.collect()
	};
	app.take_batches().iter().map(icons).collect()
}

fn op(status: SystemBarIcons, navigation: SystemBarIcons) -> String {
	format!(
		"SetSystemBarIcons {{ node: {:?}, status: {:?}, navigation: {:?} }}",
		NodeId(0),
		Some(status),
		Some(navigation)
	)
}

#[test]
fn bars_that_the_app_gives_no_icons_have_those_that_show_on_the_appearance_as_it_changes() {
	let mut app = TestApp::new();
	open(&mut app);
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Dark,
		SystemBarIcons::Dark
	)]]);

	app.environment_changed(environment(WindowAppearance::Dark));
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Light
	)]]);

	app.environment_changed(environment(WindowAppearance::Light));
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Dark,
		SystemBarIcons::Dark
	)]]);
}

#[test]
fn icons_that_the_app_gives_a_bar_stay_as_the_appearance_changes() {
	let mut app = TestApp::new();
	open(&mut app);
	app.take_batches();

	click(&mut app, "status");
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Dark
	)]]);

	app.environment_changed(environment(WindowAppearance::Dark));
	assert_eq!(
		icons(&mut app),
		[[op(SystemBarIcons::Light, SystemBarIcons::Light)]],
		"the navigation bar, which the app gave no icons, follows the appearance"
	);

	click(&mut app, "navigation");
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Dark
	)]]);

	app.environment_changed(environment(WindowAppearance::Light));
	assert!(
		icons(&mut app).concat().is_empty(),
		"both bars keep the icons that the app gave them"
	);
}

#[test]
fn bars_that_the_app_sets_back_to_auto_follow_the_appearance_again() {
	let mut app = TestApp::new();
	open(&mut app);
	click(&mut app, "status");
	click(&mut app, "navigation");
	app.environment_changed(environment(WindowAppearance::Dark));
	app.take_batches();

	click(&mut app, "auto");
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Light
	)]]);

	app.environment_changed(environment(WindowAppearance::Light));
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Dark,
		SystemBarIcons::Dark
	)]]);
}

#[test]
fn the_icons_go_out_when_they_change_and_only_then() {
	let mut app = TestApp::new();
	open(&mut app);
	app.take_batches();

	click(&mut app, "navigation");
	assert!(
		app.take_batches().is_empty(),
		"the dark icons that the app gives the navigation bar are those it has in the light"
	);

	click(&mut app, "status");
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Dark
	)]]);

	click(&mut app, "status");
	assert!(
		app.take_batches().is_empty(),
		"icons the bar has are not sent again"
	);
}

#[test]
fn a_host_that_attaches_later_is_given_the_icons_of_its_appearance_without_the_app_giving_them_again()
 {
	let mut app = TestApp::new();
	open(&mut app);
	click(&mut app, "navigation");
	app.take_batches();

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::new(environment(WindowAppearance::Dark)),
	});
	assert_eq!(icons(&mut app), [[op(
		SystemBarIcons::Light,
		SystemBarIcons::Dark
	)]]);
}
