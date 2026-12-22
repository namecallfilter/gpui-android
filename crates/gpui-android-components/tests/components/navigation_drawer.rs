//! A modal navigation drawer's sheet waits hidden in a layer that takes no input until the drawer
//! opens, and a dismissible one's beside the content that it pushes aside. A finger opens and
//! closes either with Compose's thresholds, and its state's commands, a tap on the scrim, back
//! and an accessibility service's dismiss move it with the theme's motions. A back gesture scales
//! the sheet as Compose's does. A permanent drawer has its sheet beside its content, and an item
//! is a tab that tells services whether it is selected. The side sheets' tests share this window.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{DragEnded, Environment, NodeId, Settled, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{Bounds, Entity, Window, WindowOptions, div, point, px, size, svg};
use gpui_android_components::{
	ColorScheme, Colors, DismissibleNavigationDrawer, DrawerSheet, DrawerState, DrawerValue,
	ModalNavigationDrawer, ModalSideSheet, NavigationDrawerItem, PermanentNavigationDrawer,
	StandardSideSheet, Theme,
};

use crate::support::{self, Icons};

const WIDTH: f32 = 400.;
pub(super) const HEIGHT: f32 = 800.;

const OPEN: &str = "stiffness: 380.0, damping_ratio: 0.8, delay: 0.0 }";

pub(super) const CLOSE: &str = "stiffness: 3800.0, damping_ratio: 1.0, delay: 0.0 }";

pub(super) const BACK_SETTLE: &str = "stiffness: 1500.0, damping_ratio: 1.0, delay: 0.0 }";

const PANE: &str = "PaneTitle(\"Navigation menu\")";

#[derive(Clone, Copy)]
pub(super) enum Kind {
	Modal,
	Dismissible,
	Permanent,
	ModalSideSheet,
	StandardSideSheet,
}

struct Drawers {
	state: Entity<DrawerState>,
	kind: Kind,
	clicks: Rc<Cell<u32>>,
}

impl Render for Drawers {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let clicks = Rc::clone(&self.clicks);
		let item = NavigationDrawerItem::new("inbox", "Inbox", true)
			.icon(svg().path("add.svg"))
			.badge("24")
			.on_click(move |_, _, _| clicks.set(clicks.get() + 1));
		let sheet = DrawerSheet::new().child(item);
		let content = div().h(px(100.)).child("Content");
		div().size_full().map(|root| match self.kind {
			Kind::Modal => {
				root.child(ModalNavigationDrawer::new(&self.state, sheet).child(content))
			}
			Kind::Dismissible => {
				root.child(DismissibleNavigationDrawer::new(&self.state, sheet).child(content))
			}
			Kind::Permanent => root.child(PermanentNavigationDrawer::new(sheet).child(content)),
			Kind::ModalSideSheet => root
				.child(content)
				.child(ModalSideSheet::new(&self.state).child("Details")),
			Kind::StandardSideSheet => root
				.flex()
				.child(content.flex_1())
				.child(StandardSideSheet::new(&self.state).child("Details")),
		})
	}
}

pub(super) struct Showing {
	pub(super) app: TestApp,
	state: Entity<DrawerState>,
	clicks: Rc<Cell<u32>>,
	value: Option<ValueId>,
	pub(super) opened: Vec<String>,
}

impl Showing {
	pub(super) fn open(kind: Kind) -> Self {
		Self::with_state(kind, |cx| DrawerState::new(DrawerValue::Closed, cx))
	}

	fn with_state(kind: Kind, new: impl FnOnce(&mut Context<DrawerState>) -> DrawerState) -> Self {
		let mut app = TestApp::with_assets(Icons);
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(WIDTH), px(HEIGHT));
			environment
		});
		let clicks = Rc::new(Cell::new(0));
		let state = app.update(|cx| {
			let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
			Theme::set(
				Theme {
					colors,
					..Theme::default()
				},
				cx,
			);
			let state = cx.new(new);
			let drawers = Drawers {
				state: state.clone(),
				kind,
				clicks: Rc::clone(&clicks),
			};
			cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| drawers))
				.expect("the app has no window yet");
			state
		});
		let opened = support::ops(&mut app);
		let value = values_of(&opened, "Free").next();
		Self {
			app,
			state,
			clicks,
			value,
			opened,
		}
	}

	fn opened() -> (Self, Vec<String>) {
		let mut shown = Self::open(Kind::Modal);
		let ops = shown.command(DrawerState::open);
		shown.settle(&ops, Settled::Completed);
		(shown, ops)
	}

	pub(super) fn value(&self) -> ValueId {
		self.value.expect("the drawer opens and closes")
	}

	pub(super) fn command(
		&mut self,
		command: impl FnOnce(&mut DrawerState, &mut Context<DrawerState>) -> gpui::Task<()>,
	) -> Vec<String> {
		let state = self.state.clone();
		self.app
			.update(|cx| state.update(cx, |state, cx| command(state, cx).detach()));
		support::ops(&mut self.app)
	}

	pub(super) fn settle(
		&mut self, ops: &[String], settled: impl Fn(f32) -> Settled,
	) -> Vec<String> {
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

	fn values(&mut self) -> (DrawerValue, DrawerValue) {
		let state = self.state.clone();
		self.app.update(|cx| {
			let state = state.read(cx);
			(state.current_value(), state.target_value())
		})
	}

	pub(super) fn motion(ops: &[String], value: ValueId) -> Option<&str> {
		let prefix = format!("AnimateValue {{ value: {value:?}, ");
		ops.iter().find_map(|op| op.strip_prefix(&prefix))
	}

	pub(super) fn moves_to(&self, ops: &[String], target: &str, timing: &str) -> bool {
		Self::motion(ops, self.value()).is_some_and(|motion| {
			motion.contains(&format!("target: {target}, ")) && motion.contains(timing)
		})
	}
}

pub(super) fn values_of<'ops>(
	ops: &'ops [String], source: &str,
) -> impl Iterator<Item = ValueId> + 'ops {
	let source = format!(", source: {source}");
	ops.iter()
		.filter(move |op| op.contains(&source))
		.map(|created| ValueId(id(created, "CreateValue { value: ValueId(")))
}

pub(super) fn node(ops: &[String], has: &[&str]) -> NodeId {
	let set = ops
		.iter()
		.find(|op| op.starts_with("SetProps") && has.iter().all(|has| op.contains(has)))
		.unwrap_or_else(|| panic!("no node has {has:?}: {ops:#?}"));
	NodeId(id(set, "SetProps { node: NodeId("))
}

pub(super) fn id(text: &str, prefix: &str) -> u32 {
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

pub(super) fn props_of(ops: &[String], node: NodeId) -> String {
	let prefix = format!("SetProps {{ node: {node:?}, props: [");
	ops.iter()
		.filter_map(|op| op.strip_prefix(&prefix))
		.collect::<Vec<_>>()
		.join(", ")
}

pub(super) fn drag(value: ValueId, width: f32) -> String {
	format!(
		"Set(Drag(Some(Drag {{ kind: Movement, axis: Horizontal, value: {value:?}, min: 0.0, max: \
		 1.0, travel_unit: Dp, travel: {width:?}, snap_points: [0.0, 1.0], settle: Timing {{ kind: \
		 Tween, duration: 256.0, x1: 0.4, y1: 0.0, x2: 0.2, y2: 1.0, stiffness: 0.0, \
		 damping_ratio: 0.0, delay: 0.0 }}, scrolls_content_at: Never, presses: [], velocity_threshold: \
		 Some(400.0), positional_threshold: None, coast: None, after_long_press: false }})))"
	)
}

#[test]
fn a_closed_modal_drawer_waits_hidden_in_a_layer_that_takes_no_input() {
	let shown = Showing::open(Kind::Modal);
	let ops = &shown.opened;
	let drag = drag(shown.value(), 360.);
	let hidden = format!(
		"Bind(Binding {{ value: {:?}, mapping: HiddenAt(0.0) }})",
		shown.value()
	);
	let overlay = node(ops, &["OverlayOrder("]);
	assert!(
		!props_of(ops, overlay).contains("OverlayModal(true)"),
		"{ops:#?}"
	);
	// The content and the layer both take the drag, which the layer only does once it is shown.
	let content = node(ops, &["FlexDirection(Column)", &drag]);
	let layer = node(ops, &[&hidden, &drag]);
	assert_ne!(content, layer);
	let scrim = props_of(ops, node(ops, &["Set(Background(Rgba(0x00000052)))"]));
	assert!(
		scrim.contains("Stops([(0.0, Opacity(0.0)), (1.0, Opacity(1.0))])"),
		"the scrim fades in at 0.32 as the drawer opens: {scrim}"
	);
	let slid = props_of(
		ops,
		node(ops, &[
			"Stops([(0.0, TranslateX(Fraction(-1.0))), (1.0, TranslateX(Fraction(0.0)))])",
		]),
	);
	for prop in [
		"Set(InsetLeft(Dp(0.0)))",
		"Set(Width(Dp(360.0)))",
		"Set(MaxWidth(Fraction(1.0)))",
		"Set(Height(Fraction(1.0)))",
		&hidden,
	] {
		assert!(slid.contains(prop), "{prop} is not in {slid}");
	}
	// `surfaceContainerLow`, with `CornerLargeEnd` corners.
	let container = props_of(ops, node(ops, &[PANE]));
	for prop in [
		"Set(Background(Rgba(0xf7f2faff)))",
		"Set(TopRightRadius(16.0))",
		"Set(BottomRightRadius(16.0))",
	] {
		assert!(container.contains(prop), "{prop} is not in {container}");
	}
	assert!(!container.contains("TopLeftRadius"), "{container}");
	assert!(
		!container.contains("BackHandler") && !container.contains("Dismissable"),
		"a closed drawer takes neither back nor a dismiss: {container}"
	);
	assert!(
		ops.iter()
			.any(|op| op.contains("Set(SafeAreaPadding({TOP, BOTTOM, LEFT}))")),
		"{ops:#?}"
	);
}

#[test]
fn an_opening_drawer_takes_all_input_and_a_tap_on_the_scrim_closes_it_once_it_is_open() {
	let mut shown = Showing::open(Kind::Modal);
	let ops = shown.command(DrawerState::open);
	assert!(shown.moves_to(&ops, "1.0", OPEN), "{ops:#?}");
	assert_eq!(shown.values(), (DrawerValue::Closed, DrawerValue::Open));
	let overlay = node(&shown.opened, &["OverlayOrder("]);
	assert!(
		props_of(&ops, overlay).contains("Set(OverlayModal(true))"),
		"{ops:#?}"
	);

	let ops = shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.values(), (DrawerValue::Open, DrawerValue::Open));
	let scrim = node(&shown.opened, &["Set(Background(Rgba(0x00000052)))"]);
	assert!(props_of(&ops, scrim).contains("Click"), "{ops:#?}");

	shown.app.click(scrim);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);
	assert_eq!(shown.values(), (DrawerValue::Closed, DrawerValue::Closed));
}

#[test]
fn a_drag_that_settles_the_drawer_open_or_closed_leaves_it_there() {
	let mut shown = Showing::open(Kind::Modal);
	shown.app.drag_ended(shown.value(), DragEnded::Settled {
		snap: Some(1),
		number: 1.,
	});
	assert_eq!(shown.values(), (DrawerValue::Open, DrawerValue::Open));
	shown
		.app
		.drag_ended(shown.value(), DragEnded::Cancelled(0.));
	assert_eq!(
		shown.values(),
		(DrawerValue::Open, DrawerValue::Open),
		"a command took the drawer from the finger"
	);
	shown.app.drag_ended(shown.value(), DragEnded::Settled {
		snap: Some(0),
		number: 0.,
	});
	assert_eq!(shown.values(), (DrawerValue::Closed, DrawerValue::Closed));
}

#[test]
fn back_and_a_services_dismiss_close_an_open_drawer() {
	let (mut shown, _) = Showing::opened();
	let container = node(&shown.opened, &[PANE]);
	shown.app.back(container, false);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
	shown.settle(&ops, Settled::Completed);

	let ops = shown.command(DrawerState::open);
	shown.settle(&ops, Settled::Completed);
	shown.app.dismiss_action(container);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
}

#[test]
fn a_drawer_that_the_app_keeps_open_stays_open_for_a_drag_the_scrim_back_and_a_dismiss() {
	let mut shown = Showing::with_state(Kind::Modal, |cx| {
		DrawerState::new(DrawerValue::Closed, cx)
			.confirm_value_change(|value, _| value == DrawerValue::Open)
	});
	let opening = shown.command(DrawerState::open);
	let ops = shown.settle(&opening, Settled::Completed);
	assert_eq!(shown.values(), (DrawerValue::Open, DrawerValue::Open));
	assert!(
		ops.iter().any(|op| op.contains("snap_points: [1.0]")),
		"a drag settles the drawer open: {ops:#?}"
	);

	let scrim = node(&shown.opened, &["Set(Background(Rgba(0x00000052)))"]);
	let container = node(&shown.opened, &[PANE]);
	shown.app.click(scrim);
	shown.app.dismiss_action(container);
	shown.app.back(container, false);
	let ops = support::ops(&mut shown.app);
	assert_eq!(Showing::motion(&ops, shown.value()), None, "{ops:#?}");
	let back = values_of(&opening, "Back")
		.next()
		.expect("an opening drawer takes back");
	assert!(
		Showing::motion(&ops, back)
			.is_some_and(|motion| motion.contains("target: 0.0, ") && motion.contains(BACK_SETTLE)),
		"the sheet takes back the gesture's scale: {ops:#?}"
	);
	assert_eq!(shown.values(), (DrawerValue::Open, DrawerValue::Open));

	let ops = shown.command(DrawerState::close);
	assert!(
		shown.moves_to(&ops, "0.0", CLOSE),
		"the app's own commands are not asked about: {ops:#?}"
	);
}

#[test]
fn a_state_tells_how_far_its_drawer_is_open() {
	let (mut shown, _) = Showing::opened();
	let state = shown.state.clone();
	let told = |shown: &mut Showing| {
		shown.app.update(|cx| {
			let state = state.read(cx);
			(state.offset().read(cx).number(), state.progress(cx))
		})
	};
	assert_eq!(told(&mut shown), (1., 1.));
	shown.app.value_changed(shown.value(), 0.25);
	support::ops(&mut shown.app);
	assert_eq!(told(&mut shown), (0.25, 0.25));
}

#[test]
fn a_back_gesture_scales_the_sheet_and_one_from_its_edge_narrows_it_back_as_it_closes() {
	let (mut shown, opening) = Showing::opened();
	let slid = node(&shown.opened, &["ReportsLayout(true)"]);
	let container = node(&shown.opened, &[PANE]);
	shown.app.laid_out(slid, Bounds {
		origin: point(px(0.), px(0.)),
		size: size(px(360.), px(HEIGHT)),
	});
	let ops = support::ops(&mut shown.app);
	let scaled = props_of(&ops, container);
	// 12 dp wider from the left edge and 24 narrower from the right, of 360, and 48 dp shorter, of
	// 800.
	for prop in [
		"(1.0, ScaleX(1.0333333))",
		"(-1.0, ScaleX(0.93333334))",
		"(1.0, ScaleY(0.94))",
	] {
		assert!(scaled.contains(prop), "{prop} is not in {scaled}");
	}

	let back = values_of(&opening, "Back")
		.next()
		.expect("an opening drawer takes back");
	shown.app.value_changed(back, 1.);
	shown.app.settled_back(container);
	let ops = support::ops(&mut shown.app);
	assert!(shown.moves_to(&ops, "0.0", CLOSE), "{ops:#?}");
	assert!(
		Showing::motion(&ops, back)
			.is_some_and(|motion| motion.contains("target: 0.0, ") && motion.contains(BACK_SETTLE)),
		"{ops:#?}"
	);
	let closing = props_of(&ops, container);
	assert!(
		!closing.contains("Scale") && !closing.contains("TranslateX"),
		"the sheet keeps its scale as it closes: {closing}"
	);
}

#[test]
fn a_dismissible_drawer_pushes_its_content_aside_by_its_sheet_s_width() {
	let mut shown = Showing::open(Kind::Dismissible);
	let ops = shown.opened.clone();
	let pushed = |width: &str| {
		format!("Stops([(0.0, TranslateX(Dp(0.0))), (1.0, TranslateX(Dp({width})))])")
	};
	let content = node(&ops, &[&pushed("360.0")]);
	node(&ops, &[&drag(shown.value(), 360.)]);
	let container = props_of(&ops, node(&ops, &[PANE]));
	assert!(
		container.contains("Set(Background(Rgba(0xfef7ffff)))"),
		"`surface`: {container}"
	);
	assert!(!container.contains("Radius"), "{container}");
	assert!(
		!ops.iter().any(|op| op.contains("OverlayOrder(")),
		"{ops:#?}"
	);

	let slid = node(&ops, &["ReportsLayout(true)"]);
	shown.app.laid_out(slid, Bounds {
		origin: point(px(-300.), px(0.)),
		size: size(px(300.), px(HEIGHT)),
	});
	let ops = support::ops(&mut shown.app);
	assert!(
		props_of(&ops, content).contains(&pushed("300.0")),
		"{ops:#?}"
	);
	assert!(
		ops.iter().any(|op| op.contains(&drag(shown.value(), 300.))),
		"{ops:#?}"
	);
}

#[test]
fn a_permanent_drawer_has_its_sheet_beside_its_content() {
	let shown = Showing::open(Kind::Permanent);
	let sheet = props_of(&shown.opened, node(&shown.opened, &[PANE]));
	for prop in [
		"Set(Width(Dp(360.0)))",
		"Set(FlexShrink(0.0))",
		"Set(Background(Rgba(0xfef7ffff)))",
	] {
		assert!(sheet.contains(prop), "{prop} is not in {sheet}");
	}
}

#[test]
fn an_item_is_a_tab_on_the_secondary_container_while_it_is_selected() {
	let mut shown = Showing::open(Kind::Permanent);
	let ops = &shown.opened;
	let item = node(ops, &["AccessibilityRole(Some(Tab))"]);
	let props = props_of(ops, item);
	for prop in [
		"Set(Selected(Some(true)))",
		"Set(Background(Rgba(0xe8def8ff)))",
		"Set(MinHeight(Dp(56.0)))",
		"Set(PaddingLeft(Dp(16.0)))",
		"Set(PaddingRight(Dp(24.0)))",
		"Set(TopLeftRadius(9999.0))",
	] {
		assert!(props.contains(prop), "{prop} is not in {props}");
	}
	// The label and the badge in `onSecondaryContainer`.
	for text in ["Inbox", "24"] {
		assert!(
			ops.iter().any(|op| op.contains(&format!(
				"Set(Text(\"{text}\")), Set(TextColor(Rgba(0x1d192bff)))"
			))),
			"{text}: {ops:#?}"
		);
	}
	shown.app.click(item);
	assert_eq!(shown.clicks.get(), 1);
}
