//! A modal bottom sheet rises from the bottom of the window once the host has laid it out,
//! partially expanded when it is taller than half the window, over a scrim that fades in. A drag
//! moves it with Compose's thresholds once it is shown, and a touch on the scrim, back, a drag
//! that hides it or its drag handle hides it and then asks the app to dismiss it. A back gesture
//! shrinks it as Compose's does.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::android::{DragEnded, Environment, NodeId, Settled, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{Bounds, Entity, Hsla, Window, WindowOptions, div, point, px, rgb, size};
use gpui_android_components::{
	ColorScheme, Colors, DismissRequest, ModalBottomSheet, SheetState, SheetValue, Theme,
};

use crate::support;

const WIDTH: f32 = 400.;
const HEIGHT: f32 = 800.;

const NO_REQUESTS: [DismissRequest; 0] = [];

const SHOW: &str = "stiffness: 380.0, damping_ratio: 0.8, delay: 0.0 }";

const HIDE: &str = "stiffness: 3800.0, damping_ratio: 1.0, delay: 0.0 }";

struct Sheets {
	state: Entity<SheetState>,
	shown: bool,
	content: f32,
	container_color: Option<Hsla>,
	requests: Rc<RefCell<Vec<DismissRequest>>>,
}

impl Render for Sheets {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let requests = Rc::clone(&self.requests);
		div().size_full().when(self.shown, |root| {
			root.child(
				ModalBottomSheet::new(&self.state, move |request, _, _| {
					requests.borrow_mut().push(*request);
				})
				.pane_title("Sheet")
				.when_some(self.container_color, ModalBottomSheet::container_color)
				.child(div().h(px(self.content))),
			)
		})
	}
}

struct Showing {
	app: TestApp,
	state: Entity<SheetState>,
	sheets: Entity<Sheets>,
	requests: Rc<RefCell<Vec<DismissRequest>>>,
	shown: ValueId,
	back: ValueId,
	sheet: NodeId,
	container: NodeId,
	handle: NodeId,
	overlay: NodeId,
	opened: Vec<String>,
}

impl Showing {
	fn open(content: f32) -> Self {
		Self::with_state(content, SheetState::new)
	}

	fn with_state(content: f32, new: impl FnOnce(&mut Context<SheetState>) -> SheetState) -> Self {
		let mut app = TestApp::new();
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(WIDTH), px(HEIGHT));
			environment
		});
		let requests = Rc::new(RefCell::new(Vec::new()));
		let (state, sheets) = app.update(|cx| {
			let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
			Theme::set(
				Theme {
					colors,
					..Theme::default()
				},
				cx,
			);
			let state = cx.new(new);
			let sheets = cx.new(|_| Sheets {
				state: state.clone(),
				shown: true,
				content,
				container_color: None,
				requests: Rc::clone(&requests),
			});
			let root = sheets.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.expect("the app has no window yet");
			(state, sheets)
		});
		let opened = support::ops(&mut app);
		let value = |source: &str| {
			let created = opened
				.iter()
				.find(|op| op.contains(&format!(", source: {source}")))
				.unwrap_or_else(|| panic!("no value is {source}: {opened:#?}"));
			ValueId(id(created, "CreateValue { value: ValueId("))
		};
		let (shown, back) = (value("Free"), value("Back"));
		let node = |has: &str| {
			let set = opened
				.iter()
				.find(|op| op.starts_with("SetProps") && op.contains(has))
				.unwrap_or_else(|| panic!("no node has {has}: {opened:#?}"));
			NodeId(id(set, "SetProps { node: NodeId("))
		};
		let sheet = node("PaneTitle(\"Sheet\")");
		let container = node("TopLeftRadius(28.0)");
		let handle = node("AccessibilityLabel(\"Drag handle\")");
		let overlay = node("OverlayModal(true)");
		Self {
			app,
			state,
			sheets,
			requests,
			shown,
			back,
			sheet,
			container,
			handle,
			overlay,
			opened,
		}
	}

	fn settled(height: f32) -> Self {
		let mut shown = Self::open(height);
		let ops = shown.lay_out(height);
		shown.settle(&ops, Settled::Completed);
		shown
	}

	fn lay_out(&mut self, height: f32) -> Vec<String> {
		let bounds = Bounds {
			origin: point(px(0.), px(HEIGHT - height)),
			size: size(px(WIDTH), px(height)),
		};
		self.app.laid_out(self.sheet, bounds);
		support::ops(&mut self.app)
	}

	fn settle(&mut self, ops: &[String], settled: impl Fn(f32) -> Settled) -> Vec<String> {
		for op in ops {
			let Some(animation) = op.strip_prefix("AnimateValue { value: ValueId(") else {
				continue;
			};
			let value = ValueId(id(animation, ""));
			let token = field(animation, "token: ")
				.parse()
				.expect("a token is a number");
			let target = field(animation, "target: ")
				.parse()
				.expect("a target is a number");
			self.app.value_settled(value, token, settled(target));
		}
		support::ops(&mut self.app)
	}

	fn change(&mut self, change: impl FnOnce(&mut Sheets)) -> Vec<String> {
		let sheets = self.sheets.clone();
		self.app.update(|cx| {
			sheets.update(cx, |sheets, cx| {
				change(sheets);
				cx.notify();
			});
		});
		support::ops(&mut self.app)
	}

	fn values(&mut self) -> (SheetValue, SheetValue) {
		let state = self.state.clone();
		self.app.update(|cx| {
			let state = state.read(cx);
			(state.current_value(), state.target_value())
		})
	}

	fn requests(&self) -> Vec<DismissRequest> {
		self.requests.borrow().clone()
	}

	fn motion<'ops>(&self, ops: &'ops [String]) -> Option<&'ops str> {
		let prefix = format!("AnimateValue {{ value: {:?}, ", self.shown);
		ops.iter().find_map(|op| op.strip_prefix(&prefix))
	}
}

fn id(text: &str, prefix: &str) -> u32 {
	let digits: String = text[prefix.len()..]
		.chars()
		.take_while(char::is_ascii_digit)
		.collect();
	digits.parse().expect("an id is a number")
}

fn field<'a>(animation: &'a str, name: &str) -> &'a str {
	let start = animation.find(name).expect("an animation has the field") + name.len();
	let end = start
		+ animation[start..]
			.find(',')
			.expect("a field ends with a comma");
	&animation[start..end]
}

fn props_of(ops: &[String], node: NodeId) -> String {
	let prefix = format!("SetProps {{ node: {node:?}, props: [");
	ops.iter()
		.filter_map(|op| op.strip_prefix(&prefix))
		.collect::<Vec<_>>()
		.join(", ")
}

fn moves_to(motion: Option<&str>, target: &str, timing: &str) -> bool {
	motion.is_some_and(|motion| {
		motion.contains(&format!("target: {target}, ")) && motion.contains(timing)
	})
}

#[test]
fn a_sheet_is_drawn_with_compose_s_tokens_at_the_bottom_of_the_window() {
	let shown = Showing::open(300.);
	let ops = &shown.opened;
	let overlay = props_of(ops, shown.overlay);
	for prop in [
		"Set(JustifyContent(Some(End)))",
		"Set(AlignItems(Some(Center)))",
		"Set(SafeAreaPadding({TOP}))",
		"Set(OverlayModal(true))",
		// The scrim fades with the theme's `default_effects`.
		"Transition { prop: Background, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, \
		 y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 } }",
	] {
		assert!(overlay.contains(prop), "{prop} is not in {overlay}");
	}
	let sheet = props_of(ops, shown.sheet);
	for prop in [
		"Set(Width(Fraction(1.0)))",
		"Set(MaxWidth(Dp(640.0)))",
		"Set(MaxHeight(Fraction(1.0)))",
		// Hidden below its place.
		"Stops([(0.0, TranslateY(Fraction(1.0))), (1.0, TranslateY(Fraction(0.0)))])",
	] {
		assert!(sheet.contains(prop), "{prop} is not in {sheet}");
	}
	// `surfaceContainerLow`, with `CornerExtraLargeTop` corners.
	let container = props_of(ops, shown.container);
	for prop in [
		"Set(Background(Rgba(0xf7f2faff)))",
		"Set(TopLeftRadius(28.0))",
		"Set(TopRightRadius(28.0))",
	] {
		assert!(container.contains(prop), "{prop} is not in {container}");
	}
	assert!(!container.contains("BottomLeftRadius"), "{container}");
	assert!(
		ops.iter()
			.any(|op| op.contains("Set(AvoidKeyboard(true)), Set(SafeAreaPadding({BOTTOM}))")),
		"the content is padded by the bottom of the safe area and the keyboard: {ops:#?}"
	);
	// 22 dp over and under a 32 by 4 dp pill in `onSurfaceVariant`.
	let handle = props_of(ops, shown.handle);
	assert!(
		handle.contains("Set(PaddingTop(Dp(22.0))), Set(PaddingBottom(Dp(22.0)))"),
		"{handle}"
	);
	assert!(
		ops.iter().any(|op| op.contains(
			"Set(Width(Dp(32.0))), Set(Height(Dp(4.0))), Set(Background(Rgba(0x49454fff)))"
		)),
		"{ops:#?}"
	);
}

#[test]
fn a_sheet_is_drawn_in_the_app_s_container_color() {
	let mut shown = Showing::open(300.);
	let ops = shown.change(|sheets| sheets.container_color = Some(rgb(0x00_ff00).into()));
	let container = props_of(&ops, shown.container);
	assert!(
		container.contains("Set(Background(Rgba(0x00ff00ff)))"),
		"{container}"
	);
}

#[test]
fn a_sheet_taller_than_half_the_window_shows_itself_partially_expanded_once_laid_out() {
	let mut shown = Showing::open(600.);
	assert!(
		shown.motion(&shown.opened).is_none(),
		"the sheet waits for its layout: {:#?}",
		shown.opened
	);
	assert!(
		!props_of(&shown.opened, shown.overlay).contains("Set(Background("),
		"no scrim while the sheet is hidden: {:#?}",
		shown.opened
	);
	assert!(
		!props_of(&shown.opened, shown.sheet).contains("Drag"),
		"{:#?}",
		shown.opened
	);

	let ops = shown.lay_out(600.);
	// Half the window, 400 dp, of the sheet's 600.
	assert!(moves_to(shown.motion(&ops), "0.6666667", SHOW), "{ops:#?}");
	assert!(
		props_of(&ops, shown.overlay).contains("Set(Background(Rgba(0x00000052)))"),
		"`scrim` at 0.32 once the sheet is to show: {ops:#?}"
	);
	assert_eq!(
		shown.values(),
		(SheetValue::Hidden, SheetValue::PartiallyExpanded)
	);

	let ops = shown.settle(&ops, Settled::Completed);
	assert_eq!(
		shown.values(),
		(SheetValue::PartiallyExpanded, SheetValue::PartiallyExpanded)
	);
	let drag = props_of(&ops, shown.sheet);
	assert!(
		drag.contains(&format!(
			"Set(Drag(Some(Drag {{ kind: Movement, axis: Vertical, value: {:?}, min: 0.0, max: \
			 1.0, travel_unit: OwnSize, travel: -1.0, snap_points: [0.0, 0.6666667, 1.0], \
			 settle: Timing {{ kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
			 {SHOW}, scrolls_content_at: End, presses: [], velocity_threshold: Some(125.0), \
			 positional_threshold: Some(56.0), coast: None, after_long_press: false }})))",
			shown.shown
		)),
		"a drag moves the sheet once it is shown: {drag}"
	);
	assert_eq!(shown.requests(), NO_REQUESTS);
}

#[test]
fn a_sheet_no_taller_than_half_the_window_has_no_partially_expanded_value() {
	let mut shown = Showing::open(400.);
	let ops = shown.lay_out(400.);
	assert!(moves_to(shown.motion(&ops), "1.0", SHOW), "{ops:#?}");
	let ops = shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.values(), (SheetValue::Expanded, SheetValue::Expanded));
	assert!(
		props_of(&ops, shown.sheet).contains("snap_points: [0.0, 1.0]"),
		"{ops:#?}"
	);

	// Back hides it, as there is no partially expanded value to move to.
	shown.app.back(shown.sheet, false);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
}

#[test]
fn a_drag_that_leaves_the_sheet_hidden_asks_the_app_to_dismiss_it() {
	let mut shown = Showing::settled(600.);
	shown.app.drag_ended(shown.shown, DragEnded::Settled {
		snap: Some(2),
		number: 1.,
	});
	assert_eq!(shown.values(), (SheetValue::Expanded, SheetValue::Expanded));
	shown.app.drag_ended(shown.shown, DragEnded::Cancelled(0.));
	assert_eq!(
		shown.values(),
		(SheetValue::Expanded, SheetValue::Expanded),
		"a command took the sheet from the finger"
	);
	assert_eq!(shown.requests(), NO_REQUESTS);

	shown.app.drag_ended(shown.shown, DragEnded::Settled {
		snap: Some(0),
		number: 0.,
	});
	assert_eq!(shown.values(), (SheetValue::Hidden, SheetValue::Hidden));
	assert_eq!(shown.requests(), [DismissRequest::Drag]);
}

#[test]
fn a_touch_on_the_scrim_hides_the_sheet_and_then_asks_the_app_to_dismiss_it() {
	let mut shown = Showing::settled(600.);
	shown.app.click_outside(shown.overlay);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
	assert!(
		props_of(&ops, shown.overlay).contains("Reset(Background)"),
		"the scrim fades as the sheet hides: {ops:#?}"
	);
	assert_eq!(
		shown.requests(),
		NO_REQUESTS,
		"the sheet hides before it asks"
	);

	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.requests(), [DismissRequest::ClickOutside]);
}

#[test]
fn a_sheet_that_the_app_keeps_from_hiding_stays_shown_for_a_drag_the_scrim_and_back() {
	let mut shown = Showing::with_state(600., |cx| {
		SheetState::new(cx).confirm_value_change(|value, _| value != SheetValue::Hidden)
	});
	let ops = shown.lay_out(600.);
	let ops = shown.settle(&ops, Settled::Completed);
	assert!(
		props_of(&ops, shown.sheet).contains("min: 0.0, max: 1.0")
			&& props_of(&ops, shown.sheet).contains("snap_points: [0.6666667, 1.0]"),
		"a drag moves the sheet as far down but settles it shown: {ops:#?}"
	);

	shown.app.click_outside(shown.overlay);
	shown.app.back(shown.sheet, false);
	let ops = support::ops(&mut shown.app);
	assert_eq!(shown.motion(&ops), None, "{ops:#?}");
	assert_eq!(
		shown.values(),
		(SheetValue::PartiallyExpanded, SheetValue::PartiallyExpanded)
	);
	assert_eq!(shown.requests(), NO_REQUESTS);

	let state = shown.state.clone();
	shown
		.app
		.update(|cx| state.update(cx, SheetState::hide).detach());
	let ops = support::ops(&mut shown.app);
	assert!(
		moves_to(shown.motion(&ops), "0.0", HIDE),
		"the app's own commands are not asked about: {ops:#?}"
	);
}

#[test]
fn a_state_tells_how_far_its_sheet_is_shown() {
	let mut shown = Showing::open(600.);
	let state = shown.state.clone();
	let told = |shown: &mut Showing| {
		shown.app.update(|cx| {
			let state = state.read(cx);
			(state.offset().read(cx).number(), state.progress(cx))
		})
	};
	assert_eq!(told(&mut shown), (0., 0.), "a sheet that is yet to show");
	let ops = shown.lay_out(600.);
	shown.settle(&ops, Settled::Completed);
	assert_eq!(told(&mut shown), (0.666_666_7, 0.666_666_7));
	shown.app.value_changed(shown.shown, 0.9);
	support::ops(&mut shown.app);
	assert_eq!(told(&mut shown), (0.9, 0.9));
}

#[test]
fn a_hide_that_is_interrupted_or_that_the_app_asked_for_asks_nothing() {
	let mut shown = Showing::settled(600.);
	shown.app.click_outside(shown.overlay);
	let ops = support::ops(&mut shown.app);
	let ops = shown.settle(&ops, |_| Settled::Interrupted(0.5));
	assert_eq!(
		shown.values(),
		(SheetValue::PartiallyExpanded, SheetValue::PartiallyExpanded)
	);
	assert!(
		props_of(&ops, shown.overlay).contains("Set(Background(Rgba(0x00000052)))"),
		"the scrim shows again under the sheet that the finger holds: {ops:#?}"
	);
	assert_eq!(shown.requests(), NO_REQUESTS);

	let state = shown.state.clone();
	shown
		.app
		.update(|cx| state.update(cx, SheetState::hide).detach());
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.values(), (SheetValue::Hidden, SheetValue::Hidden));
	assert_eq!(shown.requests(), NO_REQUESTS);
}

#[test]
fn a_motion_s_task_finishes_once_the_state_has_its_end() {
	let mut shown = Showing::settled(600.);
	let state = shown.state.clone();
	let expanded = shown.app.update(|cx| state.update(cx, SheetState::expand));
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "1.0", SHOW), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	shown.app.block_on(expanded);
	assert_eq!(shown.values(), (SheetValue::Expanded, SheetValue::Expanded));
}

#[test]
fn back_moves_an_expanded_sheet_to_partially_expanded_and_hides_any_other() {
	let mut shown = Showing::settled(600.);
	shown.app.click(shown.handle);
	let ops = support::ops(&mut shown.app);
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.values(), (SheetValue::Expanded, SheetValue::Expanded));

	shown.app.back(shown.sheet, false);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.6666667", HIDE), "{ops:#?}");
	assert!(
		ops.iter().any(
			|op| op.starts_with(&format!("AnimateValue {{ value: {:?}, ", shown.back))
				&& op.contains("target: 0.0, ")
				&& op.ends_with("stiffness: 1500.0, damping_ratio: 1.0, delay: 0.0 } }")
		),
		"the gesture's shrink goes back with Compose's default spring: {ops:#?}"
	);
	shown.settle(&ops, Settled::Completed);
	assert_eq!(
		shown.values(),
		(SheetValue::PartiallyExpanded, SheetValue::PartiallyExpanded)
	);
	assert_eq!(shown.requests(), NO_REQUESTS);

	shown.app.back(shown.sheet, false);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.requests(), [DismissRequest::Back]);
}

#[test]
fn the_drag_handle_expands_a_partially_expanded_sheet_and_dismisses_an_expanded_one() {
	let mut shown = Showing::settled(600.);
	let handle = props_of(&shown.opened, shown.handle);
	assert!(
		handle.contains("Set(Clickable(true))") && handle.contains("Set(Dismissable(true))"),
		"{handle}"
	);

	shown.app.click(shown.handle);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "1.0", SHOW), "{ops:#?}");
	let ops = shown.settle(&ops, Settled::Completed);
	assert!(
		props_of(&ops, shown.handle).contains("Reset(Expanded)"),
		"a service is offered to expand only a partially expanded sheet: {ops:#?}"
	);

	shown.app.click(shown.handle);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.requests(), [DismissRequest::DragHandle]);
}

#[test]
fn a_service_s_dismiss_of_the_drag_handle_hides_the_sheet_and_then_asks_to_dismiss_it() {
	let mut shown = Showing::open(600.);
	let ops = shown.lay_out(600.);
	let ops = shown.settle(&ops, Settled::Completed);
	assert!(
		props_of(&ops, shown.handle).contains("Set(Expanded(Some(false)))"),
		"a service is offered to expand a partially expanded sheet: {ops:#?}"
	);

	shown.app.dismiss_action(shown.handle);
	let ops = support::ops(&mut shown.app);
	assert!(moves_to(shown.motion(&ops), "0.0", HIDE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.requests(), [DismissRequest::DragHandle]);
}

#[test]
fn a_back_gesture_shrinks_the_sheet_about_compose_s_point_along_its_easing() {
	let mut shown = Showing::open(600.);
	let mut ops = shown.lay_out(600.);
	let settled = shown.settle(&ops, Settled::Completed);
	ops.extend(settled);
	let back = format!("Binding {{ value: {:?}, mapping: Stops([", shown.back);
	let container = props_of(&ops, shown.container);
	// 48 dp of the sheet's 400 and 24 of its 600 at the end, and a sixth of that at a sixth of
	// the way, which the easing reaches at 0.0578 of the gesture.
	for stops in [
		"(-1.0, ScaleX(0.88)), ",
		"(0.0578125, ScaleX(0.9761875)), ",
		"(1.0, ScaleX(0.88))])",
		"(-1.0, ScaleY(0.96)), ",
		"(1.0, ScaleY(0.96))])",
		// Compose scales its sheet about a point as far below the sheet's bottom as its top,
		// 400 dp down, is below the window's: 700 dp below the sheet's middle as it is drawn.
		"(1.0, TranslateY(Dp(28.0)))])",
	] {
		assert!(container.contains(stops), "{stops} is not in {container}");
	}
	assert!(container.contains(&back), "{container}");
	// The content keeps its proportions, and its top.
	let content = ops
		.iter()
		.find(|op| op.contains("ScaleY(0.9166667)"))
		.unwrap_or_else(|| panic!("the content is not scaled back: {ops:#?}"));
	assert!(
		content.contains("(1.0, TranslateY(Dp(-24.999994)))"),
		"{content}"
	);
}

#[test]
fn the_partially_expanded_value_follows_the_sheet_s_height() {
	let mut shown = Showing::settled(600.);
	let ops = shown.lay_out(500.);
	assert!(
		ops.contains(&format!(
			"SetValue {{ value: {:?}, number: 0.8 }}",
			shown.shown
		)),
		"{ops:#?}"
	);
	assert_eq!(
		shown.values(),
		(SheetValue::PartiallyExpanded, SheetValue::PartiallyExpanded)
	);

	let ops = shown.lay_out(300.);
	assert!(
		ops.contains(&format!(
			"SetValue {{ value: {:?}, number: 1.0 }}",
			shown.shown
		)),
		"{ops:#?}"
	);
	assert_eq!(shown.values(), (SheetValue::Expanded, SheetValue::Expanded));
}

#[test]
fn a_sheet_rendered_again_after_it_is_dismissed_shows_itself_again() {
	let mut shown = Showing::settled(600.);
	shown.app.back(shown.sheet, false);
	let ops = support::ops(&mut shown.app);
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.requests(), [DismissRequest::Back]);
	shown.change(|sheets| sheets.shown = false);

	let ops = shown.change(|sheets| sheets.shown = true);
	assert!(shown.motion(&ops).is_none(), "{ops:#?}");
	let sheet = ops
		.iter()
		.find(|op| op.starts_with("SetProps") && op.contains("PaneTitle(\"Sheet\")"))
		.unwrap_or_else(|| panic!("the sheet is not mounted again: {ops:#?}"));
	shown.sheet = NodeId(id(sheet, "SetProps { node: NodeId("));
	let ops = shown.lay_out(600.);
	assert!(moves_to(shown.motion(&ops), "0.6666667", SHOW), "{ops:#?}");
}

#[test]
fn a_sheet_in_a_window_with_no_height_has_no_partially_expanded_value() {
	let mut shown = Showing::open(600.);
	shown.app.environment_changed({
		let mut environment = Environment::default();
		environment.viewport_size = size(px(WIDTH), px(0.));
		environment
	});
	support::ops(&mut shown.app);
	let ops = shown.lay_out(600.);
	assert!(moves_to(shown.motion(&ops), "1.0", SHOW), "{ops:#?}");
	let ops = shown.settle(&ops, Settled::Completed);
	assert!(
		props_of(&ops, shown.sheet).contains("snap_points: [0.0, 1.0]"),
		"{ops:#?}"
	);
}

#[test]
fn a_state_that_skips_its_partially_expanded_value_shows_its_sheet_expanded() {
	let mut shown = Showing::open(600.);
	let state = shown
		.app
		.update(|cx| cx.new(|cx| SheetState::new(cx).skip_partially_expanded()));
	let ops = shown.change(|sheets| sheets.state = state.clone());
	let sheet = ops
		.iter()
		.find(|op| op.starts_with("SetProps") && op.contains("PaneTitle(\"Sheet\")"))
		.unwrap_or_else(|| panic!("the sheet is not mounted again: {ops:#?}"));
	shown.sheet = NodeId(id(sheet, "SetProps { node: NodeId("));
	let shown_value = ops
		.iter()
		.find(|op| op.contains(", source: Free"))
		.unwrap_or_else(|| panic!("no value is free: {ops:#?}"));
	shown.shown = ValueId(id(shown_value, "CreateValue { value: ValueId("));
	shown.state = state;

	let ops = shown.lay_out(600.);
	assert!(moves_to(shown.motion(&ops), "1.0", SHOW), "{ops:#?}");
}
