use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::iter;

use gpui::android::{HostError, HostEvent, HostRequest, NodeId, RangeAction, RequestId, TestApp};
use gpui::material_symbols::MaterialSymbols;
use gpui_android_wire::{Batch, Op, Prop, PropChange, PropId};
use serde_json::Value;

// Android HapticFeedbackConstants values.
const CONFIRM: i64 = 16;
const REJECT: i64 = 17;
const SEGMENT_TICK: i64 = 26;

struct Tracker {
	app: TestApp,
	parents: HashMap<NodeId, NodeId>,
	texts: HashMap<NodeId, String>,
	clickable: HashSet<NodeId>,
	masks: HashMap<NodeId, String>,
	autofill: HashMap<NodeId, String>,
	inputs: HashMap<NodeId, String>,
	revisions: HashMap<NodeId, u32>,
}

impl Tracker {
	fn open(kept: Option<&str>) -> Self {
		let mut app = TestApp::with_assets(MaterialSymbols);
		app.update(tracker::open)
			.expect("the app has no window yet");
		let mut tracker = Self {
			app,
			parents: HashMap::new(),
			texts: HashMap::new(),
			clickable: HashSet::new(),
			masks: HashMap::new(),
			autofill: HashMap::new(),
			inputs: HashMap::new(),
			revisions: HashMap::new(),
		};
		let restored = tracker
			.calls("gpui.restored_state")
			.into_iter()
			.next()
			.expect("the app asks for the state Android kept")
			.0;
		let value = serde_json::to_string(&kept).expect("an optional string is written as JSON");
		tracker.app.send(HostEvent::Reply {
			request: restored,
			value,
		});
		tracker
	}

	fn shown(&mut self) -> Vec<String> {
		let mut shown = Vec::new();
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				match op {
					Op::SetProps { node, props } => {
						for change in props {
							let prop = match change {
								PropChange::Set(prop) => prop,
								PropChange::Reset(PropId::Clickable) => Prop::Clickable(false),
								_ => continue,
							};
							match prop {
								Prop::Text(text) => {
									shown.push(text.to_owned());
									self.texts.insert(node, text.to_owned());
								}
								Prop::Clickable(clickable) => {
									if clickable {
										self.clickable.insert(node);
									} else {
										self.clickable.remove(&node);
									}
								}
								Prop::InputMask(mask) => {
									self.masks.insert(node, mask.to_owned());
								}
								Prop::AutofillHints(hints) => {
									self.autofill.insert(node, hints.to_owned());
								}
								_ => {}
							}
						}
					}
					Op::SetText { node, text, .. } => {
						self.inputs.insert(node, text.to_owned());
					}
					Op::Delete { node } => {
						self.texts.remove(&node);
						self.clickable.remove(&node);
					}
					Op::SetChildren { node, children } => {
						for child in children {
							self.parents.insert(child, node);
						}
					}
					_ => {}
				}
			}
		}
		shown
	}

	fn tap_target(&self, text: &str) -> NodeId {
		let mut nodes: Vec<NodeId> = self
			.texts
			.iter()
			.filter(|(_, shown)| *shown == text)
			.map(|(node, _)| *node)
			.collect();
		nodes.sort_by_key(|node| Reverse(node.0));
		nodes
			.into_iter()
			.find_map(|node| {
				iter::successors(Some(node), |node| self.parents.get(node).copied())
					.find(|node| self.clickable.contains(node))
			})
			.unwrap_or_else(|| panic!("nothing showing {text:?} is clickable"))
	}

	fn tap(&mut self, text: &str) -> Vec<String> {
		let target = self.tap_target(text);
		self.app.click(target);
		self.shown()
	}

	fn tagged(&self, tag: &str) -> NodeId {
		self.app
			.find_tag(tag)
			.unwrap_or_else(|| panic!("a node is tagged {tag:?}"))
	}

	fn type_in(&mut self, tag: &str, text: &str) {
		let input = self.tagged(tag);
		let revision = self.revisions.entry(input).or_default();
		*revision += 1;
		let revision = *revision;
		self.app.edit_text(input, revision, text);
		self.shown();
	}

	fn calls(&mut self, name: &str) -> Vec<(RequestId, Value)> {
		self.app
			.take_host_requests()
			.into_iter()
			.filter_map(|request| match request {
				HostRequest::Call {
					request,
					name: called,
					arguments,
				} if called == name => Some((
					request,
					serde_json::from_str(&arguments).expect("the arguments of a call are JSON"),
				)),
				_ => None,
			})
			.collect()
	}

	fn haptics(&mut self) -> Vec<i64> {
		self.calls("gpui.perform_haptic_feedback")
			.into_iter()
			.map(|(_, arguments)| {
				arguments["feedback"]
					.as_i64()
					.expect("haptic feedback is a constant")
			})
			.collect()
	}

	fn kept(&mut self) -> String {
		let (_, arguments) = self
			.calls("gpui.save_state")
			.pop()
			.expect("the app gave Android its state to keep");
		arguments["state"]
			.as_str()
			.expect("the app keeps a state, not nothing")
			.to_owned()
	}
}

fn assert_shows(shown: &[String], text: &str) {
	assert!(
		shown.iter().any(|shown| shown == text),
		"the app shows {text:?}, not just {shown:?}"
	);
}

#[test]
fn the_dashboard_switches_its_period_and_scrubs_its_trend_with_ticks() {
	let mut tracker = Tracker::open(None);
	let shown = tracker.shown();
	for text in [
		"Sleep · Last 7 days",
		"Daily goals",
		"By category",
		"Latest sleep",
	] {
		assert_shows(&shown, text);
	}

	assert_shows(&tracker.tap("Month"), "Sleep · Last 30 days");
	let shown = tracker.tap("Day");
	assert_shows(&shown, "Sleep · Today");
	assert_shows(&shown, "All of today");
	assert_shows(&tracker.tap("Steps"), "Steps · Today");

	tracker.haptics();
	let scrub = tracker.tagged("trend-scrub");
	tracker.app.range_action(scrub, RangeAction::Decrement);
	assert_shows(&tracker.shown(), "Today by 9:00 PM");
	assert_eq!(
		tracker.haptics(),
		[SEGMENT_TICK],
		"each point that the scrub reaches ticks"
	);

	tracker.tap("Week");
	tracker.app.range_action(scrub, RangeAction::Decrement);
	assert_shows(&tracker.shown(), "Yesterday");
}

#[test]
fn the_form_checks_each_step_and_logs_an_entry_that_the_dashboard_shows() {
	let mut tracker = Tracker::open(None);
	tracker.shown();
	let shown = tracker.tap("Log entry");
	assert_shows(&shown, "What are you logging?");
	assert_shows(&shown, "Step 1 of 4");
	tracker.haptics();

	assert_shows(&tracker.tap("Next"), "Choose what you're logging");
	assert_eq!(tracker.haptics(), [REJECT], "a blocked step buzzes");

	tracker.tap("Steps");
	tracker.tap("Hike");
	assert_shows(&tracker.tap("Next"), "When was it?");
	let date = tracker.tagged("date");
	assert_eq!(
		tracker.masks[&date], "##/##/####",
		"the date is typed into a mask"
	);
	tracker.tap("Today");
	assert_eq!(
		tracker.inputs[&date], "01/01/1970",
		"the chip fills today in"
	);

	tracker.type_in("date", "02/30/1970");
	tracker.type_in("time", "7:3");
	let shown = tracker.tap("Next");
	assert_shows(&shown, "That date isn't on the calendar");
	assert_shows(&shown, "Enter the time as HH:MM");
	assert_eq!(tracker.haptics(), [REJECT]);

	let shown = tracker.tap("Yesterday");
	assert_eq!(
		tracker.inputs[&date], "12/31/1969",
		"the chip fills the date in"
	);
	assert!(
		!shown.contains(&"That date isn't on the calendar".to_owned()),
		"the date's problem goes once it is fixed"
	);
	tracker.type_in("time", "07:30");
	assert_shows(&tracker.tap("Next"), "How much?");

	tracker.tap("+2,500");
	tracker.tap("+1,000");
	assert_eq!(
		tracker.inputs[&tracker.tagged("amount")],
		"3500",
		"the chips add to the amount"
	);
	tracker.type_in("amount", "4200");
	tracker.type_in("note", "Up the ridge");
	let shown = tracker.tap("Next");
	assert_shows(&shown, "4,200 steps");
	assert_shows(&shown, "Wednesday, December 31, 7:30 AM");

	let shown = tracker.tap("Save entry");
	assert_eq!(
		tracker.haptics(),
		[CONFIRM],
		"saving the entry confirms with a haptic"
	);
	for text in [
		"Logged 4,200 steps",
		"Steps · Last 7 days",
		"Latest steps",
		"Yesterday · 7:30 AM · Up the ridge",
	] {
		assert_shows(&shown, text);
	}
}

#[test]
fn the_app_comes_back_as_android_kept_it() {
	let mut tracker = Tracker::open(None);
	tracker.shown();
	tracker.tap("Month");
	tracker.tap("Spend");
	tracker.tap("Log entry");
	tracker.tap("Spend");
	tracker.tap("Fun");
	tracker.tap("Next");
	tracker.type_in("time", "12:15");
	let kept = tracker.kept();

	let mut restored = Tracker::open(Some(&kept));
	let shown = restored.shown();
	for text in [
		"Picked up where you left off",
		"When was it?",
		"Step 2 of 4",
	] {
		assert_shows(&shown, text);
	}
	assert_eq!(restored.inputs[&restored.tagged("time")], "12:15");
	assert_shows(&restored.tap("Back"), "Fun");
	assert_shows(&restored.tap("Dashboard"), "Spend · Last 30 days");

	let mut corrupt = Tracker::open(Some(r#"{"tab":"Log"}"#));
	let shown = corrupt.shown();
	assert_shows(&shown, "Couldn't pick up where you left off");
	assert_shows(&shown, "Sleep · Last 7 days");
}

#[test]
fn the_profile_autofills_its_account_and_reports_each_passkey_outcome() {
	let mut tracker = Tracker::open(None);
	tracker.shown();
	assert_shows(&tracker.tap("Profile"), "No passkey asked for yet");
	let email = tracker.tagged("email");
	assert_eq!(tracker.autofill[&email], "emailAddress username");
	tracker.type_in("email", "sam@example.com");

	let waiting = tracker.tap("Create passkey");
	let (create, request) = tracker
		.calls("gpui.create_passkey")
		.pop()
		.expect("the app asks Credential Manager to make a passkey");
	let options: Value = serde_json::from_str(request["request_json"].as_str().unwrap()).unwrap();
	assert_eq!(options["user"]["name"], "sam@example.com");
	assert_shows(&waiting, "Waiting for Credential Manager…");
	tracker.app.send(HostEvent::RequestFailed {
		request: create,
		error: HostError::Failed("no asset links for example.com".to_owned()),
	});
	assert_shows(
		&tracker.shown(),
		"Credential Manager couldn't finish: the app's Android code failed: no asset links for \
		 example.com",
	);

	tracker.tap("Sign in");
	let (sign_in, _) = tracker
		.calls("gpui.get_passkey")
		.pop()
		.expect("the app asks Credential Manager for a passkey");
	tracker.app.send(HostEvent::Reply {
		request: sign_in,
		value: r#"{"outcome":"no_passkey"}"#.to_owned(),
	});
	assert_shows(
		&tracker.shown(),
		"There's no passkey for example.com yet. Create one first.",
	);
}
