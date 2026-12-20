//! A navigator shows the top screen of its stack. A push moves a screen in over the one it covers
//! and a pop moves the top screen out, each over 700 ms, and a screen is hidden only while the one
//! over it is in.
//! The top screen takes back while a screen is under it, and a completed back gesture, which has
//! moved the screen out already, only unmounts it.
//! The navigator keeps the route of each screen, sets its stack at once, and returns a result to a
//! screen that pushed another for one.
//! A route's transition, whether it is opaque and the app's back request change how its screen
//! moves, what it hides and when back pops it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{HostEvent, NodeId, Settled, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{AnyView, Entity, Task, Window, WindowOptions, div};
use gpui_android_components::{Navigator, RouteTransition};
use gpui_android_wire::{Batch, Header};

use crate::support;

struct Page(&'static str);

type Pages = Navigator<&'static str>;

fn page(&name: &&'static str, cx: &mut Context<Pages>) -> AnyView {
	cx.new(|_| Page(name)).into()
}

impl Render for Page {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().size_full().child(self.0)
	}
}

#[derive(Clone, Copy)]
struct Shown {
	node: NodeId,
	value: ValueId,
}

pub(super) const FADE: &str =
	"Stops([(-1.0, Opacity(0.0)), (0.0, Opacity(1.0)), (1.0, Opacity(0.0))])";
pub(super) const SCALE_X: &str =
	"Stops([(-1.0, ScaleX(0.7)), (0.0, ScaleX(1.0)), (1.0, ScaleX(0.7))])";
pub(super) const SCALE_Y: &str =
	"Stops([(-1.0, ScaleY(0.7)), (0.0, ScaleY(1.0)), (1.0, ScaleY(0.7))])";

const MOTION: &str = "timing: Timing { kind: Tween, duration: 700.0, x1: 0.4, y1: 0.0, x2: 0.2, \
                      y2: 1.0, stiffness: 0.0, damping_ratio: 0.0, delay: 0.0 } }";

pub(super) const SETTLE: &str = "source: Back { settle: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: \
                      0.0, x2: 0.0, y2: 0.0, stiffness: 1600.0, damping_ratio: 1.0, delay: 0.0 } } }";

fn open(app: &mut TestApp) -> (Entity<Pages>, Shown) {
	let (navigator, ops) = opened(app);
	(navigator, mounted(&ops))
}

fn opened(app: &mut TestApp) -> (Entity<Pages>, Vec<String>) {
	opened_with(app, page)
}

fn opened_with(
	app: &mut TestApp, view: impl Fn(&&'static str, &mut Context<Pages>) -> AnyView + 'static,
) -> (Entity<Pages>, Vec<String>) {
	opened_as(app, |cx| Navigator::new("First", view, cx))
}

fn configured(
	app: &mut TestApp, configure: impl FnOnce(Pages) -> Pages + 'static,
) -> (Entity<Pages>, Shown) {
	let (navigator, ops) = opened_as(app, |cx| configure(Navigator::new("First", page, cx)));
	(navigator, mounted(&ops))
}

fn opened_as(
	app: &mut TestApp, make: impl FnOnce(&mut Context<Pages>) -> Pages + 'static,
) -> (Entity<Pages>, Vec<String>) {
	let navigator = app.update(|cx| {
		let navigator = cx.new(make);
		let root = navigator.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		navigator
	});
	(navigator, support::ops(app))
}

fn change(
	app: &mut TestApp, navigator: &Entity<Pages>,
	change: impl FnOnce(&mut Pages, &mut Context<Pages>),
) -> Vec<String> {
	app.update(|cx| navigator.update(cx, change));
	support::ops(app)
}

fn push(app: &mut TestApp, navigator: &Entity<Pages>, name: &'static str) -> (Shown, Vec<String>) {
	let ops = change(app, navigator, |navigator, cx| navigator.push(name, cx));
	(mounted(&ops), ops)
}

fn push_for_number(app: &mut TestApp, navigator: &Entity<Pages>) -> Task<Option<u32>> {
	app.update(|cx| navigator.update(cx, |navigator, cx| navigator.push_for_result("Picker", cx)))
}

fn pushed(app: &mut TestApp, navigator: &Entity<Pages>, name: &'static str) -> Shown {
	let (shown, ops) = push(app, navigator, name);
	complete(app, &ops);
	support::ops(app);
	shown
}

/// Pushes a page named `name` with the host's acknowledgements held, so that the host takes events
/// for what it showed before the push, and returns its screen and the header of the batch that
/// pushes it, which the host acknowledges once it has applied it.
fn push_unapplied(
	app: &mut TestApp, navigator: &Entity<Pages>, name: &'static str,
) -> (Shown, Header) {
	app.hold_acknowledgements();
	app.update(|cx| navigator.update(cx, |navigator, cx| navigator.push(name, cx)));
	let push = app.take_batches().pop().expect("a push sends a batch");
	let push = Batch::parse(&push).expect("the engine writes well-formed batches");
	let ops: Vec<String> = push.ops().map(|op| format!("{op:?}")).collect();
	(mounted(&ops), push.header())
}

fn mounted(ops: &[String]) -> Shown {
	*all_mounted(ops)
		.first()
		.unwrap_or_else(|| panic!("no value is created: {ops:#?}"))
}

fn all_mounted(ops: &[String]) -> Vec<Shown> {
	all_mounted_with(ops, FADE)
}

/// The screens mounted in `ops`, found by the `mapping` that each binds to its value.
fn all_mounted_with(ops: &[String], mapping: &str) -> Vec<Shown> {
	let values = ops
		.iter()
		.filter_map(|op| op.strip_prefix("CreateValue { value: ValueId("));
	values
		.map(|value| {
			let value = ValueId(id(value));
			let faded = bind(value, mapping);
			let node = ops
				.iter()
				.filter(|op| op.contains(&faded))
				.find_map(|op| op.strip_prefix("SetProps { node: NodeId("))
				.unwrap_or_else(|| panic!("no node fades with {value:?}: {ops:#?}"));
			Shown {
				node: NodeId(id(node)),
				value,
			}
		})
		.collect()
}

fn id(text: &str) -> u32 {
	let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
	digits.parse().expect("an id is a number")
}

fn complete(app: &mut TestApp, ops: &[String]) {
	settle(app, ops, Settled::Completed);
}

fn settle(app: &mut TestApp, ops: &[String], settled: impl Fn(f32) -> Settled) {
	for op in ops {
		let Some(animation) = op.strip_prefix("AnimateValue { value: ValueId(") else {
			continue;
		};
		let field = |name: &str| {
			let start = animation.find(name).expect("an animation has the field") + name.len();
			let end = start
				+ animation[start..]
					.find(',')
					.expect("a field ends with a comma");
			&animation[start..end]
		};
		let value = ValueId(id(animation));
		let token = field("token: ").parse().expect("a token is a number");
		let target = field("target: ").parse().expect("a target is a number");
		app.value_settled(value, token, settled(target));
	}
}

fn props_of(ops: &[String], node: NodeId) -> String {
	let prefix = format!("SetProps {{ node: {node:?}, props: [");
	ops.iter()
		.filter_map(|op| op.strip_prefix(&prefix))
		.collect::<Vec<_>>()
		.join(", ")
}

pub(super) fn bind(value: ValueId, mapping: &str) -> String {
	format!("Bind(Binding {{ value: {value:?}, mapping: {mapping} }})")
}

fn animates(ops: &[String], value: ValueId, target: &str) -> bool {
	let animation = format!("AnimateValue {{ value: {value:?}, ");
	let target = format!("target: {target}, {MOTION}");
	ops.iter()
		.any(|op| op.starts_with(&animation) && op.ends_with(&target))
}

fn deletes(ops: &[String], node: NodeId) -> bool {
	ops.contains(&format!("Delete {{ node: {node:?} }}"))
}

fn takes_back(ops: &[String], shown: Shown) -> bool {
	let props = props_of(ops, shown.node);
	props.contains("Set(BackHandler(Some(")
		&& props.contains(&format!("Set(BackValue(Some({:?})))", shown.value))
}

#[test]
fn the_first_screen_is_shown_and_leaves_back_to_the_system() {
	let mut app = TestApp::new();
	let (_navigator, ops) = opened(&mut app);
	let first = mounted(&ops);
	let props = props_of(&ops, first.node);
	assert!(!props.contains("BackHandler"), "{props}");
	assert!(!props.contains("Hidden"), "{props}");
	assert!(
		ops.iter().any(|op| op.starts_with(&format!(
			"CreateValue {{ value: {:?}, number: 0.0, ",
			first.value
		))),
		"the first screen is shown: {ops:#?}"
	);
}

#[test]
fn a_push_mounts_the_screen_dismissed_and_moves_it_in_over_the_one_it_covers() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let (second, ops) = push(&mut app, &navigator, "Second");

	assert!(
		ops.contains(&format!(
			"CreateValue {{ value: {:?}, number: 1.0, {SETTLE}",
			second.value
		)),
		"{ops:#?}"
	);
	let props = props_of(&ops, second.node);
	for mapping in [FADE, SCALE_X, SCALE_Y] {
		assert!(props.contains(&bind(second.value, mapping)), "{props}");
	}
	assert!(animates(&ops, second.value, "0.0"), "{ops:#?}");
	assert!(
		props_of(&ops, first.node).contains(&bind(second.value, "HiddenAt(0.0)")),
		"the first screen is hidden once the second is in: {ops:#?}"
	);
	assert!(
		ops.contains(&format!(
			"SetChildren {{ node: NodeId(0), children: [{:?}, {:?}] }}",
			first.node, second.node
		)),
		"{ops:#?}"
	);
}

#[test]
fn the_top_screen_takes_back_while_a_screen_is_under_it() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let (second, ops) = push(&mut app, &navigator, "Second");
	assert!(takes_back(&ops, second), "{ops:#?}");
	assert!(
		!props_of(&ops, first.node).contains("BackHandler"),
		"{ops:#?}"
	);
	complete(&mut app, &ops);
	support::ops(&mut app);

	let (third, ops) = push(&mut app, &navigator, "Third");
	assert!(takes_back(&ops, third), "{ops:#?}");
	assert!(
		props_of(&ops, second.node).contains("Reset(BackHandler), Reset(BackValue)"),
		"{ops:#?}"
	);

	let ops = change(&mut app, &navigator, Navigator::pop);
	assert!(
		props_of(&ops, third.node).contains("Reset(BackHandler), Reset(BackValue)"),
		"a popped screen takes no back as it moves out: {ops:#?}"
	);
	assert!(takes_back(&ops, second), "{ops:#?}");
}

#[test]
fn each_screen_is_hidden_only_while_the_one_over_it_is_in() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let (second, mut ops) = push(&mut app, &navigator, "Second");
	let (third, pushed_over) = push(&mut app, &navigator, "Third");
	ops.extend(pushed_over);

	let props = props_of(&ops, first.node);
	assert!(
		props.contains(&bind(second.value, "HiddenAt(0.0)")),
		"{props}"
	);
	assert!(
		!props.contains("Set(Hidden(true))"),
		"the first screen shows while the second moves: {props}"
	);
	assert!(
		props_of(&ops, second.node).contains(&bind(third.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
}

#[test]
fn a_view_on_the_stack_twice_takes_back_only_where_it_is_on_top() {
	let mut app = TestApp::new();
	let again = app.update(|cx| cx.new(|_| Page("Again")));
	let (navigator, _) = opened_with(&mut app, move |name, cx| {
		if *name == "Again" {
			again.clone().into()
		} else {
			page(name, cx)
		}
	});
	let (below, ops) = push(&mut app, &navigator, "Again");
	complete(&mut app, &ops);
	support::ops(&mut app);

	let (top, ops) = push(&mut app, &navigator, "Again");
	assert_ne!(top.node, below.node);
	assert!(takes_back(&ops, top), "{ops:#?}");
	assert!(
		props_of(&ops, below.node).contains("Reset(BackHandler), Reset(BackValue)"),
		"{ops:#?}"
	);
}

#[test]
fn a_pop_moves_the_top_screen_out_and_then_unmounts_it() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");

	let ops = change(&mut app, &navigator, Navigator::pop);
	assert!(animates(&ops, second.value, "1.0"), "{ops:#?}");
	assert!(!deletes(&ops, second.node), "{ops:#?}");

	complete(&mut app, &ops);
	let ops = support::ops(&mut app);
	assert!(deletes(&ops, second.node), "{ops:#?}");
	assert!(
		ops.contains(&format!("DeleteValue {{ value: {:?} }}", second.value)),
		"{ops:#?}"
	);
	assert!(
		props_of(&ops, first.node).contains("Reset(Hidden)"),
		"{ops:#?}"
	);
}

#[test]
fn a_pop_of_the_only_screen_does_nothing() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	assert_eq!(
		change(&mut app, &navigator, Navigator::pop),
		Vec::<String>::new()
	);
}

#[test]
fn a_completed_back_gesture_only_unmounts_the_top_screen() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let third = pushed(&mut app, &navigator, "Third");

	app.value_changed(third.value, 1.);
	app.settled_back(third.node);
	let ops = support::ops(&mut app);
	assert!(deletes(&ops, third.node), "{ops:#?}");
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"{ops:#?}"
	);
	assert!(takes_back(&ops, second), "{ops:#?}");
}

#[test]
fn a_completed_back_gesture_while_a_screen_moves_out_unmounts_both() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let third = pushed(&mut app, &navigator, "Third");
	change(&mut app, &navigator, Navigator::pop);

	app.value_changed(second.value, 1.);
	app.settled_back(second.node);
	let ops = support::ops(&mut app);
	assert!(deletes(&ops, second.node), "{ops:#?}");
	assert!(deletes(&ops, third.node), "{ops:#?}");
	assert!(
		props_of(&ops, first.node).contains("Reset(Hidden)"),
		"{ops:#?}"
	);
}

#[test]
fn a_completed_back_gesture_for_a_screen_that_a_push_has_covered_since_unmounts_that_screen() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let (third, Header { attachment, seq }) = push_unapplied(&mut app, &navigator, "Third");

	app.value_changed(second.value, 1.);
	app.settled_back(second.node);
	app.send(HostEvent::Applied { attachment, seq });
	let ops = support::ops(&mut app);
	assert!(deletes(&ops, second.node), "{ops:#?}");
	assert!(!deletes(&ops, third.node), "{ops:#?}");
}

#[test]
fn any_other_back_for_a_screen_that_a_push_has_covered_since_pops_the_new_screen() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let (third, Header { attachment, seq }) = push_unapplied(&mut app, &navigator, "Third");

	app.back(second.node, false);
	app.send(HostEvent::Applied { attachment, seq });
	let ops = support::ops(&mut app);
	assert!(animates(&ops, third.value, "1.0"), "{ops:#?}");
	assert!(!deletes(&ops, second.node), "{ops:#?}");
	assert!(takes_back(&ops, second), "{ops:#?}");
}

#[test]
fn a_back_that_settled_no_value_moves_the_top_screen_out_and_then_unmounts_it() {
	for gesture in [false, true] {
		let mut app = TestApp::new();
		let (navigator, _) = open(&mut app);
		let second = pushed(&mut app, &navigator, "Second");

		app.back(second.node, gesture);
		let ops = support::ops(&mut app);
		assert!(animates(&ops, second.value, "1.0"), "{ops:#?}");
		assert!(!deletes(&ops, second.node), "{ops:#?}");

		complete(&mut app, &ops);
		assert!(deletes(&support::ops(&mut app), second.node));
	}
}

#[test]
fn a_screen_keeps_its_bindings_from_push_to_pop() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");

	let (_, pushed_over) = push(&mut app, &navigator, "Third");
	complete(&mut app, &pushed_over);
	let mut ops = pushed_over;
	ops.extend(support::ops(&mut app));
	let popped = change(&mut app, &navigator, Navigator::pop);
	complete(&mut app, &popped);
	ops.extend(popped);
	ops.extend(support::ops(&mut app));

	let props = props_of(&ops, second.node);
	for prop in ["Opacity", "ScaleX", "ScaleY"] {
		assert!(!props.contains(prop), "{props}");
	}
	let ops = change(&mut app, &navigator, Navigator::pop);
	assert!(animates(&ops, second.value, "1.0"), "{ops:#?}");
}

#[test]
fn a_change_while_a_screen_moves_out_unmounts_it_at_once() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	change(&mut app, &navigator, Navigator::pop);

	let (_, ops) = push(&mut app, &navigator, "Third");
	assert!(deletes(&ops, second.node), "{ops:#?}");
}

#[test]
fn a_replace_covers_the_top_screen_and_unmounts_it_once_the_new_one_is_in() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");

	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.replace("Third", cx);
	});
	let third = mounted(&ops);
	assert!(animates(&ops, third.value, "0.0"), "{ops:#?}");
	assert!(
		ops.contains(&format!(
			"SetChildren {{ node: NodeId(0), children: [{:?}, {:?}, {:?}] }}",
			first.node, second.node, third.node
		)),
		"{ops:#?}"
	);
	assert!(
		props_of(&ops, second.node).contains(&bind(third.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
	assert!(takes_back(&ops, third), "{ops:#?}");
	assert!(!deletes(&ops, second.node), "{ops:#?}");

	complete(&mut app, &ops);
	let ops = support::ops(&mut app);
	assert!(deletes(&ops, second.node), "{ops:#?}");
	assert!(
		props_of(&ops, first.node).contains(&bind(third.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
}

#[test]
fn a_pop_while_a_replace_moves_the_new_screen_in_unmounts_it_only_once_it_is_out() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	pushed(&mut app, &navigator, "Second");
	let replaced = change(&mut app, &navigator, |navigator, cx| {
		navigator.replace("Third", cx);
	});
	let third = mounted(&replaced);

	let popped = change(&mut app, &navigator, Navigator::pop);
	settle(&mut app, &replaced, |_| Settled::Interrupted(0.5));
	let ops = support::ops(&mut app);
	assert!(!deletes(&ops, third.node), "{ops:#?}");

	complete(&mut app, &popped);
	assert!(deletes(&support::ops(&mut app), third.node));
}

#[test]
fn pop_to_root_unmounts_the_screens_between_at_once_and_moves_the_top_out() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let third = pushed(&mut app, &navigator, "Third");
	let fourth = pushed(&mut app, &navigator, "Fourth");

	let ops = change(&mut app, &navigator, Navigator::pop_to_root);
	assert!(deletes(&ops, second.node), "{ops:#?}");
	assert!(deletes(&ops, third.node), "{ops:#?}");
	assert!(!deletes(&ops, fourth.node), "{ops:#?}");
	assert!(animates(&ops, fourth.value, "1.0"), "{ops:#?}");
	assert!(
		props_of(&ops, first.node).contains(&bind(fourth.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
	assert!(
		props_of(&ops, fourth.node).contains("Reset(BackHandler)"),
		"{ops:#?}"
	);

	complete(&mut app, &ops);
	assert!(deletes(&support::ops(&mut app), fourth.node));
}

#[test]
fn the_routes_of_the_stack_are_listed_from_the_first_up() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let routes = |app: &mut TestApp| {
		app.update(|cx| navigator.read(cx).routes().copied().collect::<Vec<_>>())
	};
	pushed(&mut app, &navigator, "Second");
	pushed(&mut app, &navigator, "Third");
	assert_eq!(routes(&mut app), ["First", "Second", "Third"]);

	change(&mut app, &navigator, |navigator, cx| {
		navigator.replace("Fourth", cx);
	});
	assert_eq!(routes(&mut app), ["First", "Second", "Fourth"]);
	change(&mut app, &navigator, Navigator::pop);
	assert_eq!(routes(&mut app), ["First", "Second"]);
}

#[test]
fn set_stack_keeps_the_screens_of_the_routes_that_both_stacks_start_with_and_shows_the_others_at_once()
 {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let third = pushed(&mut app, &navigator, "Third");

	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.set_stack(vec!["First", "Second", "Fourth", "Fifth"], cx);
	});
	assert!(deletes(&ops, third.node), "{ops:#?}");
	assert!(
		!deletes(&ops, first.node) && !deletes(&ops, second.node),
		"{ops:#?}"
	);
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"{ops:#?}"
	);
	let [fourth, fifth] = all_mounted(&ops)[..] else {
		panic!("set_stack mounts two screens: {ops:#?}");
	};
	for shown in [fourth, fifth] {
		assert!(
			ops.iter().any(|op| op.starts_with(&format!(
				"CreateValue {{ value: {:?}, number: 0.0, ",
				shown.value
			))),
			"{ops:#?}"
		);
	}
	assert!(takes_back(&ops, fifth), "{ops:#?}");
	assert!(
		props_of(&ops, fourth.node).contains(&bind(fifth.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
	assert_eq!(
		app.update(|cx| navigator.read(cx).routes().copied().collect::<Vec<_>>()),
		["First", "Second", "Fourth", "Fifth"]
	);
}

#[test]
fn set_stack_to_the_start_of_the_stack_unmounts_the_screens_over_it_at_once() {
	let mut app = TestApp::new();
	let (navigator, first) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let third = pushed(&mut app, &navigator, "Third");

	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.set_stack(vec!["First"], cx);
	});
	assert!(
		deletes(&ops, second.node) && deletes(&ops, third.node),
		"{ops:#?}"
	);
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"{ops:#?}"
	);
	let props = props_of(&ops, first.node);
	assert!(props.contains("Reset(Hidden)"), "{props}");
	assert!(!props.contains("Set(BackHandler"), "{props}");
}

#[test]
fn a_screen_pushed_for_a_result_returns_what_it_is_popped_with() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let picked = push_for_number(&mut app, &navigator);
	support::ops(&mut app);

	change(&mut app, &navigator, |navigator, cx| {
		navigator.pop_with_result(7_u32, cx);
	});
	assert_eq!(app.block_on(picked), Some(7));
	assert_eq!(
		app.update(|cx| navigator.read(cx).routes().copied().collect::<Vec<_>>()),
		["First"]
	);
}

#[test]
fn a_screen_pushed_for_a_result_returns_none_once_back_or_a_replace_takes_it_off_the_stack() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let picked = push_for_number(&mut app, &navigator);
	let screen = mounted(&support::ops(&mut app));
	app.back(screen.node, false);
	assert_eq!(app.block_on(picked), None);

	let picked = push_for_number(&mut app, &navigator);
	change(&mut app, &navigator, |navigator, cx| {
		navigator.replace("Other", cx);
	});
	assert_eq!(app.block_on(picked), None);
}

#[test]
fn a_pop_with_a_result_of_a_screen_pushed_for_none_only_pops_it() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let second = pushed(&mut app, &navigator, "Second");
	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.pop_with_result("unasked", cx);
	});
	assert!(animates(&ops, second.value, "1.0"), "{ops:#?}");
}

#[test]
#[should_panic(expected = "the top screen was pushed for a result of another type than")]
fn a_pop_with_a_result_of_another_type_than_the_screen_was_pushed_for_panics() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let _picked = push_for_number(&mut app, &navigator);
	change(&mut app, &navigator, |navigator, cx| {
		navigator.pop_with_result("seven", cx);
	});
}

const SLIDE: &str = "Stops([(-1.0, TranslateX(Fraction(-1.0))), (0.0, TranslateX(Fraction(0.0))), \
                     (1.0, TranslateX(Fraction(1.0)))])";

#[test]
fn a_route_s_transition_says_what_its_value_does_to_its_screen_and_how_long_it_moves() {
	let mut app = TestApp::new();
	let (navigator, _) = configured(&mut app, |navigator| {
		navigator.transition(|route| match *route {
			"Slide" => RouteTransition::slide().duration(Duration::from_millis(300)),
			_ => RouteTransition::default(),
		})
	});

	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.push("Slide", cx);
	});
	let slide = all_mounted_with(&ops, SLIDE)[0];
	assert!(!props_of(&ops, slide.node).contains(FADE), "{ops:#?}");
	let moved_in = format!("AnimateValue {{ value: {:?}, ", slide.value);
	assert!(
		ops.iter()
			.any(|op| op.starts_with(&moved_in) && op.contains("duration: 300.0")),
		"{ops:#?}"
	);

	complete(&mut app, &ops);
	support::ops(&mut app);
	let (faded, ops) = push(&mut app, &navigator, "Faded");
	assert!(
		!props_of(&ops, faded.node).contains("TranslateX"),
		"{ops:#?}"
	);
}

#[test]
fn a_route_with_no_transition_is_shown_and_unmounted_at_once() {
	let mut app = TestApp::new();
	let (navigator, first) = configured(&mut app, |navigator| {
		navigator.transition(|route| match *route {
			"Still" => RouteTransition::none(),
			_ => RouteTransition::default(),
		})
	});

	let ops = change(&mut app, &navigator, |navigator, cx| {
		navigator.push("Still", cx);
	});
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"{ops:#?}"
	);
	assert!(
		props_of(&ops, first.node).contains("HiddenAt(0.0)"),
		"the screen is in at once and hides the one under it: {ops:#?}"
	);

	let mut ops = change(&mut app, &navigator, Navigator::pop);
	ops.extend(support::ops(&mut app));
	assert!(
		!ops.iter().any(|op| op.starts_with("AnimateValue")),
		"{ops:#?}"
	);
	assert!(
		ops.contains(&format!(
			"SetChildren {{ node: NodeId(0), children: [{:?}] }}",
			first.node
		)),
		"the popped screen is unmounted at once: {ops:#?}"
	);
}

#[test]
fn a_screen_that_is_not_opaque_leaves_the_ones_under_it_in_sight() {
	let mut app = TestApp::new();
	let (navigator, first) = configured(&mut app, |navigator| {
		navigator.opaque(|route| *route != "Dialog")
	});

	let (dialog, ops) = push(&mut app, &navigator, "Dialog");
	assert!(
		!props_of(&ops, first.node).contains(&bind(dialog.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
	complete(&mut app, &ops);
	support::ops(&mut app);

	let (over, ops) = push(&mut app, &navigator, "Over");
	assert!(
		props_of(&ops, first.node).contains(&bind(over.value, "HiddenAt(0.0)")),
		"an opaque screen hides every screen under it once it is in: {ops:#?}"
	);
	assert!(
		props_of(&ops, dialog.node).contains(&bind(over.value, "HiddenAt(0.0)")),
		"{ops:#?}"
	);
}

#[test]
fn a_back_request_decides_whether_back_pops_the_top_screen() {
	let mut app = TestApp::new();
	let allowed = Rc::new(Cell::new(false));
	let asked = Rc::new(RefCell::new(Vec::new()));
	let (navigator, _) = configured(&mut app, {
		let (allowed, asked) = (Rc::clone(&allowed), Rc::clone(&asked));
		move |navigator| {
			navigator.on_back_request(move |route, _, _| {
				asked.borrow_mut().push(*route);
				allowed.get()
			})
		}
	});
	let (second, ops) = push(&mut app, &navigator, "Second");
	let props = props_of(&ops, second.node);
	assert!(
		props.contains("Set(BackHandler(Some(") && !props.contains("BackValue"),
		"the screen takes back but does not follow the gesture: {props}"
	);
	complete(&mut app, &ops);
	support::ops(&mut app);

	app.back(second.node, true);
	assert!(
		!animates(&support::ops(&mut app), second.value, "1.0"),
		"a refused back leaves the screen"
	);
	assert_eq!(*asked.borrow(), ["Second"]);

	allowed.set(true);
	app.back(second.node, false);
	assert!(animates(&support::ops(&mut app), second.value, "1.0"));
	assert_eq!(*asked.borrow(), ["Second", "Second"]);
}

#[test]
fn the_stack_tells_its_top_and_size_and_pops_until_a_route() {
	let mut app = TestApp::new();
	let (navigator, _) = open(&mut app);
	let stack = |app: &mut TestApp| {
		app.update(|cx| {
			let navigator = navigator.read(cx);
			(*navigator.current(), navigator.len(), navigator.can_pop())
		})
	};
	assert_eq!(stack(&mut app), ("First", 1, false));
	for name in ["Second", "Third", "Fourth"] {
		pushed(&mut app, &navigator, name);
	}
	assert_eq!(stack(&mut app), ("Fourth", 4, true));

	let mut found = None;
	change(&mut app, &navigator, |navigator, cx| {
		found = Some(navigator.pop_until(|route| *route == "Nowhere", cx));
	});
	assert_eq!((found, stack(&mut app)), (Some(false), ("Fourth", 4, true)));

	change(&mut app, &navigator, |navigator, cx| {
		found = Some(navigator.pop_until(|route| route.starts_with('S'), cx));
	});
	assert_eq!((found, stack(&mut app)), (Some(true), ("Second", 2, true)));
}

#[test]
fn a_window_aware_builder_makes_each_view_as_it_is_first_rendered() {
	let mut app = TestApp::new();
	let made = Rc::new(Cell::new(0));
	let (navigator, _) = opened_as(&mut app, {
		let made = Rc::clone(&made);
		move |cx| {
			Navigator::new_with_window(
				"First",
				move |name, _window, cx| {
					made.set(made.get() + 1);
					page(name, cx)
				},
				cx,
			)
		}
	});
	assert_eq!(made.get(), 1);

	pushed(&mut app, &navigator, "Second");
	assert_eq!(made.get(), 2);
}
