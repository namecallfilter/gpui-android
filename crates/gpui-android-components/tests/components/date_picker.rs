//! A date picker shows the month of today in weeks that start on the locale's first day, selects
//! the day that is tapped, moves between months with its buttons and with a swipe, shows its
//! years in place of the days, and takes a date that is typed in the locale's pattern, or says
//! why it cannot.

use std::collections::HashMap;

use gpui::android::{Environment, HostCalendar, NodeId, TestApp};
use gpui::prelude::*;
use gpui::{Entity, Window, WindowOptions, div, px, size, svg};
use gpui_android_components::{
	CalendarDate, ColorScheme, Colors, DatePicker, DatePickerIcons, DatePickerState, Theme,
};
use gpui_android_wire::{Batch, LiveRegion, NodeKind, Op, Prop, PropChange, PropId};

use crate::support::Icons;

/// 11 December 2026, a Friday, as days since 1 January 1970.
const TODAY: i64 = 20_798;

const DECEMBER_2026: u32 = (2026 - 1900) * 12 + 11;

struct Screen {
	state: Entity<DatePickerState>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let icons = DatePickerIcons {
			previous_month: svg().path("add.svg"),
			next_month: svg().path("add.svg"),
			year_menu: svg().path("add.svg"),
			input_mode: svg().path("add.svg"),
			picker_mode: svg().path("add.svg"),
		};
		div()
			.flex()
			.flex_col()
			.child(DatePicker::new("picker", &self.state, icons))
	}
}

struct Shown {
	app: TestApp,
	state: Entity<DatePickerState>,
	batches: Vec<Vec<u8>>,
}

impl Shown {
	fn open(
		calendar: HostCalendar,
		state: impl FnOnce(DatePickerState, &Window) -> DatePickerState + 'static,
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(400.), px(800.));
			environment.host_calendar = Box::new({
				let mut calendar = calendar;
				calendar.today = TODAY;
				calendar
			});
			environment
		});
		let state = app.update(|cx| {
			let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
			Theme::set(
				Theme {
					colors,
					..Theme::default()
				},
				cx,
			);
			let mut made = None;
			cx.open_window(WindowOptions::default(), |window, cx| {
				let picker = cx.new(|cx| state(DatePickerState::new(window, cx), window));
				made = Some(picker.clone());
				cx.new(|_| Screen { state: picker })
			})
			.expect("the app has no window yet");
			made.expect("the window was opened")
		});
		let batches = app.take_batches();
		Self {
			app,
			state,
			batches,
		}
	}

	fn nodes(&self) -> HashMap<NodeId, HashMap<PropId, Prop<'_>>> {
		let mut nodes: HashMap<NodeId, HashMap<PropId, Prop<'_>>> = HashMap::new();
		for op in self.ops() {
			match op {
				Op::SetProps { node, props } => {
					let held = nodes.entry(node).or_default();
					for prop in props_set(props) {
						held.insert(prop.id(), prop);
					}
				}
				Op::Delete { node } => {
					nodes.remove(&node);
				}
				_ => {}
			}
		}
		nodes
	}

	fn ops(&self) -> impl Iterator<Item = Op<'_>> {
		self.batches.iter().flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
	}

	fn labelled(&self, label: &str) -> NodeId {
		self.find(label)
			.unwrap_or_else(|| panic!("nothing is labelled {label:?}"))
	}

	fn find(&self, label: &str) -> Option<NodeId> {
		self.nodes()
			.into_iter()
			.find(|(_, props)| {
				props.get(&PropId::AccessibilityLabel) == Some(&Prop::AccessibilityLabel(label))
			})
			.map(|(node, _)| node)
	}

	fn has(&self, label: &str, prop: &Prop<'_>) -> bool {
		let node = self.labelled(label);
		self.nodes()[&node].get(&prop.id()) == Some(prop)
	}

	fn siblings(&self, label: &str) -> Vec<String> {
		let node = self.labelled(label);
		let children = self.children();
		let parent = children
			.values()
			.find(|children| children.contains(&node))
			.expect("the node is in another");
		let nodes = self.nodes();
		parent
			.iter()
			.map(
				|child| match nodes[child].get(&PropId::AccessibilityLabel) {
					Some(Prop::AccessibilityLabel(label)) => (*label).to_owned(),
					_ => String::new(),
				},
			)
			.collect()
	}

	fn children(&self) -> HashMap<NodeId, Vec<NodeId>> {
		let mut nodes = HashMap::new();
		for op in self.ops() {
			if let Op::SetChildren { node, children } = op {
				nodes.insert(node, children.collect());
			}
		}
		nodes
	}

	fn weekday_of(&self, label: &str) -> usize {
		let day = self.labelled(label);
		let children = self.children();
		let (cell, _) = children
			.iter()
			.find(|(_, children)| children.as_slice() == [day])
			.expect("the day is in a cell");
		let week = children
			.values()
			.find(|children| children.contains(cell))
			.expect("the cell is in a week");
		week.iter()
			.position(|node| node == cell)
			.expect("the cell is in its week")
	}

	fn months(&self) -> (NodeId, u32) {
		let mut asked = None;
		for op in self.ops() {
			if let Op::ListScrollTo { node, version, .. } = op {
				asked = Some((node, version));
			}
		}
		asked.expect("the pager was asked to scroll")
	}

	fn field(&self) -> NodeId {
		self.ops()
			.find_map(|op| match op {
				Op::Create {
					node,
					kind: NodeKind::TextInput,
				} => Some(node),
				_ => None,
			})
			.expect("a node is a text input")
	}

	fn click(&mut self, label: &str) {
		let node = self.labelled(label);
		self.app.click(node);
		self.take();
	}

	fn type_text(&mut self, revision: u32, text: &str) {
		let field = self.field();
		self.app.edit_text(field, revision, text);
		self.take();
	}

	fn take(&mut self) {
		let batches = self.app.take_batches();
		self.batches.extend(batches);
	}

	fn selected(&mut self) -> Option<CalendarDate> {
		let state = self.state.clone();
		self.app.update(|cx| state.read(cx).selected_date())
	}

	fn displayed(&mut self) -> CalendarDate {
		let state = self.state.clone();
		self.app.update(|cx| state.read(cx).displayed_month())
	}
}

fn props_set<'a>(changes: impl Iterator<Item = PropChange<'a>>) -> Vec<Prop<'a>> {
	changes
		.filter_map(|change| match change {
			PropChange::Set(prop) => Some(prop),
			_ => None,
		})
		.collect()
}

fn date(year: i32, month: u8, day: u8) -> CalendarDate {
	CalendarDate::new(year, month, day).expect("the month has the day")
}

#[test]
fn shows_the_month_of_today_with_today_outlined() {
	let shown = Shown::open(HostCalendar::default(), |state, _| state);
	let today = "Today, Friday, December 11, 2026";
	assert!(shown.has(today, &Prop::BorderOverlay(true)));
	assert!(shown.has(today, &Prop::Selected(Some(false))));
	assert!(!shown.has("Saturday, December 12, 2026", &Prop::BorderOverlay(true)));
	assert!(shown.has(
		"December 2026, Activate to change the year",
		&Prop::LiveRegion(LiveRegion::Polite)
	));
	assert!(shown.find("Current selection: None").is_some());
}

#[test]
fn starts_its_weeks_on_the_locales_first_day() {
	let shown = Shown::open(HostCalendar::default(), |state, _| state);
	assert_eq!(shown.siblings("Sunday"), [
		"Sunday",
		"Monday",
		"Tuesday",
		"Wednesday",
		"Thursday",
		"Friday",
		"Saturday"
	]);
	assert_eq!(shown.weekday_of("Tuesday, December 1, 2026"), 2);

	let monday_first = {
		let mut calendar = HostCalendar::default();
		calendar.first_day_of_week = 1;
		calendar
	};
	let shown = Shown::open(monday_first, |state, _| state);
	assert_eq!(shown.siblings("Sunday")[0], "Monday");
	assert_eq!(shown.weekday_of("Tuesday, December 1, 2026"), 1);
}

#[test]
fn selects_a_tapped_day_and_says_so_in_its_headline() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	shown.click("Tuesday, December 15, 2026");
	assert_eq!(shown.selected(), Some(date(2026, 12, 15)));
	assert!(shown.has("Tuesday, December 15, 2026", &Prop::Selected(Some(true))));
	assert!(shown.has(
		"Current selection: Tuesday, December 15, 2026",
		&Prop::LiveRegion(LiveRegion::Polite)
	));
}

#[test]
fn disables_the_days_that_cannot_be_selected() {
	let shown = Shown::open(HostCalendar::default(), |state, _| {
		state.selectable_dates(|date| date.day() != 13)
	});
	assert!(shown.has("Sunday, December 13, 2026", &Prop::Disabled(true)));
	assert!(!shown.has("Monday, December 14, 2026", &Prop::Disabled(true)));
}

#[test]
fn moves_a_month_with_its_buttons() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	shown.click("Change to next month");
	assert_eq!(shown.displayed(), date(2027, 1, 1));
	assert!(shown.ops().any(|op| matches!(
		op,
		Op::ListScrollTo { row, .. } if row == DECEMBER_2026 + 1
	)));
	assert!(
		shown
			.find("January 2027, Activate to change the year")
			.is_some()
	);
	shown.click("Change to previous month");
	shown.click("Change to previous month");
	assert_eq!(shown.displayed(), date(2026, 11, 1));
}

#[test]
fn has_no_month_to_move_to_past_its_years() {
	let shown = Shown::open(HostCalendar::default(), |state, window| {
		state.year_range(2026..=2026, window)
	});
	assert!(shown.has("Change to next month", &Prop::Disabled(true)));
	assert!(!shown.has("Change to previous month", &Prop::Disabled(true)));
}

#[test]
fn follows_a_swipe_to_another_month() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	let (months, version) = shown.months();
	shown
		.app
		.list_scroll(months, version, DECEMBER_2026 - 1..DECEMBER_2026, 0.);
	shown.take();
	assert_eq!(shown.displayed(), date(2026, 11, 1));
	assert!(
		shown
			.find("November 2026, Activate to change the year")
			.is_some()
	);
}

#[test]
fn shows_its_years_in_place_of_the_days_and_moves_to_a_tapped_one() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	shown.click("December 2026, Activate to change the year");
	assert!(shown.nodes().values().any(
		|props| props.get(&PropId::PaneTitle) == Some(&Prop::PaneTitle("Year picker visible"))
	));
	assert!(shown.has("Navigate to year 2026", &Prop::Selected(Some(true))));
	assert!(shown.has("Navigate to year 2029", &Prop::Selected(Some(false))));
	assert!(shown.find("Change to next month").is_none());

	shown.click("Navigate to year 2029");
	assert_eq!(shown.displayed(), date(2029, 12, 1));
	assert!(
		shown
			.find("December 2029, Activate to change the year")
			.is_some()
	);
	assert!(shown.find("Navigate to year 2029").is_none());
}

#[test]
fn selects_a_date_that_is_typed_and_says_why_one_cannot_be() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	shown.click("Switch to text input mode");
	assert!(shown.find("Current selection: None").is_none());
	assert!(shown.find("Entered date: None").is_some());

	shown.type_text(1, "1215202");
	assert_eq!(shown.selected(), None);
	shown.type_text(2, "12152026");
	assert_eq!(shown.selected(), Some(date(2026, 12, 15)));
	assert!(
		shown
			.find("Entered date: Tuesday, December 15, 2026")
			.is_some()
	);

	let error = |shown: &Shown| {
		let field = shown.field();
		match shown.nodes()[&field].get(&PropId::AccessibilityError) {
			Some(Prop::AccessibilityError(error)) => error.map(str::to_owned),
			_ => None,
		}
	};
	shown.type_text(3, "13152026");
	assert_eq!(shown.selected(), None);
	assert_eq!(
		error(&shown).as_deref(),
		Some("Date does not match expected pattern: MM/DD/YYYY")
	);
	shown.type_text(4, "12152101");
	assert_eq!(
		error(&shown).as_deref(),
		Some("Date out of expected year range 1900 - 2100")
	);
	shown.type_text(5, "1215210a");
	assert!(shown.ops().any(|op| matches!(
		op,
		Op::SetText { node, text: "12152101", .. } if node == shown.field()
	)));
}

#[test]
fn says_a_date_that_cannot_be_selected_is_not_allowed() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| {
		state.selectable_dates(|date| date.day() != 13)
	});
	shown.click("Switch to text input mode");
	shown.type_text(1, "12132026");
	assert_eq!(shown.selected(), None);
	let field = shown.field();
	assert_eq!(
		shown.nodes()[&field].get(&PropId::AccessibilityError),
		Some(&Prop::AccessibilityError(Some(
			"Date not allowed: Dec 13, 2026"
		)))
	);
}

#[test]
fn takes_a_date_in_the_locales_pattern() {
	let german = {
		let mut calendar = HostCalendar::default();
		calendar.short_date_pattern = "dd.MM.yy".into();
		calendar
	};
	let mut shown = Shown::open(german, |state, _| state);
	shown.click("Switch to text input mode");
	let field = shown.field();
	assert_eq!(
		shown.nodes()[&field].get(&PropId::Hint),
		Some(&Prop::Hint("DD.MM.YYYY"))
	);
	shown.type_text(1, "15122026");
	assert_eq!(shown.selected(), Some(date(2026, 12, 15)));
}

#[test]
fn shows_the_digits_of_the_selected_date_when_it_switches_to_its_field() {
	let mut shown = Shown::open(HostCalendar::default(), |state, _| state);
	shown.click("Tuesday, December 15, 2026");
	shown.click("Switch to text input mode");
	let field = shown.field();
	assert!(shown.ops().any(|op| matches!(
		op,
		Op::SetText { node, text: "12152026", .. } if node == field
	)));
	shown.click("Switch to calendar input mode");
	assert_eq!(shown.displayed(), date(2026, 12, 1));
	assert!(shown.has("Tuesday, December 15, 2026", &Prop::Selected(Some(true))));
}
