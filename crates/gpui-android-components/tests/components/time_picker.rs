//! A time picker shows the hour and the minute of its state in boxes that pick which of them its
//! dial picks, the AM and PM buttons on the 12-hour clock, and a dial whose taps and drags pick the
//! number under the finger, with the hand following, and which moves on to the minutes once an
//! hour is picked. A time input takes the hour and the minute typed into its fields, which keep to
//! two digits, tells of a number that the clock does not have, and moves on to the minute once an
//! hour is typed. Both tell accessibility services what each part picks, in the user's language,
//! and keep the time from left to right in a window laid out from right to left.

use std::f32::consts::PI;
use std::time::Duration;

use gpui::android::{
	AttachmentId, BatchSeq, ClickSource, DragEnded, Environment, HostEvent, LayoutDirection,
	NodeId, Role, Settled, TestApp,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Modifiers};
use gpui_android_components::{TimeInput, TimePicker, TimePickerSelectionMode, TimePickerState};
use gpui_android_wire::{
	Batch, FlexDirection, Length, LiveRegion, Op, Prop, PropChange, Toggled, ValueId,
};

use crate::support::{self, spring};

const DEFAULT_SPATIAL: gpui_android_wire::Timing = spring(380., 0.8);

struct Shown {
	app: TestApp,
	state: Entity<TimePickerState>,
	sent: Vec<Vec<u8>>,
	seen: usize,
}

impl Shown {
	fn open(
		state: TimePickerState, environment: Environment,
		build: fn(&Entity<TimePickerState>) -> AnyElement,
	) -> Self {
		let mut app = TestApp::new();
		app.environment_changed(environment);
		let state = app.update(|cx| cx.new(|_| state));
		let shown = state.clone();
		support::open(&mut app, move || build(&shown));
		let mut shown = Self {
			app,
			state,
			sent: Vec::new(),
			seen: 0,
		};
		shown.sync();
		shown
	}

	fn picker(state: TimePickerState) -> Self {
		Self::picker_in(state, Environment::default())
	}

	fn picker_in(state: TimePickerState, environment: Environment) -> Self {
		Self::open(state, environment, |state| {
			TimePicker::new("picker", state).into_any_element()
		})
	}

	fn input(state: TimePickerState) -> Self {
		Self::input_in(state, Environment::default())
	}

	fn input_in(state: TimePickerState, environment: Environment) -> Self {
		Self::open(state, environment, |state| {
			TimeInput::new("input", state).into_any_element()
		})
	}

	fn sync(&mut self) {
		self.sent.extend(self.app.take_batches());
	}

	fn take(&mut self) -> &[Vec<u8>] {
		self.sync();
		let seen = self.seen;
		self.seen = self.sent.len();
		&self.sent[seen..]
	}

	fn ops(&mut self) -> Vec<String> {
		let ops = |bytes: &Vec<u8>| -> Vec<String> {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			batch.ops().map(|op| format!("{op:?}")).collect()
		};
		self.take().iter().flat_map(ops).collect()
	}

	fn state(&mut self) -> TimePickerState {
		let state = &self.state;
		self.app.update(|cx| state.read(cx).clone())
	}

	fn update(&mut self, f: impl FnOnce(&mut TimePickerState, &mut Context<TimePickerState>)) {
		let state = &self.state;
		self.app.update(|cx| state.update(cx, f));
	}

	fn click(&mut self, node: NodeId, source: ClickSource) {
		self.sync();
		let applied = u32::try_from(self.sent.len()).expect("a test sends few batches");
		self.app.send(HostEvent::Click {
			attachment: AttachmentId(1),
			seq: BatchSeq(applied),
			node,
			source,
			x: 0.,
			y: 0.,
			modifiers: Modifiers::none(),
			click_count: 1,
		});
	}

	fn wait(&mut self, duration: Duration) {
		let executor = self.app.update(|cx| cx.background_executor().clone());
		self.app
			.block_on(async move { executor.timer(duration).await });
	}

	fn labelled(&mut self, label: &str) -> NodeId {
		self.sync();
		let mut labelled = None;
		self.each_change(|node, change| {
			if change == PropChange::Set(Prop::AccessibilityLabel(label)) {
				labelled = Some(node);
			}
		});
		labelled.unwrap_or_else(|| panic!("nothing is labelled {label:?}"))
	}

	fn showing(&mut self, text: &str) -> Vec<NodeId> {
		self.sync();
		let mut showing = Vec::new();
		self.each_change(|node, change| {
			if change == PropChange::Set(Prop::Text(text)) && !showing.contains(&node) {
				showing.push(node);
			}
		});
		showing
	}

	fn has(&mut self, node: NodeId, prop: Prop<'_>) -> bool {
		self.sync();
		let mut current = None;
		self.each_change(|changed, change| match change {
			PropChange::Set(set) if changed == node && set.id() == prop.id() => {
				current = Some(set == prop);
			}
			PropChange::Reset(reset) if changed == node && reset == prop.id() => current = None,
			_ => {}
		});
		current == Some(true)
	}

	fn having(&mut self, prop: Prop<'_>) -> Vec<NodeId> {
		self.sync();
		let mut nodes = Vec::new();
		self.each_change(|node, change| {
			if change == PropChange::Set(prop) && !nodes.contains(&node) {
				nodes.push(node);
			}
		});
		nodes.retain(|&node| self.has(node, prop));
		nodes
	}

	fn each_change(&self, mut each: impl FnMut(NodeId, PropChange<'_>)) {
		for bytes in &self.sent {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				if let Op::SetProps { node, props } = op {
					for change in props {
						each(node, change);
					}
				}
			}
		}
	}
}

#[derive(Debug, Clone, Copy)]
struct Dial {
	x: ValueId,
	y: ValueId,
	press: ValueId,
	hand: ValueId,
}

impl Dial {
	fn of(shown: &Shown) -> Self {
		let (mut x, mut y, mut press, mut hand) = (None, None, None, None);
		shown.each_change(|_, change| match change {
			PropChange::Set(Prop::Drag(Some(drag))) => {
				x = Some(drag.value);
				press = drag.presses.iter().next();
			}
			PropChange::Set(Prop::DragAcross(Some(drag))) => y = Some(drag.value),
			PropChange::Bind(binding) => hand = Some(binding.value),
			_ => {}
		});
		Self {
			x: x.expect("the dial declares a drag across it"),
			y: y.expect("the dial declares a drag down it"),
			press: press.expect("the drag across the dial presses a value"),
			hand: hand.expect("the hand is bound to a value"),
		}
	}

	fn tap(self, shown: &mut Shown, angle: f32, distance: f32) {
		let [x, y] = at(angle, distance);
		for (value, number) in [(self.x, x), (self.y, y)] {
			shown
				.app
				.drag_ended(value, DragEnded::Settled { snap: None, number });
		}
	}

	fn drag(self, shown: &mut Shown, path: &[(f32, f32)]) {
		let [x, y] = at(path[0].0, path[0].1);
		shown.app.value_changed(self.x, x);
		shown.app.value_changed(self.y, y);
		shown.app.value_changed(self.press, 1.);
		let mut last = [x, y];
		for &(angle, distance) in &path[1..] {
			last = at(angle, distance);
			shown.app.value_changed(self.x, last[0]);
			shown.app.value_changed(self.y, last[1]);
		}
		shown.app.value_changed(self.press, 0.);
		for (value, number) in [(self.x, last[0]), (self.y, last[1])] {
			shown
				.app
				.drag_ended(value, DragEnded::Settled { snap: None, number });
		}
	}

	fn turns(self, shown: &mut Shown) -> Vec<(f32, bool)> {
		let mut turns = Vec::new();
		for bytes in shown.take() {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				match op {
					Op::SetValue { value, number } if value == self.hand => {
						turns.push((number.round(), false));
					}
					Op::AnimateValue {
						value,
						target,
						timing,
						..
					} if value == self.hand => {
						assert_eq!(
							timing, DEFAULT_SPATIAL,
							"the hand turns with default_spatial"
						);
						turns.push((target.round(), true));
					}
					_ => {}
				}
			}
		}
		turns
	}

	fn settle(self, shown: &mut Shown) {
		shown.sync();
		let last = shown
			.sent
			.iter()
			.flat_map(|bytes| support::animations(bytes))
			.rfind(|(value, ..)| *value == self.hand)
			.expect("the hand was sent to turn");
		let (value, token, target, _) = last;
		shown
			.app
			.value_settled(value, token, Settled::Completed(target));
	}
}

fn at(angle: f32, distance: f32) -> [f32; 2] {
	let (sin, cos) = (angle * PI / 180.).sin_cos();
	[
		(128. + distance * sin) / 256.,
		(128. - distance * cos) / 256.,
	]
}

const SWITCH: Duration = Duration::from_millis(300);

fn touch_exploration() -> Environment {
	let mut environment = Environment::default();
	environment.touch_exploration_enabled = true;
	environment
}

fn right_to_left() -> Environment {
	let mut environment = Environment::default();
	environment.layout_direction = LayoutDirection::RightToLeft;
	environment
}

#[test]
fn a_time_picker_tells_accessibility_services_what_its_boxes_buttons_and_numbers_pick() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let hour = picker.labelled("Select hour, 2 o'clock");
	let minute = picker.labelled("Select minutes, 30 minutes");
	for (node, selected) in [(hour, true), (minute, false)] {
		assert!(picker.has(node, Prop::AccessibilityRole(Some(Role::RadioButton))));
		assert!(picker.has(node, Prop::Selected(Some(selected))));
	}
	let toggle = picker.labelled("Select AM or PM");
	assert!(picker.has(toggle, Prop::SelectableGroup(true)));
	let periods = picker.having(Prop::AccessibilityRole(Some(Role::Checkbox)));
	let [am, pm] = periods[..] else {
		panic!("the AM and PM buttons are checkboxes: {periods:?}");
	};
	assert!(picker.has(am, Prop::Checked(Some(Toggled::False))), "AM");
	assert!(picker.has(pm, Prop::Checked(Some(Toggled::True))), "PM");

	for hour in 1..=12 {
		let number = picker.labelled(&format!("{hour} o'clock"));
		assert!(
			picker.has(number, Prop::Selected(Some(hour == 2))),
			"{hour} is picked only if it is the hour"
		);
	}
	assert_eq!(
		picker.having(Prop::SelectableGroup(true)).len(),
		2,
		"the numbers are a group to pick from, as AM and PM are"
	);

	picker.click(minute, ClickSource::Touch);
	assert_eq!(picker.state().selection(), TimePickerSelectionMode::Minute);
	assert!(picker.has(minute, Prop::Selected(Some(true))));
	assert!(picker.has(hour, Prop::Selected(Some(false))));
	for minute in (0..60).step_by(5) {
		let number = picker.labelled(&format!("{minute} minutes"));
		assert!(picker.has(number, Prop::Selected(Some(minute == 30))));
	}
}

#[test]
fn a_tap_on_the_dial_picks_the_nearest_hour_and_the_minutes_once_the_hand_is_there() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let dial = Dial::of(&picker);
	dial.tap(&mut picker, 125., 90.);
	assert_eq!(picker.state().hour(), 16, "4 PM, the hour nearest the tap");
	assert_eq!(dial.turns(&mut picker), [(120., true)]);

	picker.wait(SWITCH);
	assert_eq!(
		picker.state().selection(),
		TimePickerSelectionMode::Hour,
		"the dial waits for the hand"
	);
	dial.settle(&mut picker);
	picker.wait(SWITCH);
	assert_eq!(picker.state().selection(), TimePickerSelectionMode::Minute);
	assert_eq!(
		dial.turns(&mut picker),
		[(180., true)],
		"the hand turns to the minute"
	);

	dial.tap(&mut picker, 268., 100.);
	assert_eq!(
		picker.state().minute(),
		45,
		"a tap picks the nearest of the minutes in fives"
	);
	assert_eq!(dial.turns(&mut picker), [(270., true)]);
	dial.settle(&mut picker);
	picker.wait(SWITCH);
	assert_eq!(picker.state().selection(), TimePickerSelectionMode::Minute);
}

#[test]
fn a_drag_turns_the_hand_with_the_finger_and_picks_the_minutes_when_it_ends() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let dial = Dial::of(&picker);
	dial.drag(&mut picker, &[(330., 100.), (30., 100.)]);
	let state = picker.state();
	assert_eq!(
		(state.hour(), state.selection()),
		(13, TimePickerSelectionMode::Minute)
	);
	let mut turns = dial.turns(&mut picker);
	turns.dedup();
	assert_eq!(
		turns,
		[(-30., false), (30., false), (180., true)],
		"the hand follows the finger the shorter way, and turns to the minute once it lifts"
	);

	dial.drag(&mut picker, &[(40., 100.), (44., 100.)]);
	assert_eq!(picker.state().minute(), 7, "a drag picks any minute");
	assert_eq!(dial.turns(&mut picker).last(), Some(&(42., true)));
}

#[test]
fn the_24_hour_dial_picks_the_hours_after_noon_on_its_inner_ring() {
	let mut picker = Shown::picker(TimePickerState::new(9, 0, true));
	assert_eq!(
		picker.having(Prop::AccessibilityRole(Some(Role::Checkbox))),
		[],
		"there is no AM or PM"
	);
	picker.labelled("Select hour, 9 hours");
	for hour in 0..24 {
		picker.labelled(&format!("{hour} hours"));
	}
	let tracks = picker.having(Prop::Width(Length::Dp(2.)));
	let [track] = tracks[..] else {
		panic!("the hand has one track: {tracks:?}");
	};
	let dial = Dial::of(&picker);
	dial.tap(&mut picker, 90., 70.);
	assert_eq!(picker.state().hour(), 15);
	assert!(
		picker.has(track, Prop::Height(Length::Dp(45.))),
		"the hand reaches the inner ring"
	);
	dial.tap(&mut picker, 0., 80.);
	assert_eq!(picker.state().hour(), 0);
	assert!(
		picker.has(track, Prop::Height(Length::Dp(77.))),
		"the hand reaches the outer ring"
	);
}

#[test]
fn a_box_picks_the_hour_or_the_minute_and_the_hand_turns_the_shorter_way_to_it() {
	let mut picker = Shown::picker(TimePickerState::new(14, 55, false));
	let dial = Dial::of(&picker);
	let minute = picker.labelled("Select minutes, 55 minutes");
	picker.click(minute, ClickSource::Touch);
	assert_eq!(picker.state().selection(), TimePickerSelectionMode::Minute);
	assert_eq!(dial.turns(&mut picker), [(-30., true)]);

	let hour = picker.labelled("Select hour, 2 o'clock");
	picker.click(hour, ClickSource::Touch);
	assert_eq!(picker.state().selection(), TimePickerSelectionMode::Hour);
	assert_eq!(dial.turns(&mut picker), [(60., true)]);
	picker.click(hour, ClickSource::Touch);
	assert_eq!(dial.turns(&mut picker), [], "it is picked already");
}

#[test]
fn am_and_pm_move_the_hour_by_12_hours() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let periods = picker.having(Prop::AccessibilityRole(Some(Role::Checkbox)));
	let [am, pm] = periods[..] else {
		panic!("the AM and PM buttons are checkboxes: {periods:?}");
	};
	picker.click(am, ClickSource::Touch);
	assert_eq!(picker.state().hour(), 2);
	assert!(picker.has(am, Prop::Checked(Some(Toggled::True))));
	assert!(picker.has(pm, Prop::Checked(Some(Toggled::False))));
	picker.click(am, ClickSource::Touch);
	assert_eq!(picker.state().hour(), 2);
	picker.click(pm, ClickSource::Touch);
	assert_eq!(picker.state().hour(), 14);
}

#[test]
fn a_number_that_an_accessibility_service_or_a_key_clicks_is_picked_with_the_hand_there_at_once() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let dial = Dial::of(&picker);
	let four = picker.labelled("4 o'clock");
	picker.click(four, ClickSource::Touch);
	assert_eq!(picker.state().hour(), 14, "the dial's drag takes touches");

	picker.click(four, ClickSource::Keyboard);
	assert_eq!(picker.state().hour(), 16);
	assert_eq!(dial.turns(&mut picker), [(120., false)]);
	picker.wait(SWITCH);
	assert_eq!(
		picker.state().selection(),
		TimePickerSelectionMode::Hour,
		"a key leaves the dial on the hours"
	);

	let five = picker.labelled("5 o'clock");
	picker.click(five, ClickSource::Accessibility);
	assert_eq!(picker.state().hour(), 17);
	picker.wait(SWITCH);
	assert_eq!(
		picker.state().selection(),
		TimePickerSelectionMode::Minute,
		"a service that is not touch exploration moves on to the minutes"
	);
}

#[test]
fn with_touch_exploration_on_a_picked_hour_leaves_the_dial_on_the_hours() {
	let mut picker = Shown::picker_in(TimePickerState::new(14, 30, false), touch_exploration());
	let dial = Dial::of(&picker);
	dial.tap(&mut picker, 120., 100.);
	dial.settle(&mut picker);
	picker.wait(SWITCH);
	dial.drag(&mut picker, &[(150., 100.)]);
	let four = picker.labelled("4 o'clock");
	picker.click(four, ClickSource::Accessibility);
	picker.wait(SWITCH);
	let state = picker.state();
	assert_eq!(
		(state.hour(), state.selection()),
		(16, TimePickerSelectionMode::Hour)
	);
}

#[test]
fn the_time_and_the_dial_read_from_left_to_right_in_a_window_laid_out_from_right_to_left() {
	let mut picker = Shown::picker_in(TimePickerState::new(14, 30, false), right_to_left());
	let hour = picker.labelled("Select hour, 2 o'clock");
	let reversed = picker.having(Prop::FlexDirection(FlexDirection::RowReverse));
	assert_eq!(
		reversed.len(),
		1,
		"the row of the time is reversed, which the host mirrors back"
	);
	let three = picker.labelled("3 o'clock");
	assert!(
		picker.has(three, Prop::InsetLeft(Length::Dp(3.))),
		"3 o'clock is 3 dp from the dial's right, which the host mirrors to its left"
	);
	let dial = Dial::of(&picker);
	// The host measures the finger across the dial from its right.
	let [x, y] = at(270., 100.);
	for (value, number) in [(dial.x, x), (dial.y, y)] {
		picker
			.app
			.drag_ended(value, DragEnded::Settled { snap: None, number });
	}
	assert_eq!(picker.state().hour(), 15, "the finger is on 3 o'clock");
	assert!(picker.has(hour, Prop::AccessibilityLabel("Select hour, 3 o'clock")));
}

#[test]
fn a_time_that_the_app_sets_turns_the_hand_at_once() {
	let mut picker = Shown::picker(TimePickerState::new(14, 30, false));
	let dial = Dial::of(&picker);
	picker.update(|state, cx| state.set_hour(21, cx));
	assert_eq!(dial.turns(&mut picker), [(-90., false)]);
	picker.update(|state, cx| state.set_minute(10, cx));
	assert_eq!(dial.turns(&mut picker), [], "the dial shows the hours");
	picker.update(|state, cx| state.set_selection(TimePickerSelectionMode::Minute, cx));
	assert_eq!(dial.turns(&mut picker), [(60., true)]);
}

fn set_text(ops: &[String], node: NodeId) -> Option<&str> {
	let prefix = format!("SetText {{ node: {node:?},");
	let set = ops.iter().rev().find(|op| op.starts_with(&prefix))?;
	let text = set.split("text: \"").nth(1)?;
	text.split('"').next()
}

fn focuses(ops: &[String], node: NodeId) -> bool {
	ops.contains(&format!("Focus {{ node: {node:?} }}"))
}

#[test]
fn a_time_input_focuses_the_field_of_the_hour_and_tells_accessibility_services_what_each_is_for() {
	let mut input = Shown::input(TimePickerState::new(14, 30, false));
	let ops = input.ops();
	let hour = input.labelled("for hour");
	assert!(focuses(&ops, hour));
	assert_eq!(set_text(&ops, hour), Some("02"));
	let minute = input.labelled("Select minutes, 30 minutes");
	assert!(input.has(minute, Prop::AccessibilityRole(Some(Role::RadioButton))));
	assert!(input.has(minute, Prop::Selected(Some(false))));
	assert_eq!(input.showing("Hour").len(), 1);
	assert_eq!(input.showing("Minute").len(), 1);
	assert_eq!(input.having(Prop::LiveRegion(LiveRegion::Polite)), []);

	input.click(minute, ClickSource::Touch);
	let ops = input.ops();
	let minute = input.labelled("for minutes");
	assert!(
		focuses(&ops, minute),
		"picking the minute focuses its field"
	);
	assert_eq!(set_text(&ops, minute), Some("30"));
	input.labelled("Select hour, 2 o'clock");
}

#[test]
fn typing_an_hour_moves_on_to_the_minute() {
	let mut input = Shown::input(TimePickerState::new(14, 30, false));
	let hour = input.labelled("for hour");
	input.app.edit_text(hour, 1, "025");
	let ops = input.ops();
	let state = input.state();
	assert_eq!(
		(state.hour(), state.selection()),
		(17, TimePickerSelectionMode::Minute),
		"one digit from 2 to 9 is an hour of the 12-hour clock in the half of the day it is in"
	);
	let minute = input.labelled("for minutes");
	assert!(focuses(&ops, minute), "the field of the minute is focused");
	input.labelled("Select hour, 5 o'clock");

	input.app.edit_text(minute, 1, "4");
	assert_eq!(input.state().minute(), 4);
	input.app.edit_text(minute, 2, "45");
	assert_eq!(input.state().minute(), 45);
}

#[test]
fn a_number_that_the_clock_does_not_have_is_an_error_until_it_is_fixed() {
	let mut input = Shown::input(TimePickerState::new(14, 30, true));
	let hour = input.labelled("for hour");
	input.app.edit_text(hour, 1, "2");
	input.app.edit_text(hour, 2, "25");
	let state = input.state();
	assert_eq!(
		(state.hour(), state.is_input_valid(), state.selection()),
		(2, false, TimePickerSelectionMode::Hour)
	);
	assert!(input.has(hour, Prop::AccessibilityError(Some(""))));
	assert_eq!(input.showing("Hour must be 0–23").len(), 1);
	assert_eq!(input.having(Prop::LiveRegion(LiveRegion::Polite)).len(), 1);

	input.app.submit_text(hour, 2, "25");
	assert_eq!(
		input.state().selection(),
		TimePickerSelectionMode::Hour,
		"Next does not move on from an hour the clock does not have"
	);

	input.app.edit_text(hour, 3, "23");
	let state = input.state();
	assert_eq!(
		(state.hour(), state.is_input_valid(), state.selection()),
		(23, true, TimePickerSelectionMode::Minute)
	);
	assert_eq!(input.having(Prop::LiveRegion(LiveRegion::Polite)), []);

	let minute = input.labelled("for minutes");
	input.app.edit_text(minute, 1, "7");
	input.app.edit_text(minute, 2, "75");
	assert!(!input.state().is_input_valid());
	assert_eq!(input.showing("Minute must be 0–59").len(), 1);
	assert_eq!(input.state().minute(), 7);
}

#[test]
fn a_field_puts_back_its_text_for_what_is_not_a_digit() {
	let mut input = Shown::input(TimePickerState::new(14, 30, false));
	let hour = input.labelled("for hour");
	input.app.edit_text(hour, 1, "02a");
	let ops = input.ops();
	assert_eq!(set_text(&ops, hour), Some("02"));
	assert_eq!(input.state().hour(), 14);
}

#[test]
fn next_moves_on_to_the_minute() {
	let mut input = Shown::input(TimePickerState::new(9, 30, false));
	let hour = input.labelled("for hour");
	input.app.submit_text(hour, 0, "09");
	assert_eq!(input.state().selection(), TimePickerSelectionMode::Minute);
}

#[test]
fn with_touch_exploration_on_typing_an_hour_stays_in_its_field() {
	let mut input = Shown::input_in(TimePickerState::new(14, 30, false), touch_exploration());
	let hour = input.labelled("for hour");
	input.app.edit_text(hour, 1, "025");
	assert_eq!(
		set_text(&input.ops(), hour),
		Some("5"),
		"a digit typed into a full field takes its place"
	);
	let state = input.state();
	assert_eq!(
		(state.hour(), state.selection()),
		(17, TimePickerSelectionMode::Hour)
	);
}

#[test]
fn a_time_that_the_app_sets_is_shown_in_the_fields() {
	let mut input = Shown::input(TimePickerState::new(14, 30, false));
	let hour = input.labelled("for hour");
	input.ops();
	input.update(|state, cx| state.set_hour(9, cx));
	assert_eq!(set_text(&input.ops(), hour), Some("09"));
	input.labelled("Select AM or PM");
	let periods = input.having(Prop::AccessibilityRole(Some(Role::Checkbox)));
	let [am, _] = periods[..] else {
		panic!("the AM and PM buttons are checkboxes: {periods:?}");
	};
	assert!(input.has(am, Prop::Checked(Some(Toggled::True))));
}

#[test]
fn the_time_input_reads_from_left_to_right_in_a_window_laid_out_from_right_to_left() {
	let mut input = Shown::input_in(TimePickerState::new(14, 30, false), right_to_left());
	assert_eq!(
		input
			.having(Prop::FlexDirection(FlexDirection::RowReverse))
			.len(),
		1
	);
}
