//! A tooltip is shown in an overlay above its box while its state is visible: a long press of a
//! button in the box, or of the box, which is clickable only where a click on it does something,
//! and a mouse's hover show it, and one that is not persistent hides itself after a while or as a
//! touch that it leaves to what is under it goes down outside it, or is shown while a button in its
//! box has keyboard focus. A persistent one takes all input until a tap outside it or back
//! dismisses it. Escape dismisses a tooltip while focus is in its box. Only one tooltip is shown at
//! a time.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{NodeId, TestApp};
use gpui::prelude::*;
use gpui::{Context, Entity, div};
use gpui_android_components::{PlainTooltip, RichTooltip, TooltipBox, TooltipState};
use gpui_android_wire::{LongPress, Prop};

use crate::support;

const WITHIN_DURATION: Duration = Duration::from_millis(1000);
const PAST_DURATION: Duration = Duration::from_millis(1800);
const LONGER_DURATION: Duration = Duration::from_millis(2500);
const PAST_LONGER_DURATION: Duration = Duration::from_millis(2800);

struct Tooltips {
	app: TestApp,
	opened: Vec<String>,
	plain: Entity<TooltipState>,
	rich: Entity<TooltipState>,
}

impl Tooltips {
	const ADD: NodeId = NodeId(3);
	const PLAIN_BOX: NodeId = NodeId(2);
	const SEARCH: NodeId = NodeId(5);

	fn open() -> Self {
		let mut app = TestApp::new();
		let (plain, rich) = app.update(|cx| {
			(
				cx.new(|_| TooltipState::new(false)),
				cx.new(|_| TooltipState::new(true)),
			)
		});
		let (shown_plain, shown_rich) = (plain.clone(), rich.clone());
		support::open(&mut app, move || {
			div()
				.child(
					TooltipBox::new(&shown_plain, PlainTooltip::new().child("Add a note"))
						.child(div().id("add").on_click(|_, _, _| {}).child("Add")),
				)
				.child(
					TooltipBox::new(
						&shown_rich,
						RichTooltip::new().title("Search").child("Find notes"),
					)
					.child(div().id("search").on_click(|_, _, _| {}).child("Search")),
				)
				.into_any_element()
		});
		let opened = support::ops(&mut app);
		Self {
			app,
			opened,
			plain,
			rich,
		}
	}

	fn visible(&mut self, state: &Entity<TooltipState>) -> bool {
		self.app.update(|cx| state.read(cx).is_visible())
	}

	fn update(
		&mut self, state: &Entity<TooltipState>,
		update: impl FnOnce(&mut TooltipState, &mut Context<TooltipState>),
	) {
		self.app.update(|cx| state.update(cx, update));
	}

	fn wait(&mut self, duration: Duration) {
		let timer = self
			.app
			.update(|cx| cx.background_executor().timer(duration));
		self.app.block_on(timer);
	}
}

fn overlay(ops: &[String]) -> (NodeId, &str) {
	let created = ops
		.iter()
		.find_map(|op| {
			op.strip_prefix("Create { node: NodeId(")?
				.strip_suffix("), kind: Overlay }")
		})
		.unwrap_or_else(|| panic!("no overlay is created in {ops:#?}"));
	let props = ops
		.iter()
		.find(|op| op.starts_with(&format!("SetProps {{ node: NodeId({created}),")))
		.expect("the overlay is set props");
	(NodeId(created.parse().expect("a node is a number")), props)
}

#[test]
fn a_box_centers_its_anchor_and_takes_the_long_presses_of_a_button_in_it_as_show_tooltip() {
	let tooltips = Tooltips::open();
	assert!(
		tooltips.opened.contains(
			&"SetProps { node: NodeId(2), props: [Set(Display(Flex)), \
			  Set(AlignItems(Some(Center))), Set(JustifyContent(Some(Center))), \
			  Set(Focusable(true)), Set(LongPressable(Own)), Set(TabStop(false)), \
			  Set(ReportsHover(true)), Set(LongPressLabel(\"Show tooltip\"))] }"
				.to_owned()
		),
		"{:#?}",
		tooltips.opened
	);
	assert!(
		tooltips.opened.contains(
			&"SetProps { node: NodeId(3), props: [Set(Clickable(true)), Set(LongPressable(Around)), \
			  Set(LongPressLabel(\"Show tooltip\"))] }"
				.to_owned()
		),
		"{:#?}",
		tooltips.opened
	);
}

#[test]
fn a_box_with_no_button_is_clickable_only_in_an_element_that_takes_clicks() {
	let mut app = TestApp::new();
	let state = app.update(|cx| cx.new(|_| TooltipState::new(false)));
	let clicks = Rc::new(Cell::new(0));
	let (shown, clicked) = (state.clone(), Rc::clone(&clicks));
	support::open(&mut app, move || {
		let title = || TooltipBox::new(&shown, PlainTooltip::new().child("Live")).child("Stream");
		let clicked = Rc::clone(&clicked);
		div()
			.child(title())
			.child(
				div()
					.id("card")
					.on_click(move |_, _, _| clicked.set(clicked.get() + 1))
					.child(title()),
			)
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let mut boxes: Vec<(NodeId, bool)> = support::props(&bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::LongPressable(LongPress::Own)))
		.map(|(node, props)| (node, props.contains(&Prop::Clickable(true))))
		.collect();
	// The box alone is made first.
	boxes.sort();
	let [(alone, false), (in_card, true)] = boxes[..] else {
		panic!("a box alone is not clickable and one in the card is: {boxes:?}");
	};

	app.click(in_card);
	assert_eq!(clicks.get(), 1, "a click on the box goes on to the card");
	app.long_press(alone, 10., 10.);
	app.update(|cx| assert!(state.read(cx).is_visible()));
}

#[test]
fn a_long_press_shows_a_plain_tooltip_above_its_box_as_a_pane_read_at_once_that_hides_itself() {
	let mut tooltips = Tooltips::open();
	let plain = tooltips.plain.clone();
	tooltips.app.long_press(Tooltips::ADD, 10., 10.);
	assert!(tooltips.visible(&plain));
	let ops = support::ops(&mut tooltips.app);
	let (layer, props) = overlay(&ops);
	assert!(
		props.contains("Set(AnchorSide(Some(Top))), Set(AnchorAlign(Center))"),
		"{props}"
	);
	assert!(!props.contains("OverlayModal"), "{props}");
	assert!(
		ops.contains(&format!(
			"SetChildren {{ node: NodeId(2), children: [NodeId(3), {layer:?}] }}"
		)),
		"{ops:#?}"
	);
	assert!(
		ops.iter().any(|op| op.ends_with(
			"Set(PaddingTop(Dp(4.0))), Set(PaddingBottom(Dp(4.0))), Set(LiveRegion(Assertive)), \
			 Set(PaneTitle(\"Tooltip\"))] }"
		)),
		"{ops:#?}"
	);

	tooltips.wait(WITHIN_DURATION);
	assert!(tooltips.visible(&plain));
	tooltips.wait(PAST_DURATION.saturating_sub(WITHIN_DURATION));
	assert!(!tooltips.visible(&plain));
	assert!(
		support::ops(&mut tooltips.app).contains(&format!("Delete {{ node: {layer:?} }}")),
		"the tooltip is still shown"
	);
}

#[test]
fn a_touch_outside_a_tooltip_that_is_not_persistent_dismisses_it_without_taking_the_touch() {
	let mut tooltips = Tooltips::open();
	let plain = tooltips.plain.clone();
	tooltips.app.long_press(Tooltips::ADD, 10., 10.);
	let ops = support::ops(&mut tooltips.app);
	let (layer, props) = overlay(&ops);
	assert!(!props.contains("OverlayModal"), "{props}");
	tooltips.app.click_outside(layer);
	assert!(!tooltips.visible(&plain));
}

#[test]
fn a_tooltip_that_is_not_persistent_hides_itself_after_the_duration_it_is_given() {
	let mut app = TestApp::new();
	let state = app.update(|cx| cx.new(|_| TooltipState::new(false).duration(LONGER_DURATION)));
	app.update(|cx| state.update(cx, TooltipState::show));
	let visible_after = |app: &mut TestApp, duration: Duration| {
		let timer = app.update(|cx| cx.background_executor().timer(duration));
		app.block_on(timer);
		app.update(|cx| state.read(cx).is_visible())
	};

	assert!(
		visible_after(&mut app, PAST_DURATION),
		"the tooltip hid itself after the default duration"
	);
	assert!(!visible_after(
		&mut app,
		PAST_LONGER_DURATION.saturating_sub(PAST_DURATION)
	));
}

#[test]
fn a_mouse_that_hovers_over_a_box_shows_its_tooltip_until_it_leaves() {
	let mut tooltips = Tooltips::open();
	let plain = tooltips.plain.clone();
	tooltips.app.hover(Tooltips::PLAIN_BOX, true);
	assert!(tooltips.visible(&plain));
	tooltips.wait(PAST_DURATION);
	assert!(tooltips.visible(&plain));
	tooltips.app.hover(Tooltips::PLAIN_BOX, false);
	assert!(!tooltips.visible(&plain));
}

#[test]
fn a_persistent_tooltip_takes_all_input_until_a_tap_outside_it_or_back_dismisses_it() {
	let mut tooltips = Tooltips::open();
	let rich = tooltips.rich.clone();
	tooltips.update(&rich, TooltipState::show);
	tooltips.app.run_until_parked();
	let ops = support::ops(&mut tooltips.app);
	let (layer, props) = overlay(&ops);
	assert!(props.contains("Set(OverlayModal(true))"), "{props}");
	tooltips.wait(PAST_DURATION);
	assert!(tooltips.visible(&rich));
	tooltips.app.click_outside(layer);
	assert!(!tooltips.visible(&rich));

	tooltips.update(&rich, TooltipState::show);
	tooltips.app.run_until_parked();
	let (layer, _) = overlay(&support::ops(&mut tooltips.app));
	tooltips.app.back(layer, false);
	assert!(!tooltips.visible(&rich));
}

#[test]
fn showing_a_tooltip_hides_the_one_that_was_shown() {
	let mut tooltips = Tooltips::open();
	let (plain, rich) = (tooltips.plain.clone(), tooltips.rich.clone());
	tooltips.app.long_press(Tooltips::ADD, 10., 10.);
	tooltips.update(&rich, TooltipState::show);
	assert!(!tooltips.visible(&plain));
	assert!(tooltips.visible(&rich));
	tooltips.update(&plain, TooltipState::show);
	assert!(tooltips.visible(&plain));
	assert!(!tooltips.visible(&rich));
}

#[test]
fn keyboard_focus_in_a_box_shows_its_tooltip_until_focus_leaves_or_escape_dismisses_it() {
	let mut tooltips = Tooltips::open();
	let plain = tooltips.plain.clone();
	tooltips.app.focus_changed(Some(Tooltips::ADD));
	assert!(tooltips.visible(&plain));
	tooltips.wait(PAST_DURATION);
	assert!(
		tooltips.visible(&plain),
		"the tooltip hid itself while focus stayed"
	);
	tooltips.app.focus_changed(Some(Tooltips::SEARCH));
	assert!(!tooltips.visible(&plain));

	tooltips.app.focus_changed(Some(Tooltips::ADD));
	tooltips.app.run_until_parked();
	tooltips.app.take_key_answers();
	let escape = tooltips.app.key_down("escape");
	assert!(!tooltips.visible(&plain));
	assert_eq!(tooltips.app.take_key_answers(), [(escape, true)]);
	tooltips.app.run_until_parked();
	let escape = tooltips.app.key_down("escape");
	assert_eq!(
		tooltips.app.take_key_answers(),
		[(escape, false)],
		"Escape goes back to Android while no tooltip is shown"
	);
}

#[test]
fn keyboard_focus_does_not_show_a_persistent_tooltip_whose_overlay_would_take_it() {
	let mut tooltips = Tooltips::open();
	let rich = tooltips.rich.clone();
	tooltips.app.focus_changed(Some(Tooltips::SEARCH));
	assert!(!tooltips.visible(&rich));
}
