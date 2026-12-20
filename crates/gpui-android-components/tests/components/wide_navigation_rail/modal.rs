//! A modal wide navigation rail is a collapsed rail in the layout, which keeps its width. Expanded,
//! it expands from the collapsed rail in a modal layer over a scrim, and leaves the layer once it
//! has collapsed again. A rail that hides on collapse slides into the window instead, and a finger
//! drags it out. A tap on the scrim, back, an accessibility service's dismiss and a drag that
//! hides the rail ask the app to collapse it while it is expanded, and a back gesture scales the
//! rail as Compose's does.

use std::collections::BTreeSet;

use gpui::android::{DragEnded, Environment, NodeId, Settled, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{Bounds, Entity, Window, WindowOptions, div, point, px, size, svg};
use gpui_android_components::{
	ColorScheme, Colors, DismissRequest, ModalWideNavigationRail, Theme, WideNavigationRailItem,
};

use crate::support::{self, Icons};

const WIDTH: f32 = 600.;
const HEIGHT: f32 = 800.;

const SPATIAL: &str = "stiffness: 380.0, damping_ratio: 0.8, delay: 0.0 }";

const RAIL: f32 = 220.;

const BACK_SETTLE: &str = "stiffness: 1500.0, damping_ratio: 1.0, delay: 0.0 }";

struct Rails {
	expanded: bool,
	hides: bool,
	collapses: bool,
	labels: [&'static str; 2],
	requests: Vec<DismissRequest>,
}

impl Render for Rails {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let asked = cx.listener(|rails: &mut Self, request: &DismissRequest, _, cx| {
			rails.requests.push(*request);
			if rails.collapses {
				rails.expanded = false;
				cx.notify();
			}
		});
		let items = self.labels.into_iter().enumerate().map(|(index, label)| {
			WideNavigationRailItem::new(label, label, svg().path("add.svg"), index == 0)
		});
		div().size_full().flex().child(
			ModalWideNavigationRail::new("rail", asked)
				.expanded(self.expanded)
				.hide_on_collapse(self.hides)
				.pane_title("Rail")
				.items(items),
		)
	}
}

struct Showing {
	app: TestApp,
	rails: Entity<Rails>,
	ops: Vec<String>,
}

impl Showing {
	fn open(hides: bool) -> Self {
		let mut app = TestApp::with_assets(Icons);
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(WIDTH), px(HEIGHT));
			environment
		});
		let rails = app.update(|cx| {
			let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
			Theme::set(
				Theme {
					colors,
					..Theme::default()
				},
				cx,
			);
			let rails = cx.new(|_| Rails {
				expanded: false,
				hides,
				collapses: false,
				labels: ["One", "Two"],
				requests: Vec::new(),
			});
			let root = rails.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.expect("the app has no window yet");
			rails
		});
		let mut shown = Self {
			app,
			rails,
			ops: Vec::new(),
		};
		shown.take();
		shown.lay_out(RAIL);
		shown
	}

	fn take(&mut self) -> Vec<String> {
		let ops = support::ops(&mut self.app);
		self.ops.extend(ops.iter().cloned());
		ops
	}

	fn lay_out(&mut self, rail_width: f32) -> Vec<String> {
		let mut listening = BTreeSet::new();
		for op in &self.ops {
			if let Some(set) = op.strip_prefix("SetProps { node: NodeId(") {
				let node = NodeId(id(set, ""));
				if set.contains("Set(ReportsLayout(true))") {
					listening.insert(node);
				} else if set.contains("Reset(ReportsLayout)") {
					listening.remove(&node);
				}
			} else if let Some(deleted) = op.strip_prefix("Delete { node: NodeId(") {
				listening.remove(&NodeId(id(deleted, "")));
			}
		}
		let rail = self.find("PaneTitle(\"Rail\")");
		for node in listening {
			let (width, height) = if Some(node) == rail {
				(rail_width, HEIGHT)
			} else {
				(40., 16.)
			};
			let bounds = Bounds {
				origin: point(px(0.), px(0.)),
				size: size(px(width), px(height)),
			};
			self.app.laid_out(node, bounds);
		}
		self.take()
	}

	fn change(&mut self, change: impl FnOnce(&mut Rails)) -> Vec<String> {
		let rails = self.rails.clone();
		self.app.update(|cx| {
			rails.update(cx, |rails, cx| {
				change(rails);
				cx.notify();
			});
		});
		self.take()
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
		self.take()
	}

	fn find(&self, has: &str) -> Option<NodeId> {
		self.ops
			.iter()
			.rev()
			.find(|op| op.starts_with("SetProps") && op.contains(has))
			.map(|op| NodeId(id(op, "SetProps { node: NodeId(")))
	}

	fn node(&self, has: &str) -> NodeId {
		self.find(has)
			.unwrap_or_else(|| panic!("no node has {has}: {:#?}", self.ops))
	}

	fn requests(&mut self) -> Vec<DismissRequest> {
		let rails = self.rails.clone();
		self.app.update(|cx| rails.read(cx).requests.clone())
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

fn animations(ops: &[String]) -> Vec<&str> {
	ops.iter()
		.filter_map(|op| op.strip_prefix("AnimateValue { "))
		.collect()
}

fn tabs(ops: &[String]) -> usize {
	ops.iter()
		.filter(|op| op.contains("AccessibilityRole(Some(Tab))"))
		.count()
}

fn deletes(ops: &[String], node: NodeId) -> bool {
	ops.contains(&format!("Delete {{ node: {node:?} }}"))
}

#[test]
fn a_collapsed_rail_is_a_collapsed_rail_in_the_layout_with_nothing_over_it() {
	let shown = Showing::open(false);
	let ops = &shown.ops;
	assert_eq!(tabs(ops), 2, "{ops:#?}");
	assert!(
		!ops.iter().any(|op| op.contains("kind: Overlay")),
		"{ops:#?}"
	);
	let rail = shown.node("SafeAreaPadding");
	assert!(
		props_of(ops, rail).contains("Background(Rgba(0xfef7ffff))"),
		"the collapsed rail is on the surface: {ops:#?}"
	);
	assert!(
		ops.iter()
			.any(|op| op.contains("Set(FlexDirection(Column)), Set(Width(Dp(96.0)))")),
		"{ops:#?}"
	);
}

#[test]
fn an_expanded_rail_expands_from_the_collapsed_rail_over_a_scrim_and_leaves_once_collapsed() {
	let mut shown = Showing::open(false);
	let column = shown.node("PaddingTop(Dp(44.0))");
	let expanding = shown.change(|rails| rails.expanded = true);
	let layer = shown.node("OverlayModal(true)");
	assert!(
		!props_of(&expanding, column).contains("Width"),
		"the rail in the layout stays 96 dp wide: {expanding:#?}"
	);
	assert_eq!(
		tabs(&expanding),
		2,
		"the items move to the layer: {expanding:#?}"
	);
	let rail = shown.node("PaneTitle(\"Rail\")");
	let look = props_of(&expanding, rail);
	for prop in ["Background(Rgba(0xf3edf7ff))", "TopLeftRadius(16.0)"] {
		assert!(look.contains(prop), "{prop} is not in {look}");
	}
	assert!(
		expanding
			.iter()
			.any(|op| op.contains("Stops([(0.0, Width(Dp(96.0))), (1.0, Width(Dp(220.0)))])")),
		"the rail widens from collapsed: {expanding:#?}"
	);
	let [expand] = animations(&expanding)[..] else {
		panic!("one value moves: {expanding:#?}");
	};
	assert!(
		expand.contains("target: 1.0, ") && expand.contains(SPATIAL),
		"{expand}"
	);
	let scrim = props_of(&expanding, layer);
	for prop in [
		"Background(Rgba(0x00000052))",
		// The scrim fades in and out with the theme's `default_effects`.
		"Transition { prop: Background, timing: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: \
		 0.0, x2: 0.0, y2: 0.0, stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 } }",
	] {
		assert!(scrim.contains(prop), "{prop} is not in {scrim}");
	}
	let entrance = format!("Enter {{ node: {layer:?}, from: [Background(Rgba(0x00000000))] }}");
	assert!(
		expanding.contains(&entrance),
		"the scrim fades in: {expanding:#?}"
	);
	shown.settle(&expanding, Settled::Completed);

	let collapsing = shown.change(|rails| rails.expanded = false);
	assert!(
		props_of(&collapsing, layer).contains("Reset(Background)"),
		"the scrim fades out: {collapsing:#?}"
	);
	let [collapse] = animations(&collapsing)[..] else {
		panic!("one value moves: {collapsing:#?}");
	};
	assert!(
		collapse.contains("target: 0.0, ") && collapse.contains(SPATIAL),
		"{collapse}"
	);
	assert!(
		!deletes(&collapsing, layer),
		"the rail collapses in its layer"
	);
	let collapsed = shown.settle(&collapsing, Settled::Completed);
	assert!(deletes(&collapsed, layer), "{collapsed:#?}");
	assert_eq!(
		tabs(&collapsed),
		2,
		"the items are back in the layout: {collapsed:#?}"
	);
}

#[test]
fn a_collapse_that_an_expand_overtakes_leaves_the_rail_in_its_layer() {
	let mut shown = Showing::open(false);
	let expanding = shown.change(|rails| rails.expanded = true);
	let layer = shown.node("OverlayModal(true)");
	shown.settle(&expanding, Settled::Completed);
	let collapsing = shown.change(|rails| rails.expanded = false);
	let expanding = shown.change(|rails| rails.expanded = true);
	let settled = shown.settle(&collapsing, Settled::Completed);
	assert!(!deletes(&settled, layer), "{settled:#?}");
	shown.settle(&expanding, Settled::Completed);
	assert!(!deletes(&shown.ops, layer), "{:#?}", shown.ops);
}

#[test]
fn a_rail_collapsed_with_items_whose_labels_are_not_laid_out_yet_leaves_its_layer_at_once() {
	let mut shown = Showing::open(false);
	let expanding = shown.change(|rails| rails.expanded = true);
	let layer = shown.node("OverlayModal(true)");
	shown.settle(&expanding, Settled::Completed);
	let collapsed = shown.change(|rails| {
		rails.expanded = false;
		rails.labels = ["Three", "Four"];
	});
	assert!(
		animations(&collapsed).is_empty(),
		"the rail cannot move by labels it has not measured: {collapsed:#?}"
	);
	assert!(deletes(&collapsed, layer), "{collapsed:#?}");
}

#[test]
fn a_tap_on_the_scrim_back_and_a_dismiss_ask_to_collapse_the_rail_and_nothing_asks_as_it_collapses()
{
	let mut shown = Showing::open(false);
	let expanding = shown.change(|rails| rails.expanded = true);
	shown.settle(&expanding, Settled::Completed);
	let layer = shown.node("OverlayModal(true)");
	let rail = shown.node("PaneTitle(\"Rail\")");
	shown.app.click_outside(layer);
	shown.app.back(rail, false);
	shown.app.dismiss_action(rail);
	let asked = shown.take();
	let requests = [
		DismissRequest::ClickOutside,
		DismissRequest::Back,
		DismissRequest::ClickOutside,
	];
	assert_eq!(shown.requests(), requests);
	assert!(
		animations(&asked).is_empty(),
		"the rail stays until the app collapses it: {asked:#?}"
	);

	shown.change(|rails| rails.collapses = true);
	shown.app.back(rail, false);
	let collapsing = shown.take();
	assert!(
		animations(&collapsing)
			.iter()
			.any(|motion| motion.contains("target: 0.0, ") && motion.contains(SPATIAL)),
		"{collapsing:#?}"
	);
	shown.app.click_outside(layer);
	shown.app.back(rail, false);
	shown.app.dismiss_action(rail);
	assert_eq!(
		shown.requests(),
		[&requests[..], &[DismissRequest::Back]].concat(),
		"a collapsing rail asks nothing"
	);
}

#[test]
fn a_back_gesture_scales_the_rail_toward_its_edge_and_its_layout_keeps_its_proportions() {
	let mut shown = Showing::open(false);
	let expanding = shown.change(|rails| rails.expanded = true);
	shown.settle(&expanding, Settled::Completed);
	let laid_out = shown.lay_out(RAIL);
	let rail = shown.node("PaneTitle(\"Rail\")");
	let scaled = props_of(&laid_out, rail);
	// 24 dp of the rail's 220 at the end, wider for a gesture from the left edge, which the back
	// value takes toward 1, and narrower from the right, about the rail's left edge, and 48 dp of
	// its 800 shorter, along the easing, which reaches a sixth of the way at 0.0578 of the gesture.
	for stops in [
		"(-1.0, ScaleX(0.8909091)), ",
		"(0.0578125, ScaleX(1.0216477)), ",
		"(1.0, ScaleX(1.1090909))])",
		"(-1.0, TranslateX(Fraction(-0.054545462))), ",
		"(1.0, TranslateX(Fraction(0.054545462)))])",
		"(-1.0, ScaleY(0.94)), ",
		"(1.0, ScaleY(0.94))])",
	] {
		assert!(scaled.contains(stops), "{stops} is not in {scaled}");
	}
	// The layout in it is as much narrower as the rail is shorter, about its right edge.
	let layout = laid_out
		.iter()
		.find(|op| op.contains("(1.0, ScaleX(0.847541))"))
		.unwrap_or_else(|| panic!("the layout is not scaled back: {laid_out:#?}"));
	for stops in [
		"(-1.0, ScaleX(1.0551021)), ",
		"(1.0, TranslateX(Fraction(0.07622951)))])",
	] {
		assert!(layout.contains(stops), "{stops} is not in {layout}");
	}

	let back = ValueId(id(
		laid_out
			.iter()
			.find_map(|op| op.split("Binding { value: ValueId(").nth(1))
			.expect("the rail is bound to its back value"),
		"",
	));
	shown.app.value_changed(back, 1.);
	shown.app.settled_back(rail);
	let backed = shown.take();
	assert_eq!(shown.requests(), [DismissRequest::Back]);
	let [restore] = animations(&backed)[..] else {
		panic!("the back value moves back: {backed:#?}");
	};
	assert!(
		restore.starts_with(&format!("value: {back:?}, "))
			&& restore.contains("target: 0.0, ")
			&& restore.contains(BACK_SETTLE),
		"a rail that the app keeps expanded goes back to where it was: {restore}"
	);
}

#[test]
fn a_rail_expanded_again_after_a_back_gesture_collapsed_it_is_no_longer_scaled() {
	let mut shown = Showing::open(false);
	shown.change(|rails| rails.collapses = true);
	let expanding = shown.change(|rails| rails.expanded = true);
	shown.settle(&expanding, Settled::Completed);
	let laid_out = shown.lay_out(RAIL);
	let rail = shown.node("PaneTitle(\"Rail\")");
	let back = ValueId(id(
		laid_out
			.iter()
			.find_map(|op| op.split("Binding { value: ValueId(").nth(1))
			.expect("the rail is bound to its back value"),
		"",
	));
	shown.app.value_changed(back, 1.);
	shown.app.settled_back(rail);
	let collapsing = shown.take();
	assert_eq!(shown.requests(), [DismissRequest::Back]);
	shown.settle(&collapsing, Settled::Completed);

	let expanding = shown.change(|rails| rails.expanded = true);
	let reset = format!("SetValue {{ value: {back:?}, number: 0.0 }}");
	assert!(
		expanding.contains(&reset),
		"the back value is back at 0: {expanding:#?}"
	);
}

#[test]
fn a_rail_that_hides_on_collapse_slides_in_and_a_drag_that_hides_it_asks_to_collapse_it() {
	let mut shown = Showing::open(true);
	assert_eq!(tabs(&shown.ops), 0, "nothing is in the layout");
	let sliding = shown.change(|rails| rails.expanded = true);
	let layer = shown.node("OverlayModal(true)");
	assert!(
		sliding.iter().any(|op| op.contains(
			"Stops([(0.0, TranslateX(Fraction(-1.0))), (1.0, TranslateX(Fraction(0.0)))])"
		)),
		"the rail slides in from off its left edge: {sliding:#?}"
	);
	assert!(
		sliding
			.iter()
			.any(|op| op.contains("Set(MinWidth(Dp(220.0))), Set(MaxWidth(Dp(360.0)))")),
		"the rail is expanded as it slides: {sliding:#?}"
	);
	let [slide] = animations(&sliding)[..] else {
		panic!("one value moves: {sliding:#?}");
	};
	assert!(
		slide.contains("target: 1.0, ") && slide.contains(SPATIAL),
		"{slide}"
	);
	let value = ValueId(id(slide, "value: ValueId("));
	let drag = sliding
		.iter()
		.find(|op| op.contains("Drag("))
		.unwrap_or_else(|| panic!("a finger drags the rail: {sliding:#?}"));
	for part in [
		"axis: Horizontal",
		"Fraction(1.0)",
		"snap_points: [0.0, 1.0]",
		"velocity_threshold: Some(125.0)",
	] {
		assert!(drag.contains(part), "{part} is not in {drag}");
	}
	shown.settle(&sliding, Settled::Completed);

	shown.app.drag_ended(value, DragEnded::Settled {
		snap: Some(1),
		number: 1.,
	});
	assert_eq!(shown.requests(), []);
	shown.app.drag_ended(value, DragEnded::Settled {
		snap: Some(0),
		number: 0.,
	});
	let kept = shown.take();
	assert_eq!(shown.requests(), [DismissRequest::Drag]);
	assert!(
		animations(&kept)
			.iter()
			.any(|motion| motion.contains("target: 1.0, ")),
		"a rail that the app keeps expanded slides back in: {kept:#?}"
	);
	shown.settle(&kept, Settled::Completed);

	shown.change(|rails| rails.collapses = true);
	shown.app.drag_ended(value, DragEnded::Settled {
		snap: Some(0),
		number: 0.,
	});
	let hidden = shown.take();
	assert!(
		deletes(&hidden, layer),
		"a rail that a drag hid leaves its layer at once: {hidden:#?}"
	);

	let showing = shown.change(|rails| rails.expanded = true);
	shown.settle(&showing, Settled::Completed);
	shown.change(|rails| rails.expanded = false);
	shown.app.drag_ended(value, DragEnded::Settled {
		snap: Some(0),
		number: 0.,
	});
	shown.take();
	assert_eq!(
		shown.requests(),
		[DismissRequest::Drag; 2],
		"a drag that hides a rail the app has collapsed asks nothing"
	);
}

#[test]
fn a_back_gesture_scales_a_rail_expanded_again_from_where_it_rests_and_not_from_its_collapse() {
	let mut shown = Showing::open(false);
	let expanding = shown.change(|rails| rails.expanded = true);
	shown.settle(&expanding, Settled::Completed);
	shown.lay_out(RAIL);
	let collapsing = shown.change(|rails| rails.expanded = false);
	shown.lay_out(100.);
	shown.settle(&collapsing, Settled::Completed);

	let expanding = shown.change(|rails| rails.expanded = true);
	let rail = shown.node("PaneTitle(\"Rail\")");
	let scaled = props_of(&expanding, rail);
	assert!(
		scaled.contains("(1.0, ScaleX(1.1090909))])"),
		"24 dp of the rail's 220 at rest: {scaled}"
	);
}
