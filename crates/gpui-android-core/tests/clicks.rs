//! A click runs the listeners of the views the host had when it was made, from the clicked
//! element out.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, ClickSource, HostEvent, NodeId, RippleElement, TestApp,
	TouchTargetElement,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, Edges, Entity, Modifiers, Window, WindowOptions, div, point, px,
	rgb, rgba,
};

/// Renders whatever `build` returns and keeps what its listeners log.
struct Clicks {
	build: fn(&mut Context<Clicks>) -> AnyElement,
	log: Vec<&'static str>,
}

impl Render for Clicks {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(cx)
	}
}

/// A listener that logs `name`.
fn log(
	name: &'static str, cx: &Context<Clicks>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |clicks, _, _, _| clicks.log.push(name))
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open(app: &mut TestApp, build: fn(&mut Context<Clicks>) -> AnyElement) -> Entity<Clicks> {
	let clicks = app.update(|cx| {
		let clicks = cx.new(|_| Clicks {
			build,
			log: Vec::new(),
		});
		let root = clicks.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		clicks
	});
	app.take_batches();
	clicks
}

/// Makes `clicks` show `build`'s tree from the next render on.
fn show(app: &mut TestApp, clicks: &Entity<Clicks>, build: fn(&mut Context<Clicks>) -> AnyElement) {
	app.update(|cx| {
		clicks.update(cx, |clicks, cx| {
			clicks.build = build;
			cx.notify();
		});
	});
}

/// What the listeners logged since the last call.
fn logged(app: &mut TestApp, clicks: &Entity<Clicks>) -> Vec<&'static str> {
	app.update(|cx| clicks.update(cx, |clicks, _| mem::take(&mut clicks.log)))
}

fn applied(seq: u32) -> HostEvent {
	HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(seq),
	}
}

/// A button that is node 1, with its label in node 2.
fn remove_alice(cx: &mut Context<Clicks>) -> AnyElement {
	let button = div().id("remove").child("Remove Alice");
	div()
		.child(button.on_click(log("Alice", cx)))
		.into_any_element()
}

fn remove_bob(cx: &mut Context<Clicks>) -> AnyElement {
	let button = div().id("remove").child("Remove Bob");
	div()
		.child(button.on_click(log("Bob", cx)))
		.into_any_element()
}

struct Counter {
	count: u32,
}

impl Render for Counter {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let add_one = cx.listener(|counter: &mut Self, _: &ClickEvent, _, cx| {
			counter.count += 1;
			cx.notify();
		});
		div().child(
			div()
				.id("add")
				.child(self.count.to_string())
				.on_click(add_one),
		)
	}
}

fn open_counter(app: &mut TestApp) {
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Counter { count: 0 })
		})
		.expect("the app has no window yet");
	});
}

#[test]
fn a_click_runs_the_listener_and_what_it_changed_is_rendered() {
	let mut app = TestApp::new();
	open_counter(&mut app);
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Clickable(true))] }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"0\"))] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click(NodeId(1));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"1\"))] }"
	]]);
}

#[test]
fn a_click_made_before_a_batch_is_applied_runs_the_listener_of_the_view_that_was_clicked() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, remove_alice);
	app.hold_acknowledgements();
	show(&mut app, &clicks, remove_bob);
	assert_eq!(
		batches(&mut app),
		[["SetProps { node: NodeId(2), props: [Set(Text(\"Remove Bob\"))] }"]],
		"the host has been sent Bob's button and still shows Alice's"
	);

	app.click(NodeId(1));
	assert_eq!(logged(&mut app, &clicks), ["Alice"]);

	app.send(applied(2));
	app.click(NodeId(1));
	assert_eq!(logged(&mut app, &clicks), ["Bob"]);
}

#[test]
fn a_render_that_changes_no_view_still_replaces_the_listeners() {
	fn first(cx: &mut Context<Clicks>) -> AnyElement {
		let button = div().id("button").on_click(log("first", cx));
		div().child(button).into_any_element()
	}
	fn second(cx: &mut Context<Clicks>) -> AnyElement {
		let button = div().id("button").on_click(log("second", cx));
		div().child(button).into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, first);
	show(&mut app, &clicks, second);
	assert!(
		batches(&mut app).is_empty(),
		"the two renders differ only in what the listener does"
	);

	app.click(NodeId(1));
	assert_eq!(logged(&mut app, &clicks), ["second"]);
}

#[test]
fn a_view_that_an_outstanding_batch_deletes_can_still_be_clicked() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, remove_alice);
	app.hold_acknowledgements();
	show(&mut app, &clicks, |_| div().into_any_element());
	assert_eq!(batches(&mut app), [[
		"SetChildren { node: NodeId(0), children: [] }",
		"Delete { node: NodeId(1) }",
		"Delete { node: NodeId(2) }",
	]]);

	app.click(NodeId(1));
	assert_eq!(logged(&mut app, &clicks), ["Alice"]);
}

#[test]
#[should_panic(expected = "a node that was not clickable")]
fn a_click_on_a_view_that_an_applied_batch_made_unclickable_is_a_host_bug() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, remove_alice);
	show(&mut app, &clicks, |_| {
		div().child(div().id("remove")).into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Clickable)] }",
		"SetChildren { node: NodeId(1), children: [] }",
		"Delete { node: NodeId(2) }",
	]]);

	app.click(NodeId(1));
}

#[test]
#[should_panic(expected = "a batch that is not the last it applied")]
fn a_click_that_names_a_batch_the_host_has_not_reported_applied_is_a_host_bug() {
	let mut app = TestApp::new();
	open(&mut app, remove_alice);
	app.send(HostEvent::Click {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
		node: NodeId(1),
		source: ClickSource::Touch,
		x: 0.,
		y: 0.,
		modifiers: Modifiers::none(),
		click_count: 1,
	});
}

#[test]
fn a_click_from_a_host_that_is_no_longer_attached_is_dropped() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, remove_alice);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});

	app.send(HostEvent::Click {
		attachment: AttachmentId(1),
		seq: BatchSeq(1),
		node: NodeId(1),
		source: ClickSource::Touch,
		x: 0.,
		y: 0.,
		modifiers: Modifiers::none(),
		click_count: 1,
	});
	assert!(
		logged(&mut app, &clicks).is_empty(),
		"the click is on a view of the first host, and the second is attached"
	);
}

/// A button that is node 2 inside a card that is node 1, each with two listeners.
fn button_in_a_card(cx: &mut Context<Clicks>) -> AnyElement {
	let button = div()
		.id("button")
		.on_click(log("button", cx))
		.on_click(log("button again", cx));
	let card = div()
		.id("card")
		.on_click(log("card", cx))
		.on_click(log("card again", cx));
	div().child(card.child(button)).into_any_element()
}

#[test]
fn a_click_reaches_the_listeners_of_the_elements_around_the_clicked_one_from_the_inside_out() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, button_in_a_card);

	app.click(NodeId(2));
	assert_eq!(logged(&mut app, &clicks), [
		"button",
		"button again",
		"card",
		"card again"
	]);

	app.click(NodeId(1));
	assert_eq!(logged(&mut app, &clicks), ["card", "card again"]);
}

#[test]
fn stopping_propagation_keeps_a_click_from_the_elements_around_and_not_from_the_same_element() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, |cx| {
		let stop = cx.listener(|clicks: &mut Clicks, _: &ClickEvent, _, cx| {
			clicks.log.push("button");
			cx.stop_propagation();
		});
		let button = div()
			.id("button")
			.on_click(stop)
			.on_click(log("button again", cx));
		let link = div().id("link").on_click(log("link", cx));
		let card = div().id("card").on_click(log("card", cx));
		div()
			.child(card.child(button).child(link))
			.into_any_element()
	});

	app.click(NodeId(2));
	assert_eq!(logged(&mut app, &clicks), ["button", "button again"]);

	app.click(NodeId(3));
	assert_eq!(
		logged(&mut app, &clicks),
		["link", "card"],
		"a click propagates until a listener stops that click"
	);
}

#[test]
fn a_click_passes_the_elements_that_have_no_listener_on_its_way_out() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, |cx| {
		let button = div().id("button").on_click(log("button", cx));
		let card = div().id("card").on_click(log("card", cx));
		div()
			.child(card.child(div().child(button)))
			.into_any_element()
	});

	app.click(NodeId(3));
	assert_eq!(logged(&mut app, &clicks), ["button", "card"]);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	app.click(NodeId(3));
	assert_eq!(
		logged(&mut app, &clicks),
		["button", "card"],
		"the nodes a new host is sent are around each other as they were"
	);
}

#[test]
fn propagate_cancels_an_earlier_stop_for_the_same_click() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, |cx| {
		let button = div()
			.id("button")
			.on_click(|_, _, cx| cx.stop_propagation())
			.on_click(|_, _, cx| cx.propagate());
		let card = div().id("card").on_click(log("card", cx));
		div().child(card.child(button)).into_any_element()
	});

	app.click(NodeId(2));
	assert_eq!(logged(&mut app, &clicks), ["card"]);
}

#[test]
fn a_new_host_clicks_the_nodes_by_the_ids_its_first_batch_gave_them() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, button_in_a_card);
	show(&mut app, &clicks, |cx| {
		let button = div().id("button").on_click(log("button", cx));
		let card = div().id("card").on_click(log("card", cx));
		div()
			.child("a title, in a node made after the card's")
			.child(card.child(button))
			.into_any_element()
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"a title, in a node made after the card's\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(1)] }",
	]]);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"a title, in a node made after the card's\"))] }",
		"Create { node: NodeId(2), kind: Container }",
		"SetProps { node: NodeId(2), props: [Set(Clickable(true))] }",
		"Create { node: NodeId(3), kind: Container }",
		"SetProps { node: NodeId(3), props: [Set(Clickable(true))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]]);

	app.click(NodeId(3));
	assert_eq!(logged(&mut app, &clicks), ["button", "card"]);
}

#[test]
fn what_a_click_changes_while_a_batch_is_outstanding_is_sent_once_that_batch_is_applied() {
	let mut app = TestApp::new();
	open_counter(&mut app);
	app.take_batches();
	app.hold_acknowledgements();

	app.click(NodeId(1));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"1\"))] }"
	]]);
	app.click(NodeId(1));
	app.click(NodeId(1));
	assert!(
		batches(&mut app).is_empty(),
		"the host has a batch it has not applied"
	);

	app.send(applied(2));
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(2), props: [Set(Text(\"3\"))] }"
	]]);
}

#[test]
fn a_listener_of_a_released_entity_does_nothing() {
	type Listener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

	struct Model;

	struct Holder {
		model: Option<Entity<Model>>,
	}

	impl Render for Holder {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			let model = self
				.model
				.as_ref()
				.expect("the one render is before the model is dropped");
			let listener = model.update(cx, |_, cx| -> Listener {
				Box::new(cx.listener(|_: &mut Model, _: &ClickEvent, _, _| {
					panic!("the model is released before the click");
				}))
			});
			div().child(div().id("button").on_click(listener))
		}
	}

	let mut app = TestApp::new();
	let holder = app.update(|cx| {
		let model = cx.new(|_| Model);
		let holder = cx.new(|_| Holder { model: Some(model) });
		let root = holder.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		holder
	});
	app.update(|cx| holder.update(cx, |holder, _| holder.model = None));

	app.click(NodeId(1));
}

/// A card that is node 1.
fn card(_cx: &mut Context<Clicks>) -> AnyElement {
	div()
		.child(div().id("card").bg(rgb(0x58_65f2)))
		.into_any_element()
}

fn card_with_an_active_background(_cx: &mut Context<Clicks>) -> AnyElement {
	let card = div().id("card").bg(rgb(0x58_65f2));
	div()
		.child(card.active(|style| style.bg(rgb(0x47_52c4))))
		.into_any_element()
}

#[test]
fn an_active_background_is_sent_before_any_press_and_makes_the_element_clickable() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, card);

	show(&mut app, &clicks, card_with_an_active_background);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), \
		 Set(Pressed([Background(Rgba(0x4752c4ff))]))] }"
	]]);

	show(&mut app, &clicks, card);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Clickable), Reset(Pressed)] }"
	]]);
}

#[test]
fn a_ripple_is_sent_before_any_press_and_makes_the_element_clickable() {
	fn card_with_a_ripple(_cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").bg(rgb(0x58_65f2));
		div()
			.child(card.ripple(rgba(0xffff_ff40)))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, card);

	show(&mut app, &clicks, card_with_a_ripple);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), \
		 Set(Ripple(Some(Rgba(0xffffff40))))] }"
	]]);

	show(&mut app, &clicks, card);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(Clickable), Reset(Ripple)] }"
	]]);
}

#[test]
fn an_unbounded_ripple_is_sent_as_unbounded_until_a_bounded_one_replaces_it() {
	fn card_with_an_unbounded_ripple(_cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").bg(rgb(0x58_65f2));
		div()
			.child(card.ripple_unbounded(rgba(0xffff_ff40)))
			.into_any_element()
	}
	fn card_with_a_ripple(_cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").bg(rgb(0x58_65f2));
		div()
			.child(
				card.ripple_unbounded(rgba(0xffff_ff40))
					.ripple(rgba(0xffff_ff40)),
			)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, card);

	show(&mut app, &clicks, card_with_an_unbounded_ripple);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(Clickable(true)), \
		 Set(Ripple(Some(Rgba(0xffffff40)))), Set(RippleUnbounded(true))] }"
	]]);

	show(&mut app, &clicks, card_with_a_ripple);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(RippleUnbounded)] }"
	]]);
}

#[test]
fn a_box_for_touches_is_sent_in_dp_and_reset_when_it_is_gone() {
	fn card_with_a_box_for_touches(_cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").bg(rgb(0x58_65f2));
		div().child(card.touch_target(px(48.))).into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, card);

	show(&mut app, &clicks, card_with_a_box_for_touches);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(TouchTarget(48.0))] }"
	]]);

	show(&mut app, &clicks, card);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(TouchTarget)] }"
	]]);
}

#[test]
fn a_hit_slop_is_sent_in_dp_and_reset_when_it_is_gone() {
	fn card_with_a_hit_slop(_cx: &mut Context<Clicks>) -> AnyElement {
		let slop = Edges {
			top: px(4.),
			right: px(12.),
			bottom: px(4.),
			left: px(0.),
		};
		div()
			.child(div().id("card").hit_slop(slop))
			.into_any_element()
	}
	fn plain_card(_cx: &mut Context<Clicks>) -> AnyElement {
		div().child(div().id("card")).into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, plain_card);

	show(&mut app, &clicks, card_with_a_hit_slop);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(HitSlop(HitSlop { top: 4.0, right: 12.0, bottom: \
		 4.0, left: 0.0 }))] }"
	]]);

	show(&mut app, &clicks, plain_card);
	assert_eq!(batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Reset(HitSlop)] }"
	]]);
}

#[test]
#[should_panic(expected = "a hit slop reaches out of the element, not into it")]
fn a_hit_slop_into_the_element_panics() {
	let _ = div().hit_slop(Edges {
		top: px(-1.),
		..Edges::default()
	});
}

#[test]
fn an_active_style_that_shows_nothing_new_is_not_sent() {
	fn card_with_the_same_background_active(_cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").bg(rgb(0x58_65f2));
		div()
			.child(card.active(|style| style.bg(rgb(0x58_65f2)).min_w(px(16.))))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, card);

	show(&mut app, &clicks, card_with_the_same_background_active);

	assert_eq!(batches(&mut app), [[""; 0]; 0]);
}

#[test]
fn a_click_on_an_element_that_is_clickable_only_to_look_pressed_runs_the_listeners_around_it() {
	/// A button that is node 1, with a card in it that is node 2.
	fn card_in_a_button(cx: &mut Context<Clicks>) -> AnyElement {
		let card = div().id("card").active(|style| style.bg(rgb(0x47_52c4)));
		let button = div().id("button").on_click(log("button", cx));
		div().child(button.child(card)).into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, card_in_a_button);

	app.click(NodeId(2));

	assert_eq!(logged(&mut app, &clicks), ["button"]);
}

#[test]
fn a_click_inside_an_element_that_occludes_does_not_bubble_out_of_it() {
	let mut app = TestApp::new();
	let clicks = open(&mut app, |cx| {
		let button = div().id("button").on_click(log("button", cx));
		div()
			.id("card")
			.on_click(log("card", cx))
			.child(div().occlude().child(button))
			.into_any_element()
	});

	app.click(NodeId(2));
	assert_eq!(logged(&mut app, &clicks), ["button"]);
}

#[test]
fn a_click_event_says_what_made_the_click() {
	/// A button that is node 1.
	fn button(cx: &mut Context<Clicks>) -> AnyElement {
		let log_source = cx.listener(|clicks: &mut Clicks, event: &ClickEvent, _, _| {
			clicks.log.push(match event.source() {
				ClickSource::Touch => "touch",
				ClickSource::Keyboard => "keyboard",
				ClickSource::Accessibility => "accessibility",
				ClickSource::Mouse => "mouse",
			});
			if event.is_keyboard() {
				clicks.log.push("is_keyboard");
			}
		});
		div()
			.child(div().id("button").on_click(log_source))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let clicks = open(&mut app, button);

	let sources = [
		ClickSource::Touch,
		ClickSource::Keyboard,
		ClickSource::Accessibility,
		ClickSource::Mouse,
	];
	for source in sources {
		app.send(HostEvent::Click {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: NodeId(1),
			source,
			x: 0.,
			y: 0.,
			modifiers: Modifiers::none(),
			click_count: 1,
		});
	}

	assert_eq!(logged(&mut app, &clicks), [
		"touch",
		"keyboard",
		"is_keyboard",
		"accessibility",
		"mouse"
	]);
}

#[test]
fn a_click_event_says_where_and_how_often_the_click_was_made_and_with_which_keys_held() {
	struct Page {
		events: Vec<ClickEvent>,
	}

	impl Render for Page {
		fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			div()
				.id("button")
				.on_click(cx.listener(|page: &mut Self, event: &ClickEvent, _, _| {
					page.events.push(event.clone());
				}))
		}
	}

	let mut app = TestApp::new();
	let page = app.update(|cx| {
		let page = cx.new(|_| Page { events: Vec::new() });
		let root = page.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		page
	});
	for (source, modifiers) in [
		(ClickSource::Mouse, Modifiers::shift()),
		(ClickSource::Touch, Modifiers::none()),
	] {
		app.send(HostEvent::Click {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: NodeId(0),
			source,
			x: 3.,
			y: 4.,
			modifiers,
			click_count: 2,
		});
	}

	let at = point(px(3.), px(4.));
	let events = app.update(|cx| page.read(cx).events.clone());
	let [mouse, touch] = events.as_slice() else {
		panic!("two clicks were made: {events:?}");
	};
	assert_eq!((mouse.position(), mouse.mouse_position()), (at, Some(at)));
	assert_eq!(
		(mouse.modifiers(), mouse.click_count()),
		(Modifiers::shift(), 2)
	);
	assert_eq!((touch.position(), touch.mouse_position()), (at, None));
	for click in [mouse, touch] {
		assert!(click.standard_click());
		assert!(!click.is_right_click() && !click.is_middle_click() && !click.is_secondary());
		assert!(!click.first_focus());
	}
}

#[test]
fn the_default_click_event_is_a_keyboard_click() {
	let event = ClickEvent::default();
	assert_eq!(event.source(), ClickSource::Keyboard);
	assert!(event.is_keyboard(), "GPUI's default click is a keyboard's");
}
