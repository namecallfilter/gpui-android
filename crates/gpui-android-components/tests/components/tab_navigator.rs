//! Tabs show the navigator of the selected tab and keep the others mounted, invisible. They take
//! back that nothing in the selected tab takes, which selects the first tab, while another tab is
//! selected, and whose predictive gesture moves the selected tab out over the first as a
//! navigator's moves its top screen out. A deep link selects the tab whose stack starts with the
//! bottom of the link's stack. Lazy tabs make each tab other than the first only once something
//! reaches it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{BackHandlingElement, NodeId, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{AnyView, Entity, Window, WindowOptions, div};
use gpui_android_components::{Navigator, Route, TabNavigator};

use crate::navigator::{FADE, SCALE_X, SCALE_Y, SETTLE, bind};
use crate::support;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
	Inbox,
	Message(u32),
	Contacts,
	Contact(u32),
	Notes,
	Settings,
}

impl Route for Page {
	fn parent(&self) -> Option<Self> {
		match self {
			Self::Inbox | Self::Contacts | Self::Notes | Self::Settings => None,
			Self::Message(_) => Some(Self::Inbox),
			Self::Contact(_) => Some(Self::Contacts),
		}
	}
}

struct Shows(Page);

impl Render for Shows {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().size_full().child(format!("{:?}", self.0))
	}
}

struct TakesBack;

impl Render for TakesBack {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().id("takes back").size_full().on_back(|_, _, _| {})
	}
}

type Tabs = TabNavigator<Page>;

struct Opened {
	tabs: Entity<Tabs>,
	back: NodeId,
	/// The value that back moves, which says how far the selected tab is moved out.
	dismissed: ValueId,
	inbox: NodeId,
	contacts: NodeId,
	notes: NodeId,
	ops: Vec<String>,
}

#[derive(Clone, Copy)]
enum Making {
	AtOnce,
	Lazily,
}

fn open(app: &mut TestApp) -> Opened {
	open_with(app, |page, cx| cx.new(|_| Shows(page)).into())
}

fn open_with(
	app: &mut TestApp, view: impl Fn(Page, &mut Context<Navigator<Page>>) -> AnyView + 'static,
) -> Opened {
	open_making(app, Making::AtOnce, view)
}

/// Lazy tabs, and the routes whose views they have made, in the order they made them.
fn open_lazy(app: &mut TestApp) -> (Opened, Rc<RefCell<Vec<Page>>>) {
	let made = Rc::new(RefCell::new(Vec::new()));
	let making = Rc::clone(&made);
	let opened = open_making(app, Making::Lazily, move |page, cx| {
		making.borrow_mut().push(page);
		cx.new(|_| Shows(page)).into()
	});
	(opened, made)
}

fn open_making(
	app: &mut TestApp, making: Making,
	view: impl Fn(Page, &mut Context<Navigator<Page>>) -> AnyView + 'static,
) -> Opened {
	let tabs = app.update(|cx| {
		let tabs = cx.new(|cx| {
			let roots = [Page::Inbox, Page::Contacts, Page::Notes];
			let view = move |&page: &Page, cx: &mut Context<Navigator<Page>>| view(page, cx);
			match making {
				Making::AtOnce => TabNavigator::new(roots, view, cx),
				Making::Lazily => TabNavigator::lazy(roots, view, cx),
			}
		});
		let root = tabs.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		tabs
	});
	let ops = support::ops(app);
	let children = ops
		.iter()
		.find_map(|op| op.strip_prefix("SetChildren { node: NodeId(0), children: ["))
		.unwrap_or_else(|| panic!("the tabs are in the root: {ops:#?}"));
	let mounted: Vec<NodeId> = children
		.split("NodeId(")
		.filter_map(|id| id.split(')').next()?.parse().ok())
		.map(NodeId)
		.collect();
	let [back, inbox, contacts, notes] = mounted[..] else {
		panic!("the back handler and three tabs are mounted: {ops:#?}");
	};
	let dismissed: u32 = props_of(&ops, back)
		.split("Set(BackValue(Some(ValueId(")
		.nth(1)
		.and_then(|id| id.split(')').next()?.parse().ok())
		.unwrap_or_else(|| panic!("the back handler has a back value: {ops:#?}"));
	Opened {
		tabs,
		back,
		dismissed: ValueId(dismissed),
		inbox,
		contacts,
		notes,
		ops,
	}
}

fn change(
	app: &mut TestApp, tabs: &Entity<Tabs>, change: impl FnOnce(&mut Tabs, &mut Context<Tabs>),
) -> Vec<String> {
	app.update(|cx| tabs.update(cx, change));
	support::ops(app)
}

fn push(app: &mut TestApp, tabs: &Entity<Tabs>, index: usize, page: Page) -> Vec<String> {
	app.update(|cx| {
		let tab = tabs.update(cx, |tabs, cx| tabs.tab(index, cx));
		tab.update(cx, |navigator, cx| navigator.push(page, cx));
	});
	support::ops(app)
}

fn routes(app: &mut TestApp, tabs: &Entity<Tabs>, index: usize) -> Vec<Page> {
	app.update(|cx| {
		tabs.read(cx)
			.tabs()
			.nth(index)
			.flatten()
			.expect("the tab is made")
			.read(cx)
			.routes()
			.copied()
			.collect()
	})
}

fn props_of(ops: &[String], node: NodeId) -> String {
	let prefix = format!("SetProps {{ node: {node:?}, props: [");
	ops.iter()
		.filter_map(|op| op.strip_prefix(&prefix))
		.collect::<Vec<_>>()
		.join(", ")
}

/// Where each back handler that `ops` set comes in the order that the host gives back in, the
/// last that `ops` set for each node.
fn back_orders(ops: &[String]) -> HashMap<NodeId, u32> {
	ops.iter()
		.filter_map(|op| {
			let rest = op.strip_prefix("SetProps { node: NodeId(")?;
			let (node, props) = rest.split_once(')')?;
			let order = props.split("Set(BackHandler(Some(").nth(1)?;
			let order = order.split(')').next()?;
			Some((NodeId(node.parse().ok()?), order.parse().ok()?))
		})
		.collect()
}

/// Whether the host gives back to a handler that `ops` set on another node than `back`, the tabs'
/// handler, while both are shown: it gives back to the one set last.
fn outranks_the_tabs(ops: &[String], back: NodeId) -> bool {
	let orders = back_orders(ops);
	let tabs = orders[&back];
	orders
		.iter()
		.any(|(&node, &order)| node != back && order > tabs)
}

fn shows(ops: &[String], text: &str) -> bool {
	ops.iter()
		.any(|op| op.contains(&format!("Set(Text({text:?}))")))
}

/// Whether `ops` hide the first tab, `inbox`, as they do while another is selected: but while back
/// moves the selected tab out, which `dismissed` says how far it has.
fn shows_only_under_back(ops: &[String], inbox: NodeId, dismissed: ValueId) -> bool {
	props_of(ops, inbox).contains(&bind(dismissed, "HiddenAt(0.0)"))
}

#[test]
fn the_first_tab_is_shown_and_the_others_are_mounted_invisible() {
	let mut app = TestApp::new();
	let Opened {
		back,
		inbox,
		contacts,
		notes,
		ops,
		..
	} = open(&mut app);
	for page in ["Inbox", "Contacts", "Notes"] {
		assert!(shows(&ops, page), "{ops:#?}");
	}
	assert!(!props_of(&ops, inbox).contains("Hidden"), "{ops:#?}");
	for hidden in [contacts, notes, back] {
		assert!(
			props_of(&ops, hidden).contains("Set(Hidden(true))"),
			"{ops:#?}"
		);
	}
}

#[test]
fn selecting_a_tab_shows_it_and_hides_the_one_shown_without_unmounting_either() {
	let mut app = TestApp::new();
	let Opened {
		tabs,
		dismissed,
		inbox,
		contacts,
		notes,
		..
	} = open(&mut app);
	let mut ops = change(&mut app, &tabs, |tabs, cx| tabs.select(1, cx));
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 1);
	assert!(shows_only_under_back(&ops, inbox, dismissed), "{ops:#?}");
	assert!(
		props_of(&ops, contacts).contains("Reset(Hidden)"),
		"{ops:#?}"
	);

	ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(2, cx)));
	assert!(
		props_of(&ops, contacts).contains("Set(Hidden(true))"),
		"{ops:#?}"
	);
	assert!(props_of(&ops, notes).contains("Reset(Hidden)"), "{ops:#?}");
	assert!(!ops.iter().any(|op| op.starts_with("Delete")), "{ops:#?}");
}

#[test]
fn back_moves_another_tab_than_the_first_out_over_the_first_as_a_navigator_moves_a_screen() {
	let mut app = TestApp::new();
	let Opened {
		tabs,
		back,
		dismissed,
		inbox,
		notes,
		ops: opened,
		..
	} = open(&mut app);
	let mut ops = opened.clone();
	ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(2, cx)));
	assert!(props_of(&ops, back).contains("Reset(Hidden)"), "{ops:#?}");
	let moved = props_of(&ops, notes);
	for mapping in [FADE, SCALE_X, SCALE_Y] {
		assert!(moved.contains(&bind(dismissed, mapping)), "{moved}");
	}
	assert!(shows_only_under_back(&ops, inbox, dismissed), "{ops:#?}");
	assert!(
		!props_of(&ops, inbox).contains("Stops"),
		"the first tab stays where it is under the tab that back moves: {ops:#?}"
	);
	assert!(
		opened.contains(&format!(
			"CreateValue {{ value: {dismissed:?}, number: 0.0, {SETTLE}"
		)),
		"{opened:#?}"
	);
}

#[test]
fn back_at_the_root_of_another_tab_than_the_first_selects_the_first() {
	for gesture in [false, true] {
		let mut app = TestApp::new();
		let Opened {
			tabs,
			back,
			inbox,
			notes,
			..
		} = open(&mut app);
		let ops = change(&mut app, &tabs, |tabs, cx| tabs.select(2, cx));
		assert!(props_of(&ops, back).contains("Reset(Hidden)"), "{ops:#?}");

		app.back(back, gesture);
		let ops = support::ops(&mut app);
		assert_eq!(app.update(|cx| tabs.read(cx).selected()), 0);
		assert!(props_of(&ops, inbox).contains("Reset(Hidden)"), "{ops:#?}");
		assert!(
			props_of(&ops, notes).contains("Set(Hidden(true))"),
			"{ops:#?}"
		);
		assert!(
			props_of(&ops, back).contains("Set(Hidden(true))"),
			"back at the first tab is left to the system: {ops:#?}"
		);
		assert!(
			!ops.iter().any(|op| op.contains("Value {")),
			"a back that settled no value leaves it alone: {ops:#?}"
		);
	}
}

#[test]
fn a_completed_back_gesture_selects_the_first_tab_and_puts_the_tab_it_moved_out_back_unseen() {
	let mut app = TestApp::new();
	let Opened {
		tabs,
		back,
		dismissed,
		inbox,
		notes,
		..
	} = open(&mut app);
	change(&mut app, &tabs, |tabs, cx| tabs.select(2, cx));

	app.value_changed(dismissed, 1.);
	app.settled_back(back);
	let ops = support::ops(&mut app);
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 0);
	assert!(
		ops.contains(&format!("SetValue {{ value: {dismissed:?}, number: 0.0 }}")),
		"{ops:#?}"
	);
	assert!(props_of(&ops, inbox).contains("Reset(Hidden)"), "{ops:#?}");
	assert!(
		props_of(&ops, notes).contains("Set(Hidden(true))"),
		"{ops:#?}"
	);
	assert!(
		props_of(&ops, back).contains("Set(Hidden(true))"),
		"back at the first tab is left to the system: {ops:#?}"
	);
}

#[test]
fn a_cancelled_back_gesture_leaves_the_tab_selected() {
	let mut app = TestApp::new();
	let Opened {
		tabs, dismissed, ..
	} = open(&mut app);
	change(&mut app, &tabs, |tabs, cx| tabs.select(2, cx));

	app.value_changed(dismissed, 0.4);
	app.value_changed(dismissed, 0.);
	assert_eq!(support::ops(&mut app), Vec::<String>::new());
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 2);
}

#[test]
fn the_selected_tabs_navigator_takes_back_before_the_tabs_while_its_stack_has_more_than_one_screen()
{
	let mut app = TestApp::new();
	let Opened {
		tabs,
		back,
		mut ops,
		..
	} = open(&mut app);
	ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(1, cx)));
	assert!(!outranks_the_tabs(&ops, back), "{ops:#?}");

	ops.extend(push(&mut app, &tabs, 1, Page::Contact(3)));
	assert!(outranks_the_tabs(&ops, back), "{ops:#?}");

	app.update(|cx| {
		let tab = tabs.update(cx, |tabs, cx| tabs.tab(1, cx));
		tab.update(cx, Navigator::pop);
	});
	let popped = support::ops(&mut app);
	assert!(
		popped.iter().any(|op| op.contains("Reset(BackHandler)")),
		"the navigator gives up back: {popped:#?}"
	);
	assert!(!props_of(&popped, back).contains("Hidden"), "{popped:#?}");
}

#[test]
fn a_screen_that_takes_back_takes_it_before_the_tabs_however_often_the_tabs_switch() {
	let mut app = TestApp::new();
	let Opened {
		tabs,
		back,
		mut ops,
		..
	} = open_with(&mut app, |page, cx| {
		if page == Page::Contacts {
			cx.new(|_| TakesBack).into()
		} else {
			cx.new(|_| Shows(page)).into()
		}
	});
	for index in [1, 0, 1, 2, 1] {
		ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(index, cx)));
		assert!(outranks_the_tabs(&ops, back), "{ops:#?}");
	}
}

#[test]
fn a_change_to_the_stack_of_any_tab_notifies_the_tabs() {
	let mut app = TestApp::new();
	let Opened { tabs, .. } = open(&mut app);
	let notified = Rc::new(Cell::new(0));
	let _observation = app.update(|cx| {
		let notified = Rc::clone(&notified);
		cx.observe(&tabs, move |_, _| notified.set(notified.get() + 1))
	});
	push(&mut app, &tabs, 2, Page::Settings);
	assert_eq!(notified.get(), 1);
}

#[test]
fn a_deep_link_selects_the_tab_whose_stack_starts_with_the_bottom_of_its_stack_and_sets_that_stack()
{
	let mut app = TestApp::new();
	let Opened {
		tabs,
		dismissed,
		inbox,
		contacts,
		..
	} = open(&mut app);
	let mut opened = false;
	let ops = change(&mut app, &tabs, |tabs, cx| {
		opened = tabs.open(Page::Contact(3), cx);
	});
	assert!(opened);
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 1);
	assert_eq!(routes(&mut app, &tabs, 1), [
		Page::Contacts,
		Page::Contact(3)
	]);
	assert!(shows(&ops, "Contact(3)"), "{ops:#?}");
	assert!(
		props_of(&ops, contacts).contains("Reset(Hidden)"),
		"{ops:#?}"
	);
	assert!(shows_only_under_back(&ops, inbox, dismissed), "{ops:#?}");
	assert_eq!(routes(&mut app, &tabs, 0), [Page::Inbox]);
}

#[test]
fn a_deep_link_whose_stack_starts_with_no_tabs_root_changes_nothing() {
	let mut app = TestApp::new();
	let Opened { tabs, .. } = open(&mut app);
	let mut opened = true;
	let ops = change(&mut app, &tabs, |tabs, cx| {
		opened = tabs.open(Page::Settings, cx);
	});
	assert!(!opened);
	assert_eq!(ops, Vec::<String>::new());
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 0);
}

#[test]
fn each_tab_keeps_its_stack_and_its_screens_while_another_is_shown() {
	let mut app = TestApp::new();
	let Opened { tabs, inbox, .. } = open(&mut app);
	let mut ops = push(&mut app, &tabs, 0, Page::Message(7));
	ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(1, cx)));
	ops.extend(push(&mut app, &tabs, 1, Page::Contact(3)));
	ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(0, cx)));

	assert!(!ops.iter().any(|op| op.starts_with("Delete")), "{ops:#?}");
	let inbox_props = format!("SetProps {{ node: {inbox:?}, ");
	let shown = ops
		.iter()
		.rfind(|op| op.starts_with(&inbox_props))
		.is_some_and(|op| op.contains("Reset(Hidden)"));
	assert!(shown, "the inbox is shown again: {ops:#?}");
	assert_eq!(routes(&mut app, &tabs, 0), [Page::Inbox, Page::Message(7)]);
	assert_eq!(routes(&mut app, &tabs, 1), [
		Page::Contacts,
		Page::Contact(3)
	]);
}

#[test]
fn lazy_tabs_make_only_the_first_tab_at_once_and_mount_nothing_in_the_others() {
	let mut app = TestApp::new();
	let (
		Opened {
			tabs,
			contacts,
			notes,
			ops,
			..
		},
		made,
	) = open_lazy(&mut app);
	assert_eq!(*made.borrow(), [Page::Inbox]);
	assert!(shows(&ops, "Inbox"), "{ops:#?}");
	for page in ["Contacts", "Notes"] {
		assert!(!shows(&ops, page), "{ops:#?}");
	}
	for waiting in [contacts, notes] {
		let children = format!("SetChildren {{ node: {waiting:?}, ");
		assert!(!ops.iter().any(|op| op.starts_with(&children)), "{ops:#?}");
	}
	let made_tabs: Vec<bool> =
		app.update(|cx| tabs.read(cx).tabs().map(|tab| tab.is_some()).collect());
	assert_eq!(made_tabs, [true, false, false]);
}

#[test]
fn selecting_a_lazy_tab_makes_it_once_and_it_keeps_its_stack_while_another_is_shown() {
	let mut app = TestApp::new();
	let (Opened { tabs, contacts, .. }, made) = open_lazy(&mut app);
	let mut ops = change(&mut app, &tabs, |tabs, cx| tabs.select(1, cx));
	assert_eq!(*made.borrow(), [Page::Inbox, Page::Contacts]);
	assert!(shows(&ops, "Contacts"), "{ops:#?}");
	assert!(
		props_of(&ops, contacts).contains("Reset(Hidden)"),
		"{ops:#?}"
	);

	ops.extend(push(&mut app, &tabs, 1, Page::Contact(3)));
	for index in [0, 1, 0, 1] {
		ops.extend(change(&mut app, &tabs, |tabs, cx| tabs.select(index, cx)));
	}
	assert_eq!(*made.borrow(), [
		Page::Inbox,
		Page::Contacts,
		Page::Contact(3)
	]);
	assert!(!ops.iter().any(|op| op.starts_with("Delete")), "{ops:#?}");
	assert_eq!(routes(&mut app, &tabs, 1), [
		Page::Contacts,
		Page::Contact(3)
	]);
	assert!(app.update(|cx| tabs.read(cx).tabs().nth(2).flatten().is_none()));
}

#[test]
fn a_deep_link_into_a_lazy_tab_makes_the_tab_and_sets_its_stack() {
	let mut app = TestApp::new();
	let (Opened { tabs, .. }, made) = open_lazy(&mut app);
	let mut opened = false;
	let ops = change(&mut app, &tabs, |tabs, cx| {
		opened = tabs.open(Page::Contact(3), cx);
	});
	assert!(opened);
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 1);
	assert_eq!(*made.borrow(), [
		Page::Inbox,
		Page::Contacts,
		Page::Contact(3)
	]);
	assert_eq!(routes(&mut app, &tabs, 1), [
		Page::Contacts,
		Page::Contact(3)
	]);
	assert!(shows(&ops, "Contact(3)"), "{ops:#?}");
	assert!(!shows(&ops, "Notes"), "{ops:#?}");
}

#[test]
fn reaching_a_lazy_tab_makes_and_mounts_it_without_selecting_it() {
	let mut app = TestApp::new();
	let (Opened { tabs, notes, .. }, made) = open_lazy(&mut app);
	let ops = change(&mut app, &tabs, |tabs, cx| {
		tabs.tab(2, cx);
	});
	assert_eq!(*made.borrow(), [Page::Inbox, Page::Notes]);
	assert_eq!(app.update(|cx| tabs.read(cx).selected()), 0);
	assert!(shows(&ops, "Notes"), "{ops:#?}");
	assert!(!props_of(&ops, notes).contains("Reset(Hidden)"), "{ops:#?}");
}
