use std::time::Duration;

use gpui::android::{Environment, TestApp};
use gpui::{Corners, Edges, WindowAppearance, px, size};
use gpui_android_wire::Batch;

fn ops(app: &mut TestApp) -> Vec<String> {
	let mut ops = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		ops.extend(batch.ops().map(|op| format!("{op:?}")));
	}
	ops
}

fn white_text(node: u32, text: &str) -> String {
	format!(
		"SetProps {{ node: NodeId({node}), props: [Set(Text({text:?})), Set(TextColor(Rgba(0xffffffff)))] }}"
	)
}

#[test]
fn the_screen_shows_the_environment_and_turns_dark_with_the_system() {
	let mut app = TestApp::new();
	app.update(fixture_environment::open)
		.expect("the app has no window yet");
	let shown = ops(&mut app);
	assert!(
		shown[1].ends_with("Set(SafeAreaPadding({TOP, RIGHT, BOTTOM, LEFT}))] }"),
		"the root is padded by the safe area: {shown:#?}"
	);

	let dark = Environment {
		viewport_size: size(px(400.), px(800.)),
		scale_factor: 2.5,
		font_scale: 1.3,
		animator_duration_scale: 1.,
		interactive_ui_timeout: Duration::from_secs(30),
		non_interactive_ui_timeout: Duration::from_secs(10),
		touch_exploration_enabled: true,
		safe_area: Edges {
			top: px(24.),
			right: px(0.),
			bottom: px(48.),
			left: px(0.),
		},
		stable_safe_area: Edges {
			top: px(24.),
			right: px(0.),
			bottom: px(56.),
			left: px(0.),
		},
		display_corner_radii: Corners {
			top_left: px(40.),
			top_right: px(40.),
			bottom_right: px(52.),
			bottom_left: px(52.),
		},
		keyboard_inset: px(300.),
		preferred_dialog_width: px(320.),
		appearance: WindowAppearance::Dark,
		..Environment::default()
	};
	app.environment_changed(dark.clone());
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(0), props: [Set(Background(Rgba(0x1e1f22ff)))] }".to_owned(),
		white_text(1, "Viewport: 400.00 by 800.00"),
		white_text(2, "Scale: 2.50"),
		white_text(3, "Font scale: 1.30"),
		white_text(4, "Appearance: Dark, changed 1 times"),
		white_text(5, "Safe area: 24.00 0.00 48.00 0.00"),
		white_text(6, "Keyboard: 300.00"),
		white_text(7, "Timeouts: 10.00 s to read, 30.00 s to act"),
		white_text(8, "Touch exploration: on"),
		white_text(9, "Stable safe area: 24.00 0.00 56.00 0.00"),
		white_text(10, "Display corners: 40.00 40.00 52.00 52.00"),
		"SetProps { node: NodeId(11), props: [Set(TextColor(Rgba(0xffffffff)))] }".to_owned(),
		"SetSystemBarIcons { node: NodeId(0), status: Some(Light), navigation: Some(Light) }"
			.to_owned(),
	]);

	app.environment_changed(Environment {
		keyboard_inset: px(0.),
		..dark.clone()
	});
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(6), props: [Set(Text(\"Keyboard: 0.00\"))] }"
	]);

	app.environment_changed(Environment {
		appearance: WindowAppearance::Light,
		..dark
	});
	assert!(
		ops(&mut app).contains(
			&"SetProps { node: NodeId(4), props: [Set(Text(\"Appearance: Light, changed 2 times\")), Reset(TextColor)] }".to_owned()
		),
		"the screen counts each change of appearance"
	);
}
