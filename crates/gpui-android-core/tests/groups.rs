//! An element shows its group's press where Android presses it with its group: where it is no
//! click target, and its group is the nearest click target around it.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{NodeId, RippleElement, TestApp, TextInputState, overlay, text_input};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Div, Entity, FocusHandle, Stateful, Window, WindowOptions, div,
	rgb, rgba,
};

/// The background of a member while its group is pressed.
const GROUP_BACKGROUND: u32 = 0x47_52c4;
/// The ripple of a member while its group is pressed.
const GROUP_RIPPLE: u32 = 0x0000_0080;

/// Renders whatever `build` returns and keeps what its listeners log.
struct Screen {
	build: fn(&mut Context<Screen>) -> AnyElement,
	log: Vec<&'static str>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A listener that logs `name`.
fn log(
	name: &'static str, cx: &Context<Screen>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |screen, _, _, _| screen.log.push(name))
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Screen>) -> AnyElement) -> Entity<Screen> {
	let screen = app.update(|cx| {
		let screen = cx.new(|_| Screen {
			build,
			log: Vec::new(),
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	});
	app.take_batches();
	screen
}

/// Makes `screen` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn(&mut Context<Screen>) -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, screen: &Entity<Screen>) -> Vec<&'static str> {
	app.update(|cx| screen.update(cx, |screen, _| mem::take(&mut screen.log)))
}

/// `member` with the background and the ripple it shows while `group` is pressed.
fn in_group(member: Stateful<Div>, group: &'static str) -> Stateful<Div> {
	member
		.group_active(group, |style| style.bg(rgb(GROUP_BACKGROUND)))
		.group_ripple(group, rgba(GROUP_RIPPLE))
}

/// An item that is node 1, with a pill in it that is node 2.
fn item_with_a_pill(_cx: &mut Context<Screen>) -> AnyElement {
	div()
		.child(div().id("item").child(div().id("pill")))
		.into_any_element()
}

#[test]
fn a_member_of_the_group_around_it_is_sent_the_group_feedback_and_left_unclickable() {
	fn grouped(cx: &mut Context<Screen>) -> AnyElement {
		let pill = in_group(div().id("pill"), "item");
		let item = div().id("item").group("item").on_click(log("item", cx));
		div().child(item.child(pill)).into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, item_with_a_pill);

	show(&mut app, &screen, grouped);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true))] }",
		"SetProps { node: NodeId(2), props: [Set(Pressed([Background(Rgba(0x4752c4ff))])), \
		 Set(Ripple(Some(Rgba(0x00000080))))] }",
	]]);
}

#[test]
fn a_member_with_click_listeners_of_its_own_shows_its_own_press_and_its_click_reaches_the_group() {
	fn grouped(cx: &mut Context<Screen>) -> AnyElement {
		let pill = in_group(div().id("pill"), "item").on_click(log("pill", cx));
		let item = div().id("item").group("item").on_click(log("item", cx));
		div().child(item.child(pill)).into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, item_with_a_pill);

	show(&mut app, &screen, grouped);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true))] }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true))] }",
	]]);

	app.click(NodeId(2));
	assert_eq!(logged(&mut app, &screen), ["pill", "item"]);
}

#[test]
fn a_member_with_feedback_of_its_own_shows_its_own_press_and_not_the_group_s() {
	/// An item that is node 1, with pills in it that are nodes 2 and 3.
	fn plain(_cx: &mut Context<Screen>) -> AnyElement {
		let item = div().id("item");
		div()
			.child(item.child(div().id("active")).child(div().id("ripple")))
			.into_any_element()
	}

	fn grouped(cx: &mut Context<Screen>) -> AnyElement {
		let active = in_group(div().id("active"), "item").active(|style| style.bg(rgb(0x58_65f2)));
		let ripple = in_group(div().id("ripple"), "item").ripple(rgba(0xffff_ff40));
		let item = div().id("item").group("item").on_click(log("item", cx));
		div()
			.child(item.child(active).child(ripple))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, plain);

	show(&mut app, &screen, grouped);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true))] }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true)), \
		 Set(Pressed([Background(Rgba(0x5865f2ff))]))] }",
		"SetProps { node: NodeId(3), props: [Set(Clickable(true)), \
		 Set(Ripple(Some(Rgba(0xffffff40))))] }",
	]]);
}

#[test]
fn a_member_whose_group_is_not_the_nearest_click_target_around_it_is_sent_without_the_feedback() {
	/// A list that is a click target, with members of the groups `a` to `d` that `member` makes
	/// of pills. No group is the nearest click target around its member: `a` is not clickable, a
	/// button is between `b` and its member, a nearer element of `c` is not clickable, and no
	/// element names `d`.
	fn list(
		cx: &mut Context<Screen>, member: fn(Stateful<Div>, &'static str) -> Stateful<Div>,
	) -> AnyElement {
		let not_clickable = div()
			.id("not clickable")
			.group("a")
			.child(member(div().id("a"), "a"));
		let click_target_between = div()
			.id("click target between")
			.group("b")
			.on_click(log("b", cx))
			.child(
				div()
					.id("button")
					.on_click(log("button", cx))
					.child(member(div().id("b"), "b")),
			);
		let nearer_member_of_the_group = div()
			.id("nearer member of the group")
			.group("c")
			.on_click(log("c", cx))
			.child(
				div()
					.id("inner")
					.group("c")
					.child(member(div().id("c"), "c")),
			);
		let list = div()
			.id("list")
			.on_click(log("list", cx))
			.child(not_clickable)
			.child(click_target_between)
			.child(nearer_member_of_the_group)
			.child(member(div().id("no group"), "d"));
		div().child(list).into_any_element()
	}

	fn plain(cx: &mut Context<Screen>) -> AnyElement {
		list(cx, |pill, _| pill)
	}

	fn grouped(cx: &mut Context<Screen>) -> AnyElement {
		list(cx, in_group)
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, plain);

	show(&mut app, &screen, grouped);
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

/// An item that is a click target, with an overlay that holds a pill, and a text input. If
/// `grouped`, the pill and the text input give feedback for the item's group.
struct Boundaries {
	input: Entity<TextInputState>,
	grouped: bool,
}

impl Render for Boundaries {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let pill = div().id("pill");
		let input = text_input(&self.input);
		let (pill, input) = if self.grouped {
			(
				in_group(pill, "item"),
				input.group_ripple("item", rgba(GROUP_RIPPLE)),
			)
		} else {
			(pill, input)
		};
		let item = div().id("item").group("item").on_click(|_, _, _| {});
		div().child(item.child(overlay().child(pill)).child(input))
	}
}

#[test]
fn a_member_in_an_overlay_and_a_text_input_are_sent_without_the_group_feedback() {
	let mut app = TestApp::new();
	let boundaries = app.update(|cx| {
		let input = cx.new(TextInputState::new);
		let boundaries = cx.new(|_| Boundaries {
			input,
			grouped: false,
		});
		let root = boundaries.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		boundaries
	});
	app.take_batches();

	app.update(|cx| {
		boundaries.update(cx, |boundaries, cx| {
			boundaries.grouped = true;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

/// A pill of the shade given, which shows the press of the group `item`, with how many times it
/// was rendered.
struct Pill {
	shade: u32,
	renders: usize,
}

impl Render for Pill {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		in_group(div().id("pill"), "item").bg(rgb(self.shade))
	}
}

/// An item that is node 1, which is a click target if `clickable`, with the view of a pill in it
/// whose node is node 2, and its label after the pill.
struct Item {
	clickable: bool,
	label: &'static str,
	pill: Entity<Pill>,
}

impl Render for Item {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let item = div().id("item").group("item");
		let item = item.when(self.clickable, |item| item.on_click(|_, _, _| {}));
		div().child(item.child(self.pill.clone()).child(self.label))
	}
}

/// Opens a window on the view that `make` makes around a pill, and drops the batch that creates
/// it.
fn open_around_pill<V: Render>(
	app: &mut TestApp, make: impl FnOnce(Entity<Pill>, &mut App) -> V,
) -> (Entity<V>, Entity<Pill>) {
	let (root, pill) = app.update(|cx| {
		let pill = cx.new(|_| Pill {
			shade: 0x58_65f2,
			renders: 0,
		});
		let root = cx.new(|cx| make(pill.clone(), cx));
		let shown = root.clone();
		cx.open_window(WindowOptions::default(), |_, _| shown)
			.expect("the app has no window yet");
		(root, pill)
	});
	app.take_batches();
	(root, pill)
}

/// Opens a window on an item with a pill, and drops the batch that creates it.
fn open_item(app: &mut TestApp) -> (Entity<Item>, Entity<Pill>) {
	open_around_pill(app, |pill, _| Item {
		clickable: true,
		label: "Home",
		pill,
	})
}

#[test]
fn a_member_in_a_view_rendered_on_its_own_keeps_the_group_feedback() {
	let mut app = TestApp::new();
	let (_item, pill) = open_item(&mut app);

	app.update(|cx| {
		pill.update(cx, |pill, cx| {
			pill.shade = 0x33_3333;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Background(Rgba(0x333333ff)))] }"
	]]);
}

#[test]
fn a_render_of_the_group_that_leaves_it_the_click_target_leaves_a_member_s_view_as_it_is() {
	let mut app = TestApp::new();
	let (item, pill) = open_item(&mut app);
	let renders = |app: &mut TestApp| app.update(|cx| pill.read(cx).renders);
	let rendered = renders(&mut app);

	app.update(|cx| {
		item.update(cx, |item, cx| {
			item.label = "Home, 1 new";
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		r#"SetProps { node: NodeId(3), props: [Set(Text("Home, 1 new"))] }"#
	]]);
	assert_eq!(
		renders(&mut app),
		rendered,
		"the pill's view is rendered again"
	);
}

#[test]
fn a_member_in_a_view_left_as_it_is_follows_its_group_out_of_and_back_into_being_a_click_target() {
	let mut app = TestApp::new();
	let (item, _pill) = open_item(&mut app);

	let clickable = |app: &mut TestApp, clickable| {
		app.update(|cx| {
			item.update(cx, |item, cx| {
				item.clickable = clickable;
				cx.notify();
			});
		});
	};

	clickable(&mut app, false);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Clickable)] }",
		"SetProps { node: NodeId(2), props: [Reset(Pressed), Reset(Ripple)] }",
	]]);

	clickable(&mut app, true);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true))] }",
		"SetProps { node: NodeId(2), props: [Set(Pressed([Background(Rgba(0x4752c4ff))])), \
		 Set(Ripple(Some(Rgba(0x00000080))))] }",
	]]);
}

/// An item that is node 1, which Android focuses as it tracks `handle` and presses as a click
/// target if `clickable`, with the view of a pill in it whose node is node 2.
struct FocusableItem {
	clickable: bool,
	handle: FocusHandle,
	pill: Entity<Pill>,
}

impl Render for FocusableItem {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let item = div().id("item").group("item").track_focus(&self.handle);
		let item = item.when(self.clickable, |item| item.on_click(|_, _, _| {}));
		div().child(item.child(self.pill.clone()))
	}
}

#[test]
fn a_member_in_a_view_left_as_it_is_follows_its_focusable_group_out_of_being_a_click_target() {
	let mut app = TestApp::new();
	let (item, _pill) = open_around_pill(&mut app, |pill, cx| FocusableItem {
		clickable: true,
		handle: cx.focus_handle(),
		pill,
	});

	app.update(|cx| {
		item.update(cx, |item, cx| {
			item.clickable = false;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Clickable)] }",
		"SetProps { node: NodeId(2), props: [Reset(Pressed), Reset(Ripple)] }",
	]]);
}

/// An item that is a click target, with an overlay in it that holds the view of a pill, whose
/// node is node 3.
struct OverlaidItem {
	pill: Entity<Pill>,
}

impl Render for OverlaidItem {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let item = div().id("item").group("item").on_click(|_, _, _| {});
		div().child(item.child(overlay().child(self.pill.clone())))
	}
}

#[test]
fn a_member_in_a_view_rendered_on_its_own_in_an_overlay_is_still_sent_without_the_group_feedback() {
	let mut app = TestApp::new();
	let (_item, pill) = open_around_pill(&mut app, |pill, _| OverlaidItem { pill });

	app.update(|cx| {
		pill.update(cx, |pill, cx| {
			pill.shade = 0x33_3333;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Background(Rgba(0x333333ff)))] }"
	]]);
}
