//! What an element tells accessibility services reaches the host as the props of its node, and
//! what a service asks of an element, a change of its range, a dismiss or a custom action, reaches
//! the element's own listeners.

mod batches;
mod support;

use std::mem;

use batches::batches;
use gpui::android::{
	Accessibility, AccessibleElement, CollectionInfo, CollectionItemInfo, CustomAction,
	DismissAction, LiveRegion, NodeId, RangeAction, Role, TestApp, Toggled, WindowExt,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Window, WindowOptions, div};

#[test]
fn an_element_sends_what_it_tells_accessibility_services() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.accessibility(|a| {
				a.label("Wi-Fi")
					.role(Role::Switch)
					.checked(Toggled::Mixed)
					.selected(true)
					.expanded(false)
					.disabled(true)
					.range(0.0..=10.0, 4.0)
					.state_description("Some on")
					.live_region(LiveRegion::Polite)
					.pane_title("Network")
					.error("No connection")
					.hidden()
					.selectable_group()
			})
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(StateDescription(\"Some on\")), \
		 Set(SelectableGroup(true)), Set(AccessibilityError(Some(\"No connection\"))), \
		 Set(AccessibilityHidden(true)), Set(AccessibilityLabel(\"Wi-Fi\")), \
		 Set(AccessibilityRole(Some(Switch))), Set(Checked(Some(Mixed))), \
		 Set(Selected(Some(true))), Set(Expanded(Some(false))), Set(Disabled(true)), \
		 Set(ValueRange(Some(ValueRange { min: 0.0, max: 10.0, value: 4.0 }))), \
		 Set(LiveRegion(Polite)), Set(PaneTitle(\"Network\"))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn an_element_sends_how_a_screen_reader_moves_through_it_and_what_collection_it_is_in() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.accessibility(|a| {
				a.role_description("Card")
					.merge_descendants()
					.traversal_before("total")
					.traversal_after("title")
					.collection(CollectionInfo {
						rows: 3,
						columns: 2,
					})
					.collection_item(CollectionItemInfo {
						row: 1,
						row_span: 1,
						column: 0,
						column_span: 2,
						heading: true,
					})
			})
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(RoleDescription(\"Card\")), \
		 Set(MergeDescendants(true)), Set(TraversalBefore(\"total\")), \
		 Set(TraversalAfter(\"title\")), \
		 Set(CollectionInfo(Some(CollectionInfo { rows: 3, columns: 2 }))), \
		 Set(CollectionItemInfo(Some(CollectionItemInfo { row: 1, row_span: 1, column: 0, \
		 column_span: 2, heading: true })))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_change_of_state_sends_only_what_changed_and_a_state_given_up_is_reset() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.accessibility(|a| {
				a.label("Remember me")
					.checked(false)
					.state_description("Forgotten")
					.pane_title("Sign in")
			})
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.accessibility(|a| {
				a.label("Remember me")
					.checked(true)
					.state_description("Remembered")
					.pane_title("Sign in")
					.error("")
					.hidden()
			})
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(StateDescription(\"Remembered\")), \
		 Set(AccessibilityError(Some(\"\"))), Set(AccessibilityHidden(true)), \
		 Set(Checked(Some(True)))] }"
	]]);

	support::show(&mut app, &screen, || div().into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(StateDescription), \
		 Reset(AccessibilityError), Reset(AccessibilityHidden), Reset(AccessibilityLabel), \
		 Reset(Checked), Reset(PaneTitle)] }"
	]]);
}

#[test]
fn accessibility_given_twice_is_built_on_what_was_given_first() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.accessibility(|a| a.label("Next"))
			.accessibility(|a| a.role(Role::Button))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(AccessibilityLabel(\"Next\")), \
		 Set(AccessibilityRole(Some(Button)))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_test_finds_a_node_by_its_tag_until_the_node_loses_it_or_goes() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.child(div().test_tag("add-one").accessibility(|a| a.label("Add")))
			.child(div().test_tag("reset"))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(TestTag(\"add-one\")), \
		 Set(AccessibilityLabel(\"Add\"))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(TestTag(\"reset\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
	assert_eq!(app.find_tag("add-one"), Some(NodeId(1)));
	assert_eq!(app.find_tag("reset"), Some(NodeId(2)));
	assert_eq!(app.find_tag("Add"), None);

	support::show(&mut app, &screen, || {
		div()
			.child(div().accessibility(|a| a.label("Add")))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(TestTag)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"Delete { node: NodeId(2) }",
	]]);
	assert_eq!(app.find_tag("add-one"), None);
	assert_eq!(app.find_tag("reset"), None);
}

#[test]
#[should_panic(expected = "more than one has \"row\"")]
fn a_tag_that_two_nodes_have_finds_neither() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.child(div().test_tag("row"))
			.child(div().test_tag("row"))
			.into_any_element()
	});
	let _ = app.find_tag("row");
}

#[test]
fn a_value_outside_the_range_is_told_as_the_end_it_is_past() {
	let above = Accessibility::default().range(0.0..=1.0, 1.5);
	let below = Accessibility::default().range(0.0..=1.0, -0.5);
	let either = Accessibility::default().range(0.0..=1.0, 1.0);
	assert_eq!(above, either);
	assert_ne!(below, either);
	assert_eq!(below, Accessibility::default().range(0.0..=1.0, 0.0));
}

#[test]
#[should_panic(expected = "invalid accessibility range")]
fn a_range_that_ends_before_it_starts_is_a_bug() {
	let _ = Accessibility::default().range(1.0..=0.0, 0.5);
}

#[test]
#[should_panic(expected = "invalid accessibility range")]
fn a_value_that_is_not_a_number_is_a_bug() {
	let _ = Accessibility::default().range(0.0..=1.0, f32::NAN);
}

/// A volume slider in node 1, whose level a service sets and moves a quarter at a time.
struct Volume {
	level: f32,
}

impl Render for Volume {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let adjust = cx.listener(|volume: &mut Self, action: &RangeAction, _, cx| {
			volume.level = match *action {
				RangeAction::Set(level) => level,
				RangeAction::Increment => (volume.level + 0.25).min(1.),
				RangeAction::Decrement => (volume.level - 0.25).max(0.),
				_ => panic!("the test knows every range action"),
			};
			cx.notify();
		});
		let level = self.level;
		div().child(
			div()
				.accessibility(|a| a.role(Role::Slider).range(0.0..=1.0, level))
				.on_range_action(adjust),
		)
	}
}

#[test]
fn a_range_action_runs_the_listener_and_the_value_it_renders_is_sent() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Volume { level: 0.5 })
		})
		.expect("the app has no window yet");
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(AccessibilityRole(Some(Slider))), \
		 Set(ValueRange(Some(ValueRange { min: 0.0, max: 1.0, value: 0.5 }))), \
		 Set(Adjustable(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.range_action(NodeId(1), RangeAction::Set(0.125));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(ValueRange(Some(ValueRange { min: 0.0, max: \
		 1.0, value: 0.125 })))] }"
	]]);

	app.range_action(NodeId(1), RangeAction::Increment);
	app.range_action(NodeId(1), RangeAction::Increment);
	app.range_action(NodeId(1), RangeAction::Decrement);
	assert_eq!(
		batches(&mut app).concat().last().map(String::as_str),
		Some(
			"SetProps { node: NodeId(1), props: [Set(ValueRange(Some(ValueRange { min: 0.0, max: \
			 1.0, value: 0.375 })))] }"
		)
	);
}

/// Renders whatever `build` returns and keeps what its listeners log.
struct Adjusted {
	build: fn(&mut Context<Adjusted>) -> AnyElement,
	log: Vec<&'static str>,
}

impl Render for Adjusted {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A listener that logs `name`.
fn log<E: 'static>(
	name: &'static str, cx: &Context<Adjusted>,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	cx.listener(move |adjusted, _, _, _| adjusted.log.push(name))
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Adjusted>) -> AnyElement) -> Entity<Adjusted> {
	let adjusted = app.update(|cx| {
		let adjusted = cx.new(|_| Adjusted {
			build,
			log: Vec::new(),
		});
		let root = adjusted.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		adjusted
	});
	app.take_batches();
	adjusted
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, adjusted: &Entity<Adjusted>) -> Vec<&'static str> {
	app.update(|cx| adjusted.update(cx, |adjusted, _| mem::take(&mut adjusted.log)))
}

/// A slider in node 1 with two listeners, inside an element that has one of its own.
fn nested(cx: &mut Context<Adjusted>) -> AnyElement {
	let slider = div()
		.accessibility(|a| a.range(0.0..=1.0, 0.0))
		.on_range_action(log("first", cx))
		.on_range_action(log("second", cx));
	div()
		.on_range_action(log("outer", cx))
		.child(slider)
		.into_any_element()
}

#[test]
fn a_range_action_reaches_the_elements_own_listeners_from_the_first_added() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, nested);
	app.range_action(NodeId(1), RangeAction::Increment);
	assert_eq!(logged(&mut app, &adjusted), ["first", "second"]);
}

#[test]
fn a_listener_that_stops_the_propagation_is_the_last_to_run() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, |cx| {
		let stop = cx.listener(|adjusted: &mut Adjusted, _: &RangeAction, _, cx| {
			adjusted.log.push("stop");
			cx.stop_propagation();
		});
		div()
			.on_range_action(stop)
			.on_range_action(log("after", cx))
			.into_any_element()
	});
	app.range_action(NodeId(0), RangeAction::Set(0.5));
	assert_eq!(logged(&mut app, &adjusted), ["stop"]);
}

#[test]
fn a_range_action_after_one_that_stopped_its_propagation_reaches_every_listener() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, |cx| {
		let stop = cx.listener(|adjusted: &mut Adjusted, _: &RangeAction, _, cx| {
			adjusted.log.push("stop");
			cx.stop_propagation();
		});
		let slider = div()
			.on_range_action(log("first", cx))
			.on_range_action(log("second", cx));
		div()
			.child(div().on_range_action(stop))
			.child(slider)
			.into_any_element()
	});
	app.range_action(NodeId(1), RangeAction::Increment);
	app.range_action(NodeId(2), RangeAction::Increment);
	assert_eq!(logged(&mut app, &adjusted), ["stop", "first", "second"]);
}

#[test]
fn a_range_action_on_a_view_that_an_outstanding_batch_deletes_still_reaches_its_listeners() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, nested);
	app.hold_acknowledgements();
	app.update(|cx| {
		adjusted.update(cx, |adjusted, cx| {
			adjusted.build = |_| div().into_any_element();
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(Adjustable)] }",
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);

	app.range_action(NodeId(1), RangeAction::Decrement);
	assert_eq!(logged(&mut app, &adjusted), ["first", "second"]);
}

#[test]
#[should_panic(expected = "a node that was not adjustable")]
fn a_range_action_on_a_view_with_no_listener_for_one_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, |cx| {
		div()
			.id("button")
			.accessibility(|a| a.range(0.0..=1.0, 0.0))
			.on_click(cx.listener(|_, _, _, _| {}))
			.into_any_element()
	});
	app.range_action(NodeId(0), RangeAction::Increment);
}

/// A snackbar in node 1, which a service can dismiss until it is dismissed.
struct Snackbar {
	dismissed: bool,
}

impl Render for Snackbar {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let dismiss = cx.listener(|snackbar: &mut Self, _: &DismissAction, _, cx| {
			snackbar.dismissed = true;
			cx.notify();
		});
		div().child(
			div()
				.accessibility(|a| a.label("Saved"))
				.when(!self.dismissed, |snackbar| {
					snackbar.on_dismiss_action(dismiss)
				}),
		)
	}
}

#[test]
fn an_element_with_a_dismiss_listener_is_dismissable_and_a_dismiss_runs_it() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Snackbar { dismissed: false })
		})
		.expect("the app has no window yet");
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(AccessibilityLabel(\"Saved\")), \
		 Set(Dismissable(true))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.dismiss_action(NodeId(1));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Dismissable)] }"
	]]);
}

#[test]
fn a_dismiss_reaches_the_elements_own_listeners_until_one_stops_its_propagation() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, |cx| {
		let stop = cx.listener(|adjusted: &mut Adjusted, _: &DismissAction, _, cx| {
			adjusted.log.push("stop");
			cx.stop_propagation();
		});
		let sheet = div()
			.on_dismiss_action(log("first", cx))
			.on_dismiss_action(stop)
			.on_dismiss_action(log("after", cx));
		div()
			.on_dismiss_action(log("outer", cx))
			.child(sheet)
			.into_any_element()
	});
	app.dismiss_action(NodeId(1));
	assert_eq!(logged(&mut app, &adjusted), ["first", "stop"]);
}

#[test]
fn a_dismiss_after_one_that_stopped_its_propagation_reaches_every_listener() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, |cx| {
		let stop = cx.listener(|adjusted: &mut Adjusted, _: &DismissAction, _, cx| {
			adjusted.log.push("stop");
			cx.stop_propagation();
		});
		let sheet = div()
			.on_dismiss_action(log("first", cx))
			.on_dismiss_action(log("second", cx));
		div()
			.child(div().on_dismiss_action(stop))
			.child(sheet)
			.into_any_element()
	});
	app.dismiss_action(NodeId(1));
	app.dismiss_action(NodeId(2));
	assert_eq!(logged(&mut app, &adjusted), ["stop", "first", "second"]);
}

#[test]
fn a_dismiss_of_a_view_that_an_outstanding_batch_deletes_still_reaches_its_listeners() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, |cx| {
		div()
			.child(div().on_dismiss_action(log("sheet", cx)))
			.into_any_element()
	});
	app.hold_acknowledgements();
	app.update(|cx| {
		adjusted.update(cx, |adjusted, cx| {
			adjusted.build = |_| div().into_any_element();
			cx.notify();
		});
	});
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
	]]);

	app.dismiss_action(NodeId(1));
	assert_eq!(logged(&mut app, &adjusted), ["sheet"]);
}

/// A row in node 1 that offers to archive it and to delete it, and logs which a service asks for.
fn row(cx: &mut Context<Adjusted>) -> AnyElement {
	let act = cx.listener(|adjusted: &mut Adjusted, action: &CustomAction, _, _| {
		adjusted
			.log
			.push(match (action.index, action.label.as_ref()) {
				(0, "Archive") => "archive",
				(1, "Delete") => "delete",
				_ => "unknown",
			});
	});
	div()
		.on_custom_action(log("outer", cx))
		.child(
			div()
				.accessibility(|a| a.custom_actions(["Archive", "Delete"]))
				.on_custom_action(act),
		)
		.into_any_element()
}

#[test]
fn a_custom_action_reaches_the_elements_own_listeners_with_its_place_and_label() {
	let mut app = TestApp::new();
	let adjusted = open(&mut app, row);
	app.custom_action(NodeId(1), "Delete");
	app.custom_action(NodeId(1), "Archive");
	assert_eq!(logged(&mut app, &adjusted), ["delete", "archive"]);
}

#[test]
fn an_element_offers_its_custom_actions_only_while_it_has_a_listener_for_them() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.accessibility(|a| a.custom_actions(["Archive", "Delete"]))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetRoot { node: NodeId(0) }",
	]]);

	support::show(&mut app, &screen, || {
		div()
			.accessibility(|a| a.custom_actions(["Archive", "Delete"]))
			.on_custom_action(|_, _, _| {})
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Set(CustomActions(\"Archive\\u{1f}Delete\"))] }"
	]]);
}

#[test]
#[should_panic(expected = "a custom action's label \"Arch\\u{1f}ive\" is empty or holds U+001F")]
fn a_custom_action_label_that_holds_the_separator_is_a_bug() {
	let _ = Accessibility::default().custom_actions(["Arch\u{1f}ive"]);
}

#[test]
fn an_announcement_is_sent_in_order_with_the_next_batch() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		div()
			.id("save")
			.on_click(|_, window, _| {
				window.announce_for_accessibility("Saved");
				window.announce_for_accessibility("Synced");
			})
			.into_any_element()
	});
	app.take_batches();

	app.click(NodeId(0));
	assert_eq!(batches(&mut app), [[
		"Announce { node: NodeId(0), text: \"Saved\" }",
		"Announce { node: NodeId(0), text: \"Synced\" }",
	]]);
}

#[test]
#[should_panic(expected = "a node that was not dismissable")]
fn a_dismiss_of_a_view_with_no_listener_for_one_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, |cx| {
		div()
			.accessibility(|a| a.range(0.0..=1.0, 0.0))
			.on_range_action(log("range", cx))
			.into_any_element()
	});
	app.dismiss_action(NodeId(0));
}
