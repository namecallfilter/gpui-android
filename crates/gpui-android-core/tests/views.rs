//! A view is an element. It is rendered again when an entity its last render read or updated
//! notifies, or the text style it inherits changes, and until then it keeps what it shows.

mod batches;

use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::mem;
use std::rc::Rc;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, Environment, HostEvent, NodeId, PointerPhase, TestApp,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, AnyView, App, ClickEvent, Div, Empty, Entity, MouseButton, MouseDownEvent,
	ScrollHandle, Stateful, Window, WindowOptions, div, point, px, rgb, uniform_list,
};

/// The names of the views that rendered and of the listeners that ran, in that order.
type Log = Rc<RefCell<Vec<&'static str>>>;

type Build = Box<dyn Fn(&mut Context<View>) -> AnyElement>;

/// Renders whatever `build` returns, and logs its name each time.
struct View {
	name: &'static str,
	build: Build,
	log: Log,
}

impl Render for View {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.log.borrow_mut().push(self.name);
		(self.build)(cx)
	}
}

fn view(
	cx: &mut App, name: &'static str, log: &Log,
	build: impl Fn(&mut Context<View>) -> AnyElement + 'static,
) -> Entity<View> {
	cx.new(|_| View {
		name,
		build: Box::new(build),
		log: Rc::clone(log),
	})
}

/// A view that shows `text` in a container.
fn label(cx: &mut App, name: &'static str, log: &Log, text: &'static str) -> Entity<View> {
	view(cx, name, log, move |_| div().child(text).into_any_element())
}

/// Opens a window on `root`, and drops the batch that creates it and the log of its renders.
fn open(app: &mut TestApp, log: &Log, root: &Entity<View>) {
	let root = root.clone();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
	});
	app.take_batches();
	log.borrow_mut().clear();
}

/// Makes `view` render what `build` returns and notifies it, in a turn of its own.
fn show(
	app: &mut TestApp, view: &Entity<View>,
	build: impl Fn(&mut Context<View>) -> AnyElement + 'static,
) {
	app.update(|cx| {
		view.update(cx, |view, cx| {
			view.build = Box::new(build);
			cx.notify();
		});
	});
}

fn notify<T: 'static>(app: &mut TestApp, entity: &Entity<T>) {
	app.update(|cx| entity.update(cx, |_, cx| cx.notify()));
}

/// What was logged since the last call.
fn logged(log: &Log) -> Vec<&'static str> {
	mem::take(&mut log.borrow_mut())
}

/// A listener that logs `name`.
fn log_event<E>(name: &'static str, log: &Log) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	let log = Rc::clone(log);
	move |_, _, _| log.borrow_mut().push(name)
}

fn applied(seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(seq),
	}
}

/// A page that is node 0, with a title in node 1 and then `children`, each a container with its
/// text in the node after it.
fn page(title: &'static str, children: &[&Entity<View>]) -> AnyElement {
	div()
		.child(title)
		.children(children.iter().map(|&child| child.clone()))
		.into_any_element()
}

/// Opens a window on a page that shows the labels `a` and `b`, in the nodes 2 to 5.
fn open_page(app: &mut TestApp, log: &Log) -> [Entity<View>; 3] {
	let views = app.update(|cx| {
		let a = label(cx, "a", log, "a");
		let b = label(cx, "b", log, "b");
		let children = [a.clone(), b.clone()];
		let root = view(cx, "page", log, move |_| {
			page("title", &[&children[0], &children[1]])
		});
		[root, a, b]
	});
	open(app, log, &views[0]);
	views
}

#[test]
fn a_view_is_shown_where_the_view_around_it_puts_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	app.update(|cx| {
		let child = label(cx, "child", &log, "child");
		let root = view(cx, "root", &log, move |_| page("title", &[&child]));
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
	});

	assert_eq!(logged(&log), ["root", "child"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"title\"))] }",
		"Create { node: NodeId(2), kind: Container }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"child\"))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
fn a_view_inside_a_view_inside_a_view_is_shown_and_is_rendered_again_alone() {
	let mut app = TestApp::new();
	let log = Log::default();
	let innermost = app.update(|cx| {
		let innermost = label(cx, "innermost", &log, "innermost");
		let shown = innermost.clone();
		let inner = view(cx, "inner", &log, move |_| {
			div().child(shown.clone()).into_any_element()
		});
		let root = view(cx, "root", &log, move |_| {
			div().child(inner.clone()).into_any_element()
		});
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		innermost
	});
	assert_eq!(logged(&log), ["root", "inner", "innermost"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"Create { node: NodeId(2), kind: Container }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"innermost\"))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	show(&mut app, &innermost, |_| {
		div().child("changed").into_any_element()
	});

	assert_eq!(logged(&log), ["innermost"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"changed\"))] }"
	]]);
}

#[test]
fn a_view_that_notifies_is_rendered_again_and_the_views_around_it_are_not() {
	let mut app = TestApp::new();
	let log = Log::default();
	let [_root, a, _b] = open_page(&mut app, &log);

	show(&mut app, &a, |_| div().child("changed").into_any_element());

	assert_eq!(
		logged(&log),
		["a"],
		"neither the page around the view nor the view beside it notified"
	);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"changed\"))] }"
	]]);
}

#[test]
fn a_view_is_kept_when_the_view_around_it_is_rendered_again() {
	let mut app = TestApp::new();
	let log = Log::default();
	let [root, a, b] = open_page(&mut app, &log);

	show(&mut app, &root, move |_| page("changed", &[&a, &b]));

	assert_eq!(logged(&log), ["page"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"changed\"))] }"
	]]);
}

/// A view that shows the number in `model`, which it reads each time it renders.
fn reader(cx: &mut App, name: &'static str, log: &Log, model: &Entity<u32>) -> Entity<View> {
	let model = model.clone();
	view(cx, name, log, move |cx| {
		div().child(model.read(cx).to_string()).into_any_element()
	})
}

fn set(app: &mut TestApp, model: &Entity<u32>, value: u32) {
	app.update(|cx| {
		model.update(cx, |model, cx| {
			*model = value;
			cx.notify();
		});
	});
}

#[test]
fn a_view_is_rendered_again_when_an_entity_that_its_render_read_notifies() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, model, unread) = app.update(|cx| {
		let model = cx.new(|_| 1_u32);
		let unread = cx.new(|_| 1_u32);
		let reader = reader(cx, "reader", &log, &model);
		let other = label(cx, "other", &log, "other");
		let root = view(cx, "page", &log, move |_| page("title", &[&reader, &other]));
		(root, model, unread)
	});
	open(&mut app, &log, &root);

	set(&mut app, &model, 2);
	assert_eq!(
		logged(&log),
		["reader"],
		"the page did not read the model: the view inside it did"
	);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"2\"))] }"
	]]);

	set(&mut app, &unread, 2);
	assert_eq!(logged(&log), [""; 0], "no view read that entity");
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
fn a_view_is_rendered_again_when_an_entity_that_its_render_only_updated_notifies() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, model) = app.update(|cx| {
		let model = cx.new(|_| 41_u32);
		let updated = model.clone();
		let root = view(cx, "root", &log, move |cx| {
			let value = updated.update(cx, |value, _| *value);
			div().child(value.to_string()).into_any_element()
		});
		(root, model)
	});
	open(&mut app, &log, &root);

	set(&mut app, &model, 42);

	assert_eq!(logged(&log), ["root"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"42\"))] }"
	]]);
}

#[test]
fn what_a_view_read_is_remembered_while_the_view_is_kept() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, reader, model) = app.update(|cx| {
		let model = cx.new(|_| 1_u32);
		let reader = reader(cx, "reader", &log, &model);
		let shown = reader.clone();
		let root = view(cx, "page", &log, move |_| page("title", &[&shown]));
		(root, reader, model)
	});
	open(&mut app, &log, &root);
	show(&mut app, &root, move |_| page("changed", &[&reader]));
	assert_eq!(logged(&log), ["page"]);

	set(&mut app, &model, 2);

	assert_eq!(logged(&log), ["reader"]);
}

#[derive(IntoElement)]
struct Number {
	model: Entity<u32>,
}

impl RenderOnce for Number {
	fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
		self.model.read(cx).to_string()
	}
}

#[test]
fn a_view_is_rendered_again_when_an_entity_that_a_component_in_it_read_notifies() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, model) = app.update(|cx| {
		let model = cx.new(|_| 1_u32);
		let shown = model.clone();
		let reader = view(cx, "reader", &log, move |_| {
			let number = Number {
				model: shown.clone(),
			};
			div().child(div().child(number)).into_any_element()
		});
		let root = view(cx, "page", &log, move |_| page("title", &[&reader]));
		(root, model)
	});
	open(&mut app, &log, &root);

	set(&mut app, &model, 2);

	assert_eq!(logged(&log), ["reader"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(4), props: [Set(Text(\"2\"))] }"
	]]);
}

/// A card that is node 0 around a view whose button is node 1, each with a listener for a click
/// and one for a mouse that goes down.
fn open_button_in_a_card(app: &mut TestApp, log: &Log) -> (Entity<View>, Entity<View>) {
	let views = app.update(|cx| {
		let listeners = Rc::clone(log);
		let button = view(cx, "button", log, move |_| {
			div()
				.id("button")
				.on_click(log_event::<ClickEvent>("button clicked", &listeners))
				.on_mouse_down(
					MouseButton::Left,
					log_event::<MouseDownEvent>("button down", &listeners),
				)
				.into_any_element()
		});
		let (listeners, shown) = (Rc::clone(log), button.clone());
		let card = view(cx, "card", log, move |_| {
			card(&listeners, &shown, "card clicked", "card down").into_any_element()
		});
		(card, button)
	});
	open(app, log, &views.0);
	views
}

/// A card around `button` whose listeners log `clicked` and `down`.
fn card(
	log: &Log, button: &Entity<View>, clicked: &'static str, down: &'static str,
) -> Stateful<Div> {
	div()
		.id("card")
		.on_click(log_event::<ClickEvent>(clicked, log))
		.on_mouse_down(MouseButton::Left, log_event::<MouseDownEvent>(down, log))
		.child(button.clone())
}

#[test]
fn the_listeners_of_a_view_that_is_kept_still_run_and_then_those_now_around_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (card_view, button) = open_button_in_a_card(&mut app, &log);
	let listeners = Rc::clone(&log);
	show(&mut app, &card_view, move |_| {
		card(&listeners, &button, "new card clicked", "new card down").into_any_element()
	});
	assert_eq!(logged(&log), ["card"], "the button's view is kept");
	assert_eq!(batches(&mut app), [[""; 0]; 0]);

	app.click(NodeId(1));
	assert_eq!(logged(&log), ["button clicked", "new card clicked"]);

	app.pointer(Some(NodeId(1)), PointerPhase::Down, 1., 1.);
	assert_eq!(logged(&log), ["button down", "new card down"]);
}

#[test]
fn an_event_on_the_batch_before_reaches_a_view_that_is_kept_and_the_listeners_around_it_then() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (card_view, button) = open_button_in_a_card(&mut app, &log);
	app.hold_acknowledgements();
	let listeners = Rc::clone(&log);
	show(&mut app, &card_view, move |_| {
		card(&listeners, &button, "new card clicked", "new card down")
			.bg(rgb(0x58_65f2))
			.into_any_element()
	});
	assert_eq!(logged(&log), ["card"], "the button's view is kept");
	assert_eq!(
		batches(&mut app),
		[["SetProps { node: NodeId(0), props: [Set(Background(Rgba(0x5865f2ff)))] }"]],
		"the host has been sent the card's background and still shows the card without it"
	);

	app.click(NodeId(1));
	assert_eq!(logged(&log), ["button clicked", "card clicked"]);
	app.pointer(Some(NodeId(1)), PointerPhase::Down, 1., 1.);
	assert_eq!(logged(&log), ["button down", "card down"]);

	app.send(applied(2));
	app.click(NodeId(1));
	assert_eq!(logged(&log), ["button clicked", "new card clicked"]);
	app.pointer(Some(NodeId(1)), PointerPhase::Down, 1., 1.);
	assert_eq!(logged(&log), ["button down", "new card down"]);
}

#[test]
fn a_click_in_a_view_that_is_kept_reaches_the_listeners_around_it_in_that_view() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, framed) = app.update(|cx| {
		let listeners = Rc::clone(&log);
		let framed = view(cx, "framed", &log, move |_| {
			let button = div()
				.id("button")
				.on_click(log_event::<ClickEvent>("button clicked", &listeners));
			div()
				.id("frame")
				.on_click(log_event::<ClickEvent>("frame clicked", &listeners))
				.child(button)
				.into_any_element()
		});
		let shown = framed.clone();
		let root = view(cx, "page", &log, move |_| page("title", &[&shown]));
		(root, framed)
	});
	open(&mut app, &log, &root);
	show(&mut app, &root, move |_| page("changed", &[&framed]));
	assert_eq!(logged(&log), ["page"], "the frame's view is kept");

	app.click(NodeId(3));

	assert_eq!(logged(&log), ["button clicked", "frame clicked"]);
}

#[test]
fn a_view_that_is_not_notified_shows_the_text_style_that_the_view_around_it_now_gives_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, child) = app.update(|cx| {
		let child = label(cx, "child", &log, "child");
		let shown = child.clone();
		let root = view(cx, "root", &log, move |_| {
			div()
				.text_color(rgb(0x11_2233))
				.child(shown.clone())
				.into_any_element()
		});
		(root, child)
	});
	open(&mut app, &log, &root);

	show(&mut app, &root, move |_| {
		div()
			.text_color(rgb(0x44_5566))
			.child(child.clone())
			.into_any_element()
	});

	assert_eq!(logged(&log), ["root", "child"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(TextColor(Rgba(0x445566ff)))] }"
	]]);
}

#[test]
fn a_host_that_attaches_later_is_sent_the_views_as_they_are_and_none_is_rendered_for_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let [root, a, b] = open_page(&mut app, &log);
	let shown = [a.clone(), b];
	show(&mut app, &root, move |_| {
		div()
			.child(shown[1].clone())
			.child(shown[0].clone())
			.into_any_element()
	});
	assert_eq!(logged(&log), ["page"]);
	app.take_batches();

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});

	assert_eq!(logged(&log), [""; 0]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"b\"))] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"Create { node: NodeId(3), kind: Container }",
		"Create { node: NodeId(4), kind: Text }",
		"SetProps { node: NodeId(4), props: [Set(Text(\"a\"))] }",
		"SetChildren { node: NodeId(3), children: [NodeId(4)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(3)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	show(&mut app, &a, |_| div().child("changed").into_any_element());
	assert_eq!(
		logged(&log),
		["a"],
		"the views are known by the nodes the new host was sent"
	);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(4), props: [Set(Text(\"changed\"))] }"
	]]);
}

#[test]
fn a_view_that_leaves_the_tree_is_released_at_the_end_of_that_turn() {
	let mut app = TestApp::new();
	let log = Log::default();
	let released = Rc::new(Cell::new(false));
	let (root, child) = app.update(|cx| {
		let child = label(cx, "child", &log, "child");
		let was_released = Rc::clone(&released);
		cx.observe_release(&child, move |_, _| was_released.set(true))
			.detach();
		let shown = child.clone();
		let root = view(cx, "root", &log, move |_| page("title", &[&shown]));
		(root, child)
	});
	open(&mut app, &log, &root);
	app.hold_acknowledgements();
	show(&mut app, &root, move |_| page("changed", &[&child]));
	app.take_batches();
	show(&mut app, &root, |_| page("changed again", &[]));
	assert!(
		!released.get(),
		"the tree still shows the view: the render without it waits for the host"
	);

	app.send(applied(2));

	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"changed again\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"Delete { node: NodeId(2) }",
		"Delete { node: NodeId(3) }",
	]]);
	assert!(released.get(), "the tree held the last handle to the view");
}

#[test]
fn a_view_that_is_shown_twice_is_rendered_again_in_both_places() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, twice) = app.update(|cx| {
		let twice = label(cx, "twice", &log, "twice");
		let shown = twice.clone();
		let root = view(cx, "page", &log, move |_| page("title", &[&shown, &shown]));
		(root, twice)
	});
	open(&mut app, &log, &root);

	show(&mut app, &twice, |_| {
		div().child("changed").into_any_element()
	});

	assert_eq!(logged(&log), ["twice", "twice"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"changed\"))] }",
		"SetProps { node: NodeId(5), props: [Set(Text(\"changed\"))] }",
	]]);
}

#[test]
fn views_that_change_places_keep_their_nodes_and_are_not_rendered() {
	let mut app = TestApp::new();
	let log = Log::default();
	let [root, a, b] = open_page(&mut app, &log);

	show(&mut app, &root, move |_| page("title", &[&b, &a]));

	assert_eq!(logged(&log), ["page"]);
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(4), NodeId(2)] }"
	]]);
}

#[test]
fn a_view_that_renders_a_view_shares_its_node_and_each_is_rendered_again_alone() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (outer, inner) = app.update(|cx| {
		let inner = label(cx, "inner", &log, "inner");
		let shown = inner.clone();
		let outer = view(cx, "outer", &log, move |_| shown.clone().into_any_element());
		let root = outer.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(outer, inner)
	});
	assert_eq!(logged(&log), ["outer", "inner"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"inner\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	show(&mut app, &inner, |_| {
		div().child("changed").into_any_element()
	});
	assert_eq!(logged(&log), ["inner"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"changed\"))] }"
	]]);

	notify(&mut app, &outer);
	assert_eq!(logged(&log), ["outer"]);
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
fn each_of_two_views_that_share_a_node_in_a_view_that_is_kept_is_rendered_again_alone() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, outer, inner) = app.update(|cx| {
		let inner = label(cx, "inner", &log, "inner");
		let shown = inner.clone();
		let outer = view(cx, "outer", &log, move |_| shown.clone().into_any_element());
		let child = outer.clone();
		let root = view(cx, "page", &log, move |_| page("title", &[&child]));
		(root, outer, inner)
	});
	open(&mut app, &log, &root);

	show(&mut app, &inner, |_| {
		div().child("changed").into_any_element()
	});
	assert_eq!(logged(&log), ["inner"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(3), props: [Set(Text(\"changed\"))] }"
	]]);

	notify(&mut app, &outer);
	assert_eq!(logged(&log), ["outer"]);
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
fn a_view_that_renders_another_view_than_before_shows_that_view_in_the_same_node() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (outer, second) = app.update(|cx| {
		let first = label(cx, "first", &log, "first");
		let second = label(cx, "second", &log, "second");
		let outer = view(cx, "outer", &log, move |_| first.clone().into_any_element());
		(outer, second)
	});
	open(&mut app, &log, &outer);

	show(&mut app, &outer, move |_| second.clone().into_any_element());

	assert_eq!(logged(&log), ["outer", "second"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Text(\"second\"))] }"
	]]);
}

#[test]
fn a_view_keeps_its_place_when_another_view_takes_the_place_of_the_one_that_rendered_it() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, second) = app.update(|cx| {
		let inner = label(cx, "inner", &log, "inner");
		let rendered = inner.clone();
		let first = view(cx, "first", &log, move |_| {
			rendered.clone().into_any_element()
		});
		let second = view(cx, "second", &log, move |_| {
			inner.clone().into_any_element()
		});
		let root = view(cx, "root", &log, move |_| first.clone().into_any_element());
		(root, second)
	});
	open(&mut app, &log, &root);

	show(&mut app, &root, move |_| second.clone().into_any_element());

	assert_eq!(
		logged(&log),
		["root", "second"],
		"the inner view is in the node it was in"
	);
	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "used a entity with the wrong context")]
fn a_view_of_another_app_is_not_shown() {
	let log = Log::default();
	let mut other = TestApp::new();
	let theirs = other.update(|cx| label(cx, "theirs", &log, "theirs"));
	let mut app = TestApp::new();
	let root = app.update(|cx| {
		// The root has another id than the view of the other app, which has that of this label.
		let ours = label(cx, "ours", &log, "ours");
		view(cx, "root", &log, move |_| page("title", &[&ours, &theirs]))
	});

	open(&mut app, &log, &root);
}

#[test]
fn a_scroll_that_moves_a_handle_renders_again_the_view_that_gave_it_to_its_element() {
	let mut app = TestApp::new();
	let log = Log::default();
	let handle = ScrollHandle::new();
	let root = app.update(|cx| {
		let tracking = handle.clone();
		let list = view(cx, "list", &log, move |_| {
			let list = div().id("list").overflow_y_scroll();
			div().child(list.track_scroll(&tracking)).into_any_element()
		});
		view(cx, "root", &log, move |_| page("title", &[&list]))
	});
	open(&mut app, &log, &root);

	app.scroll(NodeId(3), 0., 120.);

	assert_eq!(handle.offset(), point(px(0.), px(-120.)));
	assert_eq!(
		logged(&log),
		["list"],
		"the element that scrolls is inside another element of the view"
	);
}

#[test]
fn a_view_that_renders_another_kind_of_element_replaces_its_node_in_a_view_that_is_kept() {
	let mut app = TestApp::new();
	let log = Log::default();
	let [_root, a, _b] = open_page(&mut app, &log);

	show(&mut app, &a, |_| "only text".into_any_element());

	assert_eq!(logged(&log), ["a"]);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(6), kind: Text }",
		"SetProps { node: NodeId(6), props: [Set(Text(\"only text\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(6), NodeId(4)] }",
		"Delete { node: NodeId(2) }",
		"Delete { node: NodeId(3) }",
	]]);

	show(&mut app, &a, |_| "other text".into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(6), props: [Set(Text(\"other text\"))] }"
	]]);
}

#[test]
fn an_element_keeps_its_node_when_the_view_before_it_replaces_its_own() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, changing) = app.update(|cx| {
		let changing = label(cx, "changing", &log, "a container");
		let shown = changing.clone();
		let root = view(cx, "root", &log, move |_| {
			div().child(shown.clone()).child(div()).into_any_element()
		});
		(root, changing)
	});
	open(&mut app, &log, &root);

	app.update(|cx| {
		changing.update(cx, |changing, cx| {
			changing.build = Box::new(|_| "only text".into_any_element());
			cx.notify();
		});
		root.update(cx, |_, cx| cx.notify());
	});

	assert_eq!(logged(&log), ["root", "changing"]);
	assert_eq!(
		batches(&mut app),
		[[
			"Create { node: NodeId(4), kind: Text }",
			"SetProps { node: NodeId(4), props: [Set(Text(\"only text\"))] }",
			"SetChildren { node: NodeId(0), children: [NodeId(4), NodeId(3)] }",
			"Delete { node: NodeId(1) }",
			"Delete { node: NodeId(2) }",
		]],
		"the container after the view is node 3 as it was"
	);
}

/// What a view renders that gives `child` the text `text` each time, and notifies it.
fn feeding(child: &Entity<View>, text: &'static str) -> Build {
	let child = child.clone();
	Box::new(move |cx| {
		child.update(cx, |child, cx| {
			child.build = Box::new(move |_| div().child(text).into_any_element());
			cx.notify();
		});
		div().child(child.clone()).into_any_element()
	})
}

#[test]
fn a_view_that_the_view_around_it_updates_while_rendering_shows_what_it_was_given() {
	let mut app = TestApp::new();
	let log = Log::default();
	let observed = Rc::new(Cell::new(0));
	let (root, child) = app.update(|cx| {
		let child = label(cx, "child", &log, "child");
		let root = view(cx, "root", &log, feeding(&child, "first"));
		let count = Rc::clone(&observed);
		cx.observe(&child, move |_, _| count.set(count.get() + 1))
			.detach();
		(root, child)
	});
	open(&mut app, &log, &root);

	show(&mut app, &root, feeding(&child, "second"));

	assert_eq!(
		logged(&log),
		["root", "child"],
		"the render had yet to come to the view when it was notified"
	);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"second\"))] }"
	]]);
	assert_eq!(
		observed.get(),
		0,
		"a notify made while the window renders tells no observer"
	);
}

#[test]
fn a_notify_made_while_rendering_is_dropped_for_the_views_that_the_render_has_passed() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, writer, other) = app.update(|cx| {
		let model = cx.new(|_| 1_u32);
		let reader = reader(cx, "reader", &log, &model);
		let writer = view(cx, "writer", &log, move |cx| {
			model.update(cx, |model, cx| {
				*model += 1;
				cx.notify();
			});
			Empty.into_any_element()
		});
		let other = label(cx, "other", &log, "other");
		let shown = [reader, writer.clone(), other.clone()];
		let root = view(cx, "page", &log, move |_| {
			page("title", &[&shown[0], &shown[1], &shown[2]])
		});
		(root, writer, other)
	});
	open(&mut app, &log, &root);

	notify(&mut app, &writer);
	assert_eq!(
		logged(&log),
		["writer"],
		"the render had passed the reader when the writer notified what it read"
	);
	assert_eq!(batches(&mut app), [[""; 0]; 0]);

	notify(&mut app, &other);
	assert_eq!(
		logged(&log),
		["other"],
		"what a render dropped does not wait for the next render"
	);
}

#[test]
fn an_any_view_names_its_entity_and_gives_it_back() {
	struct Other;

	let mut app = TestApp::new();
	let log = Log::default();
	let (first, second) = app.update(|cx| {
		let first = label(cx, "first", &log, "first");
		let second = label(cx, "second", &log, "second");
		(first, second)
	});
	let any = AnyView::from(first.clone());

	assert_eq!(any.entity_id(), first.entity_id());
	assert_eq!(any.entity_type(), TypeId::of::<View>());
	assert_eq!(any, any.clone());
	assert_ne!(any, AnyView::from(second));
	let any = any
		.downcast::<Other>()
		.expect_err("the view is not of that type");
	assert_eq!(any.downcast::<View>().ok(), Some(first));
}

#[test]
fn an_any_view_is_shown_as_its_entity_is() {
	let mut app = TestApp::new();
	let log = Log::default();
	let child = app.update(|cx| {
		let child = label(cx, "child", &log, "child");
		let shown = AnyView::from(child.clone());
		let root = view(cx, "root", &log, move |_| {
			div().child(shown.clone()).into_any_element()
		});
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		child
	});
	assert_eq!(logged(&log), ["root", "child"]);
	app.take_batches();

	show(&mut app, &child, |_| {
		div().child("changed").into_any_element()
	});

	assert_eq!(logged(&log), ["child"]);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"changed\"))] }"
	]]);
}

#[test]
fn a_cached_kept_subtree_re_renders_a_nested_child_view_even_when_its_root_node_replaces() {
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, leaf, sibling) = app.update(|cx| {
		let leaf = view(cx, "leaf", &log, |_| div().child("v1").into_any_element());
		let leaf_in_mid = leaf.clone();
		let mid = view(cx, "mid", &log, move |_| {
			div()
				.child(div().child(leaf_in_mid.clone()))
				.into_any_element()
		});
		let sibling = label(cx, "sibling", &log, "s1");
		let sibling_shown = sibling.clone();
		let root = view(cx, "root", &log, move |_| {
			div()
				.child(mid.clone())
				.child(sibling_shown.clone())
				.into_any_element()
		});
		(root, leaf, sibling)
	});
	open(&mut app, &log, &root);

	// First unrelated update populates mid's SubtreeCache; second hits the cache.
	show(&mut app, &sibling, |_| div().child("s2").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);
	app.take_batches();

	show(&mut app, &sibling, |_| div().child("s3").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);
	app.take_batches();

	// Now dirty leaf and replace its root node kind (Container -> Text), so leaf gets a new NodeId.
	show(&mut app, &leaf, |_| "replaced".into_any_element());
	assert_eq!(logged(&log), ["leaf"]);
	let ops = batches(&mut app).concat();
	assert!(ops.iter().any(|op| op.contains("Text(\"replaced\")")));

	// Dirty sibling again to verify mid's refreshed cache hits cleanly, then dirty leaf a second
	// time to verify mid's refreshed cache tracked leaf's new NodeId.
	show(&mut app, &sibling, |_| div().child("s4").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);
	app.take_batches();

	show(&mut app, &leaf, |_| "replaced-again".into_any_element());
	assert_eq!(logged(&log), ["leaf"]);
	let ops = batches(&mut app).concat();
	assert!(ops.iter().any(|op| op.contains("Text(\"replaced-again\")")));
}

#[test]
fn reparenting_a_clickable_ancestor_above_a_cached_kept_subtree_routes_clicks_to_the_new_ancestor()
{
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, child) = app.update(|cx| {
		let listeners = Rc::clone(&log);
		let child = view(cx, "child", &log, move |_| {
			div()
				.child(
					div()
						.id("inner-btn")
						.on_click(log_event::<ClickEvent>("inner clicked", &listeners)),
				)
				.into_any_element()
		});
		let shown = child.clone();
		let listeners = Rc::clone(&log);
		let root = view(cx, "root", &log, move |_| {
			div()
				.id("outer")
				.on_click(log_event::<ClickEvent>("outer-1 clicked", &listeners))
				.child(div().id("mid").child(shown.clone()))
				.into_any_element()
		});
		(root, child)
	});
	open(&mut app, &log, &root);

	// Populate child's SubtreeCache with around.event_target = Some(NodeId(0)) (outer).
	let (shown, listeners) = (child.clone(), Rc::clone(&log));
	show(&mut app, &root, move |_| {
		div()
			.id("outer")
			.on_click(log_event::<ClickEvent>("outer-1 clicked", &listeners))
			.child(div().id("mid").child(shown.clone()))
			.into_any_element()
	});
	assert_eq!(logged(&log), ["root"]);

	// Make mid clickable while outer stays clickable: clicked_around remains true, so child stays
	// kept and hits its SubtreeCache with around.event_target changed from outer to mid.
	let listeners = Rc::clone(&log);
	show(&mut app, &root, move |_| {
		div()
			.id("outer")
			.on_click(log_event::<ClickEvent>("outer-2 clicked", &listeners))
			.child(
				div()
					.id("mid")
					.on_click(log_event::<ClickEvent>("mid clicked", &listeners))
					.child(child.clone()),
			)
			.into_any_element()
	});
	assert_eq!(logged(&log), ["root"], "child stayed kept and hit cache");

	// Node 0 = outer, Node 1 = mid, Node 2 = child root, Node 3 = inner-btn.
	app.click(NodeId(3));
	assert_eq!(logged(&log), [
		"inner clicked",
		"mid clicked",
		"outer-2 clicked"
	]);
}

#[test]
fn a_cached_kept_subtree_containing_a_list_invalidates_after_delta_row_release_and_snapshot() {
	// Node 0 = root div, Node 1 = list_view div, Node 2 = uniform_list.
	const LIST: NodeId = NodeId(2);
	let mut app = TestApp::new();
	let log = Log::default();
	let (root, sibling, row_views) = app.update(|cx| {
		let row_views: Vec<Entity<View>> =
			(0..3).map(|_| label(cx, "row-view", &log, "row")).collect();
		let rows_for_list = row_views.clone();
		let list_view = view(cx, "list-view", &log, move |_| {
			let views = rows_for_list.clone();
			div()
				.child(uniform_list("items", views.len(), move |range, _, _| {
					range.map(|i| views[i].clone()).collect()
				}))
				.into_any_element()
		});
		let sibling = label(cx, "sibling", &log, "s0");
		let sibling_shown = sibling.clone();
		let root = view(cx, "root", &log, move |_| {
			div()
				.child(list_view.clone())
				.child(sibling_shown.clone())
				.into_any_element()
		});
		(root, sibling, row_views)
	});
	open(&mut app, &log, &root);

	app.list_range(LIST, 1, 0..3);
	let range_ops = batches(&mut app).concat();
	let first_row = range_ops
		.iter()
		.find_map(|op| {
			let (_, rest) =
				op.split_once("ListRows { node: NodeId(2), start: 0, rows: [NodeId(")?;
			let (id, _) = rest.split_once(')')?;
			id.parse::<u32>().ok().map(NodeId)
		})
		.expect("list_range should create row 0");
	logged(&log);

	// Populate list_view's SubtreeCache (which contains row_views[0..3] and has_list == true).
	show(&mut app, &sibling, |_| div().child("s1").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);
	app.take_batches();

	// Release row 0 via delta RowReleased (tears down row_views[0]'s node without full update).
	app.list_range(LIST, 1, 1..3);
	app.release_row(LIST, first_row);
	app.take_batches();

	// Trigger a full Tree::update while list_view is kept: list_generation must invalidate
	// list_view's SubtreeCache so it never dereferences the released row's view node.
	show(&mut app, &sibling, |_| div().child("s2").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);

	// Row 1's view is still live and updates when notified.
	show(&mut app, &row_views[1], |_| {
		div().child("row-1-updated").into_any_element()
	});
	assert_eq!(logged(&log), ["row-view"]);
	let ops = batches(&mut app).concat();
	assert!(ops.iter().any(|op| op.contains("Text(\"row-1-updated\")")));

	// Detach & reattach triggers Tree::snapshot, which clears SubtreeCache on renumbered nodes.
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Environment::default(),
	});
	app.take_batches();

	show(&mut app, &sibling, |_| div().child("s3").into_any_element());
	assert_eq!(logged(&log), ["sibling"]);
}
