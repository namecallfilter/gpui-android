//! A snackbar host shows its state's snackbars one at a time, in order, at the bottom of the
//! window, above a short navigation bar that holds it, or where the app lays an inline host out,
//! drawn with Compose's tokens and the theme's colors, and each snackbar tells the app what ended
//! it: its action, a dismiss or its time. Dropping its task takes it away.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::android::{
	AccessibleElement, Environment, NodeId, Role, SafeAreaElement, Sides, TestApp,
};
use gpui::prelude::*;
use gpui::{Bounds, Edges, Entity, Task, div, point, px, size, svg};
use gpui_android_components::{
	ShortNavigationBar, ShortNavigationBarItem, SnackbarData, SnackbarDuration, SnackbarHost,
	SnackbarHostState, SnackbarResult, SnackbarVisuals,
};
use gpui_android_layout::{LayoutTree, Size};
use gpui_android_wire::{
	Batch, DefiniteLength, Length, LiveRegion, NodeKind, Op, Prop, PropChange, Rgba,
};

use crate::support::{self, Icons};

const INVERSE_SURFACE: Rgba = Rgba(0x322f_35ff);

const INVERSE_ON_SURFACE: Rgba = Rgba(0xf5ef_f7ff);

const INVERSE_PRIMARY: Rgba = Rgba(0xd0bc_ffff);

const END_SPACE: f32 = 8.;

fn window(width: f32) -> Environment {
	let mut environment = Environment::default();
	environment.viewport_size = size(px(width), px(800.));
	environment
}

fn open(environment: &Environment) -> (TestApp, Entity<SnackbarHostState>) {
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed(environment.clone());
	let state = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
	let host = state.clone();
	support::open(&mut app, move || {
		SnackbarHost::new("snackbars", host.clone())
			.dismiss_icon(svg().path("add.svg"))
			.into_any_element()
	});
	(app, state)
}

fn show(
	app: &mut TestApp, state: &Entity<SnackbarHostState>, visuals: SnackbarVisuals,
) -> Task<SnackbarResult> {
	app.update(|cx| state.update(cx, |state, cx| state.show(visuals, cx)))
}

fn indefinite(message: &'static str) -> SnackbarVisuals {
	SnackbarVisuals::new(message).duration(SnackbarDuration::Indefinite)
}

#[derive(Default)]
struct Shown {
	overlay: Option<NodeId>,
	children: HashMap<NodeId, Vec<NodeId>>,
	texts: HashMap<NodeId, String>,
	every_text: Vec<String>,
	labels: HashMap<NodeId, String>,
	buttons: Vec<NodeId>,
	live: Vec<NodeId>,
}

impl Shown {
	fn update(&mut self, app: &mut TestApp) {
		for bytes in app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				match op {
					Op::Create {
						node,
						kind: NodeKind::Overlay,
					} => self.overlay = Some(node),
					Op::Delete { node } => self.delete(node),
					Op::SetChildren { node, children } => {
						self.children.insert(node, children.collect());
					}
					Op::SetProps { node, props } => {
						for change in props {
							self.set(node, change);
						}
					}
					_ => {}
				}
			}
		}
	}

	fn set(&mut self, node: NodeId, change: PropChange<'_>) {
		match change {
			PropChange::Set(Prop::Text(text)) => {
				self.texts.insert(node, text.to_owned());
				self.every_text.push(text.to_owned());
			}
			PropChange::Set(Prop::AccessibilityLabel(label)) => {
				self.labels.insert(node, label.to_owned());
			}
			PropChange::Set(Prop::AccessibilityRole(Some(Role::Button))) => self.buttons.push(node),
			PropChange::Set(Prop::LiveRegion(LiveRegion::Polite)) => self.live.push(node),
			_ => {}
		}
	}

	/// Forgets what `node` showed, as the host deletes it, so that a node that takes its id
	/// starts afresh.
	fn delete(&mut self, node: NodeId) {
		self.children.remove(&node);
		self.texts.remove(&node);
		self.labels.remove(&node);
		self.buttons.retain(|button| *button != node);
		self.live.retain(|live| *live != node);
	}

	fn nodes_in(&self, node: Option<NodeId>) -> Vec<NodeId> {
		let mut nodes = Vec::new();
		let mut next: Vec<NodeId> = node.into_iter().collect();
		while let Some(node) = next.pop() {
			assert!(!nodes.contains(&node), "{node:?} is in two places");
			nodes.push(node);
			next.extend(self.children.get(&node).into_iter().flatten().rev());
		}
		nodes
	}

	fn texts(&self) -> Vec<&str> {
		let nodes = self.nodes_in(self.overlay).into_iter();
		nodes
			.filter_map(|node| self.texts.get(&node).map(String::as_str))
			.collect()
	}

	fn button(&self, text: &str) -> NodeId {
		let in_overlay = self.nodes_in(self.overlay);
		let shows = |button: &&NodeId| {
			self.nodes_in(Some(**button)).iter().any(|node| {
				self.texts.get(node).is_some_and(|shown| shown == text)
					|| self.labels.get(node).is_some_and(|label| label == text)
			})
		};
		*self
			.buttons
			.iter()
			.filter(|button| in_overlay.contains(button))
			.find(shows)
			.unwrap_or_else(|| panic!("no button in the overlay shows {text}"))
	}

	fn snackbar(&self) -> NodeId {
		let in_overlay = self.nodes_in(self.overlay);
		let mut live = self.live.iter().filter(|node| in_overlay.contains(node));
		let snackbar = *live.next().expect("a snackbar is shown");
		assert!(live.next().is_none(), "one snackbar is shown");
		snackbar
	}
}

fn node_with<'bytes>(bytes: &'bytes [u8], prop: &Prop<'_>) -> (NodeId, Vec<Prop<'bytes>>) {
	let mut nodes = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(prop));
	let node = nodes
		.next()
		.unwrap_or_else(|| panic!("no node has {prop:?}"));
	assert!(nodes.next().is_none(), "one node has {prop:?}");
	node
}

fn assert_has(props: &[Prop<'_>], wanted: &[Prop<'_>]) {
	for prop in wanted {
		assert!(props.contains(prop), "{prop:?} is not in {props:#?}");
	}
}

fn shown_in(environment: &Environment, visuals: SnackbarVisuals) -> Vec<Vec<u8>> {
	let (mut app, state) = open(environment);
	let mut sent = app.take_batches();
	let _shown = show(&mut app, &state, visuals);
	sent.push(support::batch(&mut app));
	sent
}

fn snackbar_frame(sent: &[Vec<u8>], environment: &Environment, text_height: f32) -> [f32; 4] {
	let mut tree = LayoutTree::new(1.);
	for bytes in sent {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		tree.apply(&batch)
			.expect("the engine sends a well-formed tree");
	}
	let last = sent.last().expect("a batch shows the snackbar");
	let (snackbar, _) = node_with(last, &Prop::LiveRegion(LiveRegion::Polite));
	let screen = Size {
		width: Some(environment.viewport_size.width.into()),
		height: Some(environment.viewport_size.height.into()),
	};
	tree.compute(screen, |_, _| Size {
		width: 100.,
		height: text_height,
	});
	let (_, frame) = tree
		.frames()
		.find(|(node, _)| *node == snackbar)
		.expect("the snackbar is laid out");
	[frame.x, frame.y, frame.width, frame.height]
}

#[test]
fn a_snackbar_is_drawn_with_compose_s_tokens_in_a_live_region_that_services_can_dismiss() {
	let (mut app, state) = open(&window(400.));
	app.take_batches();
	let _shown = show(
		&mut app,
		&state,
		SnackbarVisuals::new("Draft deleted")
			.action_label("Undo")
			.with_dismiss_action(true),
	);
	let bytes = support::batch(&mut app);

	let (_, snackbar) = node_with(&bytes, &Prop::LiveRegion(LiveRegion::Polite));
	assert_has(&snackbar, &[
		Prop::Background(INVERSE_SURFACE),
		Prop::TopLeftRadius(4.),
		Prop::TopRightRadius(4.),
		Prop::BottomRightRadius(4.),
		Prop::BottomLeftRadius(4.),
		Prop::Elevation(6.),
		Prop::MinHeight(Length::Dp(48.)),
		Prop::PaddingLeft(DefiniteLength::Dp(16.)),
		Prop::Dismissable(true),
	]);
	assert!(
		!snackbar.contains(&Prop::PaddingRight(DefiniteLength::Dp(END_SPACE))),
		"the snackbar with a dismiss button ends with it: {snackbar:#?}"
	);
	let (_, message) = node_with(&bytes, &Prop::Text("Draft deleted"));
	assert_has(&message, &[
		Prop::TextColor(INVERSE_ON_SURFACE),
		Prop::TextSize(14.),
		Prop::LineHeight(20. / 14.),
	]);
	let (_, message_box) = node_with(&bytes, &Prop::PaddingTop(DefiniteLength::Dp(14.)));
	assert_has(&message_box, &[Prop::PaddingBottom(DefiniteLength::Dp(
		14.,
	))]);
	assert!(
		!message_box.contains(&Prop::PaddingRight(DefiniteLength::Dp(END_SPACE))),
		"the message of a snackbar with a dismiss button is followed by its action: {message_box:#?}"
	);
	let (_, action) = node_with(&bytes, &Prop::Text("Undo"));
	assert_has(&action, &[
		Prop::TextColor(INVERSE_PRIMARY),
		Prop::TextSize(14.),
	]);
	let (dismiss, _) = node_with(&bytes, &Prop::AccessibilityLabel("Dismiss"));
	let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
	let icon = support::children(batch.ops())[&dismiss][0];
	assert_has(&support::props(&bytes)[&icon], &[Prop::TextColor(
		INVERSE_ON_SURFACE,
	)]);
}

#[test]
fn a_snackbar_is_centered_12_dp_inside_the_bottom_of_the_window_and_at_most_600_dp_and_its_padding_wide()
 {
	let message = || indefinite("Draft saved");
	let narrow = window(400.);
	assert_eq!(
		snackbar_frame(&shown_in(&narrow, message()), &narrow, 20.),
		[12., 740., 376., 48.]
	);
	let wide = window(1000.);
	assert_eq!(snackbar_frame(&shown_in(&wide, message()), &wide, 20.), [
		188., 740., 624., 48.
	]);
	assert_eq!(
		snackbar_frame(
			&shown_in(&wide, message().with_dismiss_action(true)),
			&wide,
			20.
		),
		[192., 740., 616., 48.]
	);
}

#[test]
fn an_inline_host_over_the_content_shows_its_snackbars_12_dp_above_a_bottom_bar_of_the_app_s_own() {
	let environment = {
		let mut environment = window(400.);
		environment.safe_area = Edges {
			top: px(24.),
			right: px(0.),
			bottom: px(16.),
			left: px(0.),
		};
		environment
	};
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed(environment.clone());
	let state = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
	let host = state.clone();
	support::open(&mut app, move || {
		let snackbars = SnackbarHost::new("snackbars", host.clone())
			.dismiss_icon(svg().path("add.svg"))
			.inline();
		div()
			.flex()
			.flex_col()
			.w(px(400.))
			.h(px(800.))
			.child(
				div().relative().flex_1().min_h(px(0.)).child(
					div()
						.absolute()
						.left_0()
						.right_0()
						.bottom_0()
						.safe_area_padding_at(Sides::LEFT | Sides::RIGHT)
						.child(snackbars),
				),
			)
			.child(
				div()
					.test_tag("bottom bar")
					.safe_area_padding_at(Sides::BOTTOM)
					.child(div().h(px(80.))),
			)
			.into_any_element()
	});
	let mut batches = app.take_batches();
	let _shown = show(&mut app, &state, indefinite("Draft saved"));
	batches.push(support::batch(&mut app));

	let frames = support::window_frames(&batches, 100., &environment);
	let bar = frames[&support::tagged(&batches, "bottom bar")];
	assert_eq!(bar, [0., 800. - 16. - 80., 400., 16. + 80.]);
	let snackbars = support::live_with(&batches, &Prop::LiveRegion(LiveRegion::Polite));
	let [snackbar] = snackbars[..] else {
		panic!("one snackbar is shown: {snackbars:?}");
	};
	assert_eq!(frames[&snackbar], [12., bar[1] - 12. - 48., 376., 48.]);
	let overlays = batches.iter().any(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch.ops().any(|op| {
			matches!(op, Op::Create {
				kind: NodeKind::Overlay,
				..
			})
		})
	});
	assert!(!overlays, "the app places the inline host itself");
}

/// The frames, in the window, of a short navigation bar under a column of content, and of a snackbar
/// that the host that `host` makes shows once the bar is laid out.
struct AboveABar {
	snackbar: [f32; 4],
	bar: [f32; 4],
}

fn shown_above_a_bar(
	environment: &Environment, host: fn(SnackbarHost) -> SnackbarHost,
) -> AboveABar {
	let mut app = TestApp::with_assets(Icons);
	app.environment_changed(environment.clone());
	let state = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
	let held = state.clone();
	support::open(&mut app, move || {
		let snackbars =
			SnackbarHost::new("snackbars", held.clone()).dismiss_icon(svg().path("add.svg"));
		let home = ShortNavigationBarItem::new("home", "Home", svg().path("add.svg"), true);
		div()
			.flex()
			.flex_col()
			.w(px(400.))
			.h(px(800.))
			.child(div().flex_1())
			.child(
				ShortNavigationBar::new()
					.item(home)
					.snackbar_host(host(snackbars)),
			)
			.into_any_element()
	});
	let mut batches = app.take_batches();
	let [bar] = support::live_with(&batches, &Prop::ReportsLayoutInWindow(true))[..] else {
		panic!("the bar reports where it is in the window");
	};
	let [x, y, width, height] = support::window_frames(&batches, 100., environment)[&bar];
	app.laid_out_in_window(bar, Bounds {
		origin: point(px(x), px(y)),
		size: size(px(width), px(height)),
	});
	batches.push(support::batch(&mut app));
	let _shown = show(&mut app, &state, indefinite("Draft saved"));
	batches.push(support::batch(&mut app));
	let frames = support::window_frames(&batches, 100., environment);
	let snackbars = support::live_with(&batches, &Prop::LiveRegion(LiveRegion::Polite));
	let [snackbar] = snackbars[..] else {
		panic!("one snackbar is shown: {snackbars:?}");
	};
	AboveABar {
		snackbar: frames[&snackbar],
		bar: frames[&bar],
	}
}

#[test]
fn a_host_that_a_short_navigation_bar_holds_shows_its_snackbars_12_dp_above_the_bar_inline_or_not()
{
	let environment = {
		let mut environment = window(400.);
		environment.safe_area = Edges {
			top: px(24.),
			right: px(0.),
			bottom: px(16.),
			left: px(0.),
		};
		environment
	};
	let hosts: [fn(SnackbarHost) -> SnackbarHost; 2] = [|host| host, SnackbarHost::inline];
	for host in hosts {
		let AboveABar { snackbar, bar } = shown_above_a_bar(&environment, host);
		assert!(
			bar[3] > 64. + 16.,
			"the bar pads itself by the safe area: {bar:?}"
		);
		assert_eq!(snackbar, [12., bar[1] - 12. - 48., 376., 48.]);
	}
}

#[test]
fn a_snackbar_above_a_short_navigation_bar_is_above_the_keyboard_while_it_reaches_higher() {
	let environment = {
		let mut environment = window(400.);
		environment.window_insets.ime.bottom = px(300.);
		environment
	};
	let AboveABar { snackbar, bar } = shown_above_a_bar(&environment, |host| host);
	assert!(800. - bar[1] < 300., "the keyboard reaches higher: {bar:?}");
	assert_eq!(snackbar, [12., 800. - 300. - 12. - 48., 376., 48.]);
}

#[test]
fn a_snackbar_of_two_lines_is_14_dp_taller_above_and_below_its_message() {
	let narrow = window(400.);
	assert_eq!(
		snackbar_frame(&shown_in(&narrow, indefinite("Draft saved")), &narrow, 40.),
		[12., 720., 376., 68.]
	);
}

#[test]
fn a_snackbar_without_a_dismiss_button_leaves_8_dp_after_its_message_and_at_its_end() {
	let sent = shown_in(
		&window(400.),
		indefinite("Draft saved").action_label("Undo"),
	);
	let bytes = sent.last().expect("a batch shows the snackbar");
	let (_, snackbar) = node_with(bytes, &Prop::LiveRegion(LiveRegion::Polite));
	assert_has(&snackbar, &[Prop::PaddingRight(DefiniteLength::Dp(
		END_SPACE,
	))]);
	let (_, message_box) = node_with(bytes, &Prop::PaddingTop(DefiniteLength::Dp(14.)));
	assert_has(&message_box, &[Prop::PaddingRight(DefiniteLength::Dp(
		END_SPACE,
	))]);
}

#[test]
fn a_host_with_no_dismiss_icon_draws_no_dismiss_button() {
	let mut app = TestApp::with_assets(Icons);
	let state = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
	let host = state.clone();
	support::open(&mut app, move || {
		SnackbarHost::new("snackbars", host.clone()).into_any_element()
	});
	app.take_batches();
	let _shown = show(
		&mut app,
		&state,
		indefinite("Draft saved").with_dismiss_action(true),
	);
	let bytes = support::batch(&mut app);
	let (_, snackbar) = node_with(&bytes, &Prop::LiveRegion(LiveRegion::Polite));
	assert_has(&snackbar, &[Prop::PaddingRight(DefiniteLength::Dp(
		END_SPACE,
	))]);
	let labels: Vec<_> = support::props(&bytes)
		.into_values()
		.flatten()
		.filter(|prop| matches!(prop, Prop::AccessibilityLabel(_)))
		.collect();
	assert!(labels.is_empty(), "no button is drawn: {labels:?}");
}

#[test]
fn a_snackbar_fades_in_growing_from_80_percent_of_its_size_and_goes_shrinking_and_fading_out() {
	let (mut app, state) = open(&window(400.));
	app.take_batches();
	let _shown = show(&mut app, &state, indefinite("Draft saved"));
	let ops = support::ops(&mut app);
	let snackbar = ops
		.iter()
		.find(|op| op.contains("LiveRegion(Polite)"))
		.expect("the snackbar is shown");
	let node = snackbar
		.split(", props")
		.next()
		.expect("an op names its node first")
		.trim_start_matches("SetProps { ");
	let enters: Vec<&String> = ops.iter().filter(|op| op.starts_with("Enter")).collect();
	assert_eq!(enters.len(), 1, "{ops:#?}");
	assert!(
		enters[0].contains(node) && enters[0].contains("[Opacity(0.0), ScaleX(0.8), ScaleY(0.8)]"),
		"the snackbar, {node}, enters: {enters:#?}"
	);
	// The theme's `fast_spatial` and `fast_effects`, expressive.
	let spring = |stiffness: &str, damping_ratio: &str| {
		format!(
			"timing: Timing {{ kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
			 stiffness: {stiffness}, damping_ratio: {damping_ratio}, delay: 0.0 }}"
		)
	};
	for wanted in [
		"Exit([Opacity(0.0), ScaleX(0.8), ScaleY(0.8)])".to_owned(),
		format!("prop: ScaleX, {}", spring("800.0", "0.6")),
		format!("prop: ScaleY, {}", spring("800.0", "0.6")),
		format!("prop: Opacity, {}", spring("3800.0", "1.0")),
	] {
		assert!(snackbar.contains(&wanted), "{wanted} is not in {snackbar}");
	}
}

#[test]
fn snackbars_are_shown_one_at_a_time_in_order_and_each_tells_the_app_what_ended_it() {
	let (mut app, state) = open(&window(400.));
	let mut shown = Shown::default();
	let undone = show(
		&mut app,
		&state,
		SnackbarVisuals::new("Draft deleted").action_label("Undo"),
	);
	let closed = show(
		&mut app,
		&state,
		indefinite("Draft saved").with_dismiss_action(true),
	);
	let dismissed = show(&mut app, &state, indefinite("Draft sent"));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Draft deleted", "Undo"]);

	app.click(shown.button("Undo"));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Draft saved"]);
	assert_eq!(app.block_on(undone), SnackbarResult::ActionPerformed);

	app.click(shown.button("Dismiss"));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Draft sent"]);
	assert_eq!(app.block_on(closed), SnackbarResult::Dismissed);

	app.dismiss_action(shown.snackbar());
	shown.update(&mut app);
	assert!(shown.texts().is_empty(), "{:?} is shown", shown.texts());
	assert_eq!(app.block_on(dismissed), SnackbarResult::Dismissed);
}

#[test]
fn the_app_reads_the_snackbar_shown_and_dismisses_it_or_every_snackbar() {
	let (mut app, state) = open(&window(400.));
	let mut shown = Shown::default();
	let first = show(&mut app, &state, indefinite("First"));
	let second = show(&mut app, &state, indefinite("Second"));
	let third = show(&mut app, &state, indefinite("Third"));
	assert_eq!(
		app.update(|cx| state.read(cx).current().cloned()),
		Some(indefinite("First"))
	);

	app.update(|cx| state.update(cx, SnackbarHostState::dismiss_current));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Second"]);
	assert_eq!(app.block_on(first), SnackbarResult::Dismissed);

	app.update(|cx| state.update(cx, SnackbarHostState::clear));
	shown.update(&mut app);
	assert!(shown.texts().is_empty(), "{:?} is shown", shown.texts());
	assert_eq!(app.update(|cx| state.read(cx).current().cloned()), None);
	assert_eq!(app.block_on(second), SnackbarResult::Dismissed);
	assert_eq!(app.block_on(third), SnackbarResult::Dismissed);
}

#[test]
fn dropping_the_task_of_a_snackbar_takes_it_off_the_screen_or_out_of_the_queue() {
	let (mut app, state) = open(&window(400.));
	let mut shown = Shown::default();
	let first = show(&mut app, &state, indefinite("First"));
	let second = show(&mut app, &state, indefinite("Second"));
	let third = show(&mut app, &state, indefinite("Third"));
	let _fourth = show(&mut app, &state, indefinite("Fourth"));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["First"]);

	app.update(|_| {
		drop(first);
		drop(second);
	});
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Third"]);
	assert!(
		!shown.every_text.iter().any(|text| text == "Second"),
		"the snackbar whose task is dropped is shown: {:?}",
		shown.every_text
	);

	drop(third);
	app.run_until_parked();
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Fourth"]);
}

#[test]
fn a_snackbar_whose_task_is_dropped_before_it_first_runs_is_taken_away_too() {
	let (mut app, state) = open(&window(400.));
	let mut shown = Shown::default();
	app.update(|cx| drop(state.update(cx, |state, cx| state.show(indefinite("First"), cx))));
	app.run_until_parked();
	shown.update(&mut app);
	assert!(shown.texts().is_empty(), "{:?} is shown", shown.texts());

	let _second = show(&mut app, &state, indefinite("Second"));
	shown.update(&mut app);
	assert_eq!(shown.texts(), ["Second"]);
}

#[test]
fn a_snackbar_of_a_state_that_is_dropped_ends_dismissed() {
	let mut app = TestApp::new();
	let saved = app.update(|cx| {
		let state = cx.new(|_| SnackbarHostState::default());
		state.update(cx, |state, cx| state.show(indefinite("Draft saved"), cx))
	});
	assert_eq!(app.block_on(saved), SnackbarResult::Dismissed);
}

#[test]
fn a_snackbar_is_dismissed_once_its_time_is_up_or_the_longer_timeout_of_ui_with_text() {
	let environment = {
		let mut environment = window(400.);
		environment.non_interactive_ui_timeout = Duration::from_millis(4500);
		environment.interactive_ui_timeout = Duration::from_secs(9);
		environment
	};
	let (mut app, state) = open(&environment);
	let mut shown = Shown::default();
	let start = Instant::now();
	let saved = show(&mut app, &state, SnackbarVisuals::new("Draft saved"));
	assert_eq!(app.block_on(saved), SnackbarResult::Dismissed);
	let shown_for = start.elapsed();
	assert!(
		(Duration::from_millis(4500)..Duration::from_secs(9)).contains(&shown_for),
		"the snackbar is shown for {shown_for:?}"
	);
	shown.update(&mut app);
	assert!(shown.texts().is_empty(), "{:?} is shown", shown.texts());
}

#[test]
fn a_snackbar_with_an_action_stays_for_the_longer_timeout_of_ui_with_controls() {
	let environment = {
		let mut environment = window(400.);
		environment.interactive_ui_timeout = Duration::from_millis(4500);
		environment
	};
	let (mut app, state) = open(&environment);
	let start = Instant::now();
	let deleted = show(
		&mut app,
		&state,
		SnackbarVisuals::new("Draft deleted")
			.action_label("Undo")
			.duration(SnackbarDuration::Short),
	);
	assert_eq!(app.block_on(deleted), SnackbarResult::Dismissed);
	let shown_for = start.elapsed();
	assert!(
		shown_for >= Duration::from_millis(4500),
		"the snackbar is shown for {shown_for:?}"
	);
}

#[test]
fn a_custom_snackbar_is_in_the_host_s_live_region_and_ends_as_the_app_asks_its_data() {
	let mut app = TestApp::with_assets(Icons);
	let state = app.update(|cx| cx.new(|_| SnackbarHostState::default()));
	let host = state.clone();
	support::open(&mut app, move || {
		SnackbarHost::new("snackbars", host.clone())
			.snackbar(|data: SnackbarData, _, _| {
				let act = data.clone();
				let label = data.action_label().cloned().unwrap_or_default();
				div()
					.child(data.message().clone())
					.child(
						div()
							.id("act")
							.test_tag("act")
							.on_click(move |_, _, cx| act.perform_action(cx))
							.child(label),
					)
					.child(
						div()
							.id("close")
							.test_tag("close")
							.on_click(move |_, _, cx| data.dismiss(cx))
							.child("Close"),
					)
			})
			.into_any_element()
	});
	app.take_batches();
	let undone = show(
		&mut app,
		&state,
		SnackbarVisuals::new("Draft deleted").action_label("Undo"),
	);
	let bytes = support::batch(&mut app);
	let (_, snackbar) = node_with(&bytes, &Prop::LiveRegion(LiveRegion::Polite));
	assert_has(&snackbar, &[Prop::Dismissable(true)]);
	assert!(
		!snackbar.contains(&Prop::Background(INVERSE_SURFACE)),
		"the host draws none of its own: {snackbar:?}"
	);
	node_with(&bytes, &Prop::Text("Draft deleted"));
	node_with(&bytes, &Prop::Text("Undo"));
	let (act, _) = node_with(&bytes, &Prop::TestTag("act"));
	app.click(act);
	assert_eq!(app.block_on(undone), SnackbarResult::ActionPerformed);
	app.take_batches();

	let saved = show(&mut app, &state, indefinite("Draft saved"));
	let bytes = support::batch(&mut app);
	let (close, _) = node_with(&bytes, &Prop::TestTag("close"));
	app.click(close);
	assert_eq!(app.block_on(saved), SnackbarResult::Dismissed);
}
