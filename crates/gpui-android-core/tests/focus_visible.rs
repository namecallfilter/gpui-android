//! An element shows its focus while its view has focus out of touch mode, if Android focuses it,
//! and shows its group's focus if its group is the nearest element around it that Android
//! focuses.

mod batches;

use std::ops::Range;

use batches::batches;
use gpui::android::{GroupFocusElement, NodeId, TestApp, TextInputState, overlay, text_input};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, FocusHandle, Stateful, Window, WindowOptions, div, rgb,
	uniform_list,
};

/// The background of an element while its focus is visible.
const FOCUSED_BACKGROUND: u32 = 0x47_52c4;
/// The background of a member while its group's focus is visible.
const GROUP_BACKGROUND: u32 = 0x58_65f2;
/// The background of an element while it is pressed.
const ACTIVE_BACKGROUND: u32 = 0x3b_3d44;

/// Renders whatever `build` returns.
struct Screen {
	build: fn() -> AnyElement,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)()
	}
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn() -> AnyElement) -> Entity<Screen> {
	let screen = app.update(|cx| {
		let screen = cx.new(|_| Screen { build });
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	});
	app.take_batches();
	screen
}

/// Makes `screen` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, screen: &Entity<Screen>, build: fn() -> AnyElement) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			cx.notify();
		});
	});
}

/// `member` with the background it shows while the focus of `group` is visible.
fn in_group(member: Stateful<Div>, group: &'static str) -> Stateful<Div> {
	member.group_focus(group, |style| style.bg(rgb(GROUP_BACKGROUND)))
}

/// An item that Android focuses, which is node 1, with a row in it that is node 2 and holds a
/// pill that is node 3. If `grouped`, the pill shows the focus of the item's group.
fn item(grouped: bool) -> AnyElement {
	let pill = div().id("pill");
	let pill = if grouped {
		in_group(pill, "item")
	} else {
		pill
	};
	let item = div().id("item").group("item").on_click(|_, _, _| {});
	div()
		.child(item.child(div().id("row").child(pill)))
		.into_any_element()
}

#[test]
fn an_element_that_android_focuses_is_sent_its_focus_style_in_place_of_the_default_highlight() {
	/// A button that is node 1, which also shows its press if `focused`, a scroll view that is
	/// node 2 and a list that is node 4, which Android focuses, and a label that is node 3, which
	/// it does not, all of which show their focus if `focused`.
	fn elements(focused: bool) -> AnyElement {
		let focus = |element: Stateful<Div>| {
			element.when(focused, |element| {
				element.focus_visible(|style| style.bg(rgb(FOCUSED_BACKGROUND)))
			})
		};
		let button = div()
			.id("button")
			.on_click(|_, _, _| {})
			.when(focused, |button| {
				button.active(|style| style.bg(rgb(ACTIVE_BACKGROUND)))
			});
		let list = uniform_list("list", 0, |_, _, _| Vec::<Div>::new()).when(focused, |list| {
			list.focus_visible(|style| style.bg(rgb(FOCUSED_BACKGROUND)))
		});
		div()
			.child(focus(button))
			.child(focus(div().id("scroll").overflow_y_scroll()))
			.child(focus(div().id("label")))
			.child(list)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, || elements(false));

	show(&mut app, &screen, || elements(true));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Focused([Background(Rgba(0x4752c4ff))])), \
		 Set(DefaultFocusHighlight(false)), Set(Pressed([Background(Rgba(0x3b3d44ff))]))] }",
		"SetProps { node: NodeId(2), props: [Set(Focused([Background(Rgba(0x4752c4ff))])), \
		 Set(DefaultFocusHighlight(false))] }",
		"SetProps { node: NodeId(4), props: [Set(Focused([Background(Rgba(0x4752c4ff))])), \
		 Set(DefaultFocusHighlight(false))] }",
	]]);

	show(&mut app, &screen, || elements(false));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Focused), Reset(DefaultFocusHighlight), \
		 Reset(Pressed)] }",
		"SetProps { node: NodeId(2), props: [Reset(Focused), Reset(DefaultFocusHighlight)] }",
		"SetProps { node: NodeId(4), props: [Reset(Focused), Reset(DefaultFocusHighlight)] }",
	]]);
}

#[test]
fn a_row_shows_the_focus_of_the_list_it_is_in() {
	/// A list that is node 1, with two rows that are nodes 2 and 3, which show the list's focus
	/// if `grouped`.
	fn list(grouped: bool) -> AnyElement {
		let rows = move |rows: Range<usize>, _: &mut Window, _: &mut App| {
			let row = |row| {
				let row = div().id(("row", row));
				if grouped { in_group(row, "rows") } else { row }
			};
			rows.map(row).collect::<Vec<_>>()
		};
		div()
			.child(uniform_list("rows", 2, rows).group("rows"))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, || list(false));
	app.list_range(NodeId(1), 1, 0..2);
	app.take_batches();

	show(&mut app, &screen, || list(true));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(3), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(1), props: [Set(DefaultFocusHighlight(false))] }",
	]]);
}

#[test]
fn a_member_shows_the_focus_of_the_overlay_it_is_in() {
	/// An overlay that is node 1 and Android focuses, with a pill that is node 2, which shows the
	/// overlay's focus if `grouped`.
	fn menu(grouped: bool) -> AnyElement {
		let pill = div().id("pill");
		let pill = if grouped {
			in_group(pill, "menu")
		} else {
			pill
		};
		let menu = overlay().id("menu").group("menu").on_click(|_, _, _| {});
		div().child(menu.child(pill)).into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, || menu(false));

	show(&mut app, &screen, || menu(true));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(1), props: [Set(DefaultFocusHighlight(false))] }",
	]]);
}

#[test]
fn a_member_and_the_views_between_it_and_its_group_take_the_state_of_the_group_s_view() {
	let mut app = TestApp::new();
	let screen = open(&mut app, || item(false));

	show(&mut app, &screen, || item(true));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(2), props: [Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(1), props: [Set(DefaultFocusHighlight(false))] }",
	]]);

	show(&mut app, &screen, || item(false));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Reset(Focused), Reset(DuplicatesParentState)] }",
		"SetProps { node: NodeId(2), props: [Reset(DuplicatesParentState)] }",
		"SetProps { node: NodeId(1), props: [Reset(DefaultFocusHighlight)] }",
	]]);
}

#[test]
fn a_member_that_android_focuses_shows_its_own_focus_and_not_the_group_s() {
	fn items(grouped: bool) -> AnyElement {
		let button = div().id("button").on_click(|_, _, _| {});
		let button = if grouped {
			in_group(button, "item")
		} else {
			button
		};
		let item = div().id("item").group("item").on_click(|_, _, _| {});
		div().child(item.child(button)).into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, || items(false));

	show(&mut app, &screen, || items(true));
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
fn a_member_whose_group_is_not_the_nearest_element_android_focuses_is_sent_without_the_style() {
	/// A list that Android focuses, with members of the groups `a` to `e` that `member` makes
	/// of pills. No group is the nearest element around its member that Android focuses: `a` is
	/// not focused, a button is between `b` and its member, a nearer element of `c` is not
	/// focused, a scroll view is between `d` and its member, and no element names `e`.
	fn list(member: fn(Stateful<Div>, &'static str) -> Stateful<Div>) -> AnyElement {
		let focused = |group| div().id(group).group(group).on_click(|_, _, _| {});
		let not_focused = div()
			.id("not focused")
			.group("a")
			.child(member(div().id("a"), "a"));
		let button = div().id("button").on_click(|_, _, _| {});
		let button_between = focused("b").child(button.child(member(div().id("b"), "b")));
		let inner = div().id("inner").group("c");
		let nearer_member = focused("c").child(inner.child(member(div().id("c"), "c")));
		let scroll = div().id("scroll").overflow_y_scroll();
		let scroll_between = focused("d").child(scroll.child(member(div().id("d"), "d")));
		let list = div()
			.id("list")
			.on_click(|_, _, _| {})
			.child(not_focused)
			.child(button_between)
			.child(nearer_member)
			.child(scroll_between)
			.child(member(div().id("no group"), "e"));
		div().child(list).into_any_element()
	}

	let mut app = TestApp::new();
	let screen = open(&mut app, || list(|pill, _| pill));

	show(&mut app, &screen, || list(in_group));
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

/// An item that Android focuses, with an overlay that holds a pill, and a text input. If
/// `grouped`, the pill and the text input show the focus of the item's group.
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
				input.group_focus("item", |style| style.bg(rgb(GROUP_BACKGROUND))),
			)
		} else {
			(pill, input)
		};
		let item = div().id("item").group("item").on_click(|_, _, _| {});
		div().child(item.child(overlay().child(pill)).child(input))
	}
}

#[test]
fn a_member_in_an_overlay_and_a_text_input_are_sent_without_the_group_s_focus() {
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

/// A pill of the shade given, which shows the focus of the group `item` if `grouped`, with how
/// many times it was rendered.
struct Pill {
	shade: u32,
	grouped: bool,
	renders: usize,
}

impl Render for Pill {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		let pill = div().id("pill").bg(rgb(self.shade));
		if self.grouped {
			in_group(pill, "item")
		} else {
			pill
		}
	}
}

/// An item that is node 1, which Android focuses if `focused` as it tracks `handle` then, with the
/// view of a pill in it whose node is node 2, and its label after the pill.
struct Item {
	focused: bool,
	handle: FocusHandle,
	label: &'static str,
	pill: Entity<Pill>,
}

impl Render for Item {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let item = div().id("item").group("item");
		let item = item.when(self.focused, |item| item.track_focus(&self.handle));
		div().child(item.child(self.pill.clone()).child(self.label))
	}
}

/// Opens a window on an item with a pill, and drops the batch that creates it.
fn open_item(app: &mut TestApp) -> (Entity<Item>, Entity<Pill>) {
	let (item, pill) = app.update(|cx| {
		let pill = cx.new(|_| Pill {
			shade: 0x33_3333,
			grouped: true,
			renders: 0,
		});
		let item = cx.new(|cx| Item {
			focused: true,
			handle: cx.focus_handle(),
			label: "Home",
			pill: pill.clone(),
		});
		let root = item.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(item, pill)
	});
	app.take_batches();
	(item, pill)
}

#[test]
fn a_render_of_the_group_that_leaves_it_focused_leaves_a_member_s_view_and_its_state_as_they_are() {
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
fn a_member_in_a_view_rendered_on_its_own_keeps_the_group_s_focus() {
	let mut app = TestApp::new();
	let (_item, pill) = open_item(&mut app);

	app.update(|cx| {
		pill.update(cx, |pill, cx| {
			pill.shade = 0x44_4444;
			cx.notify();
		});
	});

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Background(Rgba(0x444444ff)))] }"
	]]);
}

#[test]
fn a_member_in_a_view_left_as_it_is_follows_its_group_out_of_and_back_into_being_focused() {
	let mut app = TestApp::new();
	let (item, _pill) = open_item(&mut app);

	let focused = |app: &mut TestApp, focused| {
		app.update(|cx| {
			item.update(cx, |item, cx| {
				item.focused = focused;
				cx.notify();
			});
		});
	};

	focused(&mut app, false);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Focusable), Reset(DefaultFocusHighlight)] }",
		"SetProps { node: NodeId(2), props: [Reset(Focused), Reset(DuplicatesParentState)] }",
	]]);

	focused(&mut app, true);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Focusable(true))] }",
		"SetProps { node: NodeId(2), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(1), props: [Set(DefaultFocusHighlight(false))] }",
	]]);
}

#[test]
fn a_member_in_a_view_rendered_on_its_own_takes_its_group_s_highlight_and_gives_it_back() {
	let mut app = TestApp::new();
	let (_item, pill) = open_item(&mut app);

	let grouped = |app: &mut TestApp, grouped| {
		app.update(|cx| {
			pill.update(cx, |pill, cx| {
				pill.grouped = grouped;
				cx.notify();
			});
		});
	};

	grouped(&mut app, false);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Reset(Focused), Reset(DuplicatesParentState)] }",
		"SetProps { node: NodeId(1), props: [Reset(DefaultFocusHighlight)] }",
	]]);

	grouped(&mut app, true);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Focused([Background(Rgba(0x5865f2ff))])), \
		 Set(DuplicatesParentState(true))] }",
		"SetProps { node: NodeId(1), props: [Set(DefaultFocusHighlight(false))] }",
	]]);
}
