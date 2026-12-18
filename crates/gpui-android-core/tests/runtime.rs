//! Views opened in a headless app reach the host as wire batches that hold only what changed.

mod support;

use std::rc::Rc;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{
	AnyElement, AnyEntity, AnyWeakEntity, App, Empty, Entity, SharedString, WeakEntity, Window,
	WindowOptions, div, px, relative, rems, rgb,
};
use gpui_android_wire::{Batch, BatchSeq, Op};
use support::{Screen, show};

struct Hello;

impl Render for Hello {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child("hello")
	}
}

struct Label {
	text: &'static str,
}

impl Render for Label {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().child(self.text)
	}
}

#[derive(IntoElement)]
struct Badge {
	label: SharedString,
}

impl RenderOnce for Badge {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		div().child(self.label)
	}
}

fn open<V: Render>(app: &mut TestApp, view: V) -> Entity<V> {
	app.update(|cx| {
		let view = cx.new(|_| view);
		let root = view.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		view
	})
}

/// Opens a window that shows `build`'s tree and drops the batch that creates it.
fn open_screen(app: &mut TestApp, build: fn() -> AnyElement) -> Entity<Screen> {
	let screen = support::open(app, build);
	app.take_batches();
	screen
}

/// The sequence number and ops of the one batch submitted since the last call.
fn batch(app: &mut TestApp) -> (BatchSeq, Vec<String>) {
	let batches = app.take_batches();
	let [bytes] = batches.as_slice() else {
		panic!("expected one batch, got {}", batches.len());
	};
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	// `system_bars.rs` checks the icons that the first batch gives the system bars.
	let ops = batch
		.ops()
		.filter(|op| !matches!(op, Op::SetSystemBarIcons { .. }))
		.map(|op| format!("{op:?}"))
		.collect();
	(batch.header().seq, ops)
}

fn ops(app: &mut TestApp) -> Vec<String> {
	batch(app).1
}

#[test]
fn the_first_batch_creates_the_whole_tree() {
	let mut app = TestApp::new();
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello))
			.expect("the app has no window yet");
	});

	let (seq, ops) = batch(&mut app);
	assert_eq!(seq, BatchSeq(1), "batches are numbered from 1");
	assert_eq!(ops, [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"hello\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_turn_that_changes_nothing_submits_nothing() {
	let mut app = TestApp::new();
	let label = open(&mut app, Label { text: "hello" });
	app.take_batches();

	app.update(|_| {});
	assert!(
		app.take_batches().is_empty(),
		"nothing changed, so there is nothing to send"
	);

	app.update(|cx| label.update(cx, |label, _| label.text = "unseen"));
	assert!(
		app.take_batches().is_empty(),
		"a change without `notify` is not rendered"
	);

	app.update(|cx| {
		label.update(cx, |label, cx| {
			label.text = "hello";
			cx.notify();
		});
	});
	assert!(
		app.take_batches().is_empty(),
		"a render that produces the same tree writes no ops"
	);
}

#[test]
fn notify_after_a_text_change_sends_only_the_text() {
	let mut app = TestApp::new();
	let label = open(&mut app, Label { text: "hello" });
	app.take_batches();
	app.update(|cx| label.update(cx, |_, cx| cx.notify()));

	app.update(|cx| {
		label.update(cx, |label, cx| {
			label.text = "world";
			cx.notify();
		});
	});

	let (seq, ops) = batch(&mut app);
	assert_eq!(
		seq,
		BatchSeq(2),
		"the render that submitted nothing used no sequence number"
	);
	assert_eq!(ops, [
		"SetProps { node: NodeId(1), props: [Set(Text(\"world\"))] }"
	]);
}

#[test]
fn a_notify_during_render_does_not_render_again() {
	struct Restless {
		renders: u32,
	}

	impl Render for Restless {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			self.renders += 1;
			cx.notify();
			div().child(self.renders.to_string())
		}
	}

	let mut app = TestApp::new();
	let view = open(&mut app, Restless { renders: 0 });
	app.take_batches();

	app.update(|_| {});
	assert!(
		app.take_batches().is_empty(),
		"the window was not left dirty by its own render"
	);
	assert_eq!(app.update(|cx| view.read(cx).renders), 1);
}

#[test]
fn a_new_node_sends_only_props_that_differ_from_the_default_style() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || {
			div()
				.block()
				.flex_row()
				.w_auto()
				.flex_grow_1()
				.into_any_element()
		},
	});

	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(FlexGrow(1.0))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn an_element_that_does_not_shrink_is_a_node_that_does_not() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || div().flex_shrink_0().into_any_element(),
	});

	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(FlexShrink(0.0))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_style_change_sends_the_changed_props_and_resets_the_ones_back_at_default() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.flex()
			.w(px(10.))
			.bg(rgb(0xff_0000))
			.into_any_element()
	});

	show(&mut app, &screen, || {
		div()
			.flex()
			.flex_col()
			.w(px(20.))
			.bg(rgb(0xff_0000))
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(0), props: [Set(FlexDirection(Column)), Set(Width(Dp(20.0)))] }"
	]);

	show(&mut app, &screen, || div().flex_col().into_any_element());
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(0), props: [Reset(Display), Reset(Width), Reset(Background)] }"
	]);
}

#[test]
fn a_color_keeps_every_channel_through_its_conversions() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || div().bg(rgb(0x11_2233)).into_any_element(),
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Background(Rgba(0x112233ff)))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn lengths_lower_to_dp_and_fractions() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || {
			div()
				.w(rems(2.))
				.h(px(10.))
				.pt(relative(0.5))
				.pr_2()
				.pb(px(3.))
				.pl(rems(0.25))
				.into_any_element()
		},
	});

	let [_create, set_props, _set_root] = ops(&mut app)
		.try_into()
		.expect("one node is created, styled and made the root");
	assert_eq!(
		set_props,
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(32.0))), Set(Height(Dp(10.0))), \
		 Set(PaddingTop(Fraction(0.5))), Set(PaddingRight(Dp(8.0))), Set(PaddingBottom(Dp(3.0))), \
		 Set(PaddingLeft(Dp(4.0)))] }",
		"a rem is 16 dp, a pixel is a dp and a fraction stays a fraction"
	);
}

#[test]
fn an_auto_length_is_the_default_so_setting_it_resets_the_prop() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().w_full().h_full().into_any_element());

	show(&mut app, &screen, || {
		div().w_auto().h(relative(0.5)).into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(0), props: [Reset(Width), Set(Height(Fraction(0.5)))] }"
	]);
}

#[test]
fn an_added_child_is_created_before_the_child_list_that_names_it() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().child("a").into_any_element());

	show(&mut app, &screen, || {
		div()
			.child("a")
			.child(div().child(String::from("b")))
			.into_any_element()
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(2), kind: Container }",
		"Create { node: NodeId(3), kind: Text }",
		"SetProps { node: NodeId(3), props: [Set(Text(\"b\"))] }",
		"SetChildren { node: NodeId(2), children: [NodeId(3)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
	]);
}

#[test]
fn a_removed_subtree_is_deleted_node_by_node_after_the_other_ops() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.child("a")
			.child(div().children(["b", "c"]))
			.into_any_element()
	});

	show(&mut app, &screen, || div().child("d").into_any_element());
	assert_eq!(ops(&mut app), [
		"SetProps { node: NodeId(1), props: [Set(Text(\"d\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"Delete { node: NodeId(2) }",
		"Delete { node: NodeId(3) }",
		"Delete { node: NodeId(4) }",
	]);
}

#[test]
fn a_child_of_another_kind_replaces_the_node_and_its_id_is_reused_by_a_later_batch() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().children(["a", "b"]).into_any_element());

	show(&mut app, &screen, || {
		div().child(div()).child("b").into_any_element()
	});
	assert_eq!(
		ops(&mut app),
		[
			"Create { node: NodeId(3), kind: Container }",
			"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(2)] }",
			"Delete { node: NodeId(1) }",
		],
		"node 1 is still the host's text node when the container is created, so the container \
		 gets a new id"
	);

	show(&mut app, &screen, || {
		div().child(div()).child("b").child("c").into_any_element()
	});
	assert_eq!(
		ops(&mut app),
		[
			"Create { node: NodeId(1), kind: Text }",
			"SetProps { node: NodeId(1), props: [Set(Text(\"c\"))] }",
			"SetChildren { node: NodeId(0), children: [NodeId(3), NodeId(2), NodeId(1)] }",
		],
		"the batch that deleted node 1 is finished, so its id is free"
	);
}

#[test]
fn a_root_of_another_kind_replaces_the_root() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || div().child("a").into_any_element());

	show(&mut app, &screen, || "b".into_any_element());
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"b\"))] }",
		"SetRoot { node: NodeId(2) }",
		"Delete { node: NodeId(0) }",
		"Delete { node: NodeId(1) }",
	]);
}

#[test]
fn text_inherits_the_text_style_of_its_ancestors() {
	let mut app = TestApp::new();
	let screen = open_screen(&mut app, || {
		div()
			.text_color(rgb(0xff_0000))
			.text_size(px(20.))
			.child(div().child("a"))
			.child(div().text_color(rgb(0x00_00ff)).child("b"))
			.into_any_element()
	});

	show(&mut app, &screen, || {
		div()
			.text_color(rgb(0xff_ffff))
			.text_size(px(20.))
			.child(div().child("a"))
			.child(div().text_color(rgb(0x00_00ff)).child("b"))
			.into_any_element()
	});
	assert_eq!(
		ops(&mut app),
		["SetProps { node: NodeId(2), props: [Set(TextColor(Rgba(0xffffffff)))] }"],
		"only the text that inherits the changed color is updated"
	);

	show(&mut app, &screen, || {
		div()
			.child(div().child("a"))
			.child(div().text_color(rgb(0x00_00ff)).child("b"))
			.into_any_element()
	});
	assert_eq!(
		ops(&mut app),
		[
			"SetProps { node: NodeId(2), props: [Reset(TextColor), Reset(TextSize)] }",
			"SetProps { node: NodeId(4), props: [Reset(TextSize)] }",
		],
		"without the ancestor's style, text falls back to the default text style"
	);
}

#[test]
fn a_text_node_is_sent_its_resolved_text_style() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || {
			div()
				.text_color(rgb(0xff_0000))
				.text_size(rems(1.5))
				.child(div().child(SharedString::from("a")))
				.into_any_element()
		},
	});

	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"a\")), Set(TextColor(Rgba(0xff0000ff))), \
		 Set(TextSize(24.0))] }",
		"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn opening_a_second_window_is_an_error() {
	let mut app = TestApp::new();
	open(&mut app, Hello);

	let second =
		app.update(|cx| cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello)));
	assert!(second.is_err(), "a host asks for a window by its name");

	let mut app = TestApp::new();
	let nested = app.update(|cx| {
		let mut nested = None;
		cx.open_window(WindowOptions::default(), |_, cx| {
			nested = Some(cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello)));
			cx.new(|_| Hello)
		})
		.expect("the app has no window yet");
		nested.expect("the root view was built")
	});
	assert!(
		nested.is_err(),
		"the window being opened already has that name"
	);
}

#[test]
fn an_entity_is_released_at_the_end_of_the_turn_its_last_handle_dropped_in() {
	let mut app = TestApp::new();
	let value = Rc::new(());
	let entity = app.update(|cx| cx.new(|_| Rc::clone(&value)));
	let weak = entity.downgrade();

	let second = weak.upgrade().expect("the entity has a handle");
	drop(entity);
	app.update(|_| {});
	assert_eq!(
		Rc::strong_count(&value),
		2,
		"the upgraded handle keeps the entity alive"
	);

	drop(second);
	assert!(
		weak.upgrade().is_none(),
		"an entity with no handle left cannot be revived"
	);
	assert!(!weak.is_upgradable());
	app.update(|_| {});
	assert_eq!(
		Rc::strong_count(&value),
		1,
		"the entity's value was dropped"
	);
}

#[test]
fn a_released_entity_releases_the_entities_it_held() {
	let mut app = TestApp::new();
	let value = Rc::new(());
	let outer = app.update(|cx| {
		let inner = cx.new(|_| Rc::clone(&value));
		cx.new(|_| inner)
	});

	drop(outer);
	app.update(|_| {});
	assert_eq!(
		Rc::strong_count(&value),
		1,
		"the inner entity's last handle was inside the outer entity"
	);
}

#[test]
fn an_entity_is_read_and_updated_through_its_handle() {
	let mut app = TestApp::new();
	let counter = app.update(|cx| cx.new(|_| 1_u32));

	let doubled = app.update(|cx| {
		counter.update(cx, |count, _| {
			*count *= 2;
			*count
		})
	});
	assert_eq!(doubled, 2, "`update` returns what its function returns");

	app.update(|cx| {
		assert_eq!(*counter.read(cx), 2);
		counter.write(cx, 5);
		assert_eq!(counter.read_with(cx, |count, _| *count), 5);
	});
}

#[test]
fn a_context_names_the_entity_it_belongs_to() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| ()));

	let (id, strong, weak) = app.update(|cx| {
		entity.update(cx, |(), cx| {
			let nested = cx.new(|_| ());
			assert_ne!(nested, cx.entity(), "a context can create other entities");
			(cx.entity_id(), cx.entity(), cx.weak_entity())
		})
	});
	assert_eq!(id, entity.entity_id());
	assert_eq!(strong, entity);
	assert_eq!(weak, entity);
	assert_eq!(weak, entity.downgrade());
}

#[test]
fn a_handle_can_be_erased_and_recovered() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| 7_u8));

	let any: AnyEntity = entity.clone().into_any();
	assert_eq!(any.entity_id(), entity.entity_id());
	let any = any.downcast::<String>().expect_err("the entity is a `u8`");
	let typed = any.downcast::<u8>().expect("the entity is a `u8`");
	assert_eq!(typed, entity);

	let any_weak: AnyWeakEntity = entity.downgrade().into();
	let upgraded = any_weak.upgrade().expect("the entity has handles");
	assert_eq!(upgraded.entity_type(), AnyEntity::from(typed).entity_type());
}

#[test]
fn handles_can_be_sent_to_other_threads_whatever_they_point_at() {
	fn assert_send_sync<T: Send + Sync>() {}

	assert_send_sync::<Entity<Rc<()>>>();
	assert_send_sync::<WeakEntity<Rc<()>>>();
	assert_send_sync::<AnyEntity>();
	assert_send_sync::<AnyWeakEntity>();
}

#[test]
fn an_invalid_weak_handle_never_upgrades() {
	let first = WeakEntity::<u8>::new_invalid();
	let second = WeakEntity::<u8>::new_invalid();
	assert!(first.upgrade().is_none());
	assert_ne!(first, second, "each invalid handle has its own id");
}

#[test]
#[should_panic(expected = "cannot update u32 while it is already being updated")]
fn updating_an_entity_inside_its_own_update_panics() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| 0_u32));
	app.update(|cx| {
		entity.update(cx, |_, cx| {
			let this = cx.entity();
			this.update(cx, |count, _| *count += 1);
		});
	});
}

#[test]
#[should_panic(expected = "cannot read u32 while it is already being updated")]
fn reading_an_entity_inside_its_own_update_panics() {
	let mut app = TestApp::new();
	let entity = app.update(|cx| cx.new(|_| 0_u32));
	app.update(|cx| {
		entity.update(cx, |_, cx| {
			let this = cx.entity();
			let _ = this.read(cx);
		});
	});
}

#[test]
fn fluent_builders_work_on_elements() {
	fn build(app: &mut App) -> Entity<Screen> {
		app.new(|_| Screen {
			build: || {
				div()
					.when(true, |this| this.child("shown"))
					.when(false, |this| this.child("hidden"))
					.into_any_element()
			},
		})
	}

	let mut app = TestApp::new();
	app.update(|cx| {
		let screen = build(cx);
		cx.open_window(WindowOptions::default(), |_, _| screen)
			.expect("the app has no window yet");
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"shown\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_component_is_replaced_by_what_it_renders() {
	let mut app = TestApp::new();
	let screen = open(&mut app, Screen {
		build: || {
			div()
				.child(Badge {
					label: "new".into(),
				})
				.into_any_element()
		},
	});
	assert_eq!(
		ops(&mut app),
		[
			"Create { node: NodeId(0), kind: Container }",
			"Create { node: NodeId(1), kind: Container }",
			"Create { node: NodeId(2), kind: Text }",
			"SetProps { node: NodeId(2), props: [Set(Text(\"new\"))] }",
			"SetChildren { node: NodeId(1), children: [NodeId(2)] }",
			"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
			"SetRoot { node: NodeId(0) }",
		],
		"the component itself has no node"
	);

	show(&mut app, &screen, || {
		div()
			.child(Badge {
				label: "seen".into(),
			})
			.into_any_element()
	});
	assert_eq!(
		ops(&mut app),
		["SetProps { node: NodeId(2), props: [Set(Text(\"seen\"))] }"],
		"what a component renders reuses the nodes of its last render"
	);
}

#[test]
fn a_component_renders_with_the_app_and_can_render_another_component() {
	#[derive(IntoElement)]
	struct Title {
		text: Entity<SharedString>,
	}

	impl RenderOnce for Title {
		fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
			Badge {
				label: self.text.read(cx).clone(),
			}
		}
	}

	struct Page {
		title: Entity<SharedString>,
	}

	impl Render for Page {
		fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
			Title {
				text: self.title.clone(),
			}
		}
	}

	let mut app = TestApp::new();
	app.update(|cx| {
		let title = cx.new(|_| SharedString::from("inbox"));
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Page { title }))
			.expect("the app has no window yet");
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"inbox\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn what_a_component_renders_inherits_the_text_style_around_the_component() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || {
			div()
				.text_size(px(20.))
				.child(Badge {
					label: "new".into(),
				})
				.into_any_element()
		},
	});

	let ops = ops(&mut app);
	assert_eq!(
		ops[3],
		"SetProps { node: NodeId(2), props: [Set(Text(\"new\")), Set(TextSize(20.0))] }"
	);
}

#[test]
fn a_notify_during_a_component_render_does_not_render_again() {
	#[derive(IntoElement)]
	struct Tally {
		renders: Entity<u32>,
	}

	impl RenderOnce for Tally {
		fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
			self.renders.update(cx, |renders, cx| {
				*renders += 1;
				cx.notify();
				renders.to_string()
			})
		}
	}

	struct Page {
		renders: Entity<u32>,
	}

	impl Render for Page {
		fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
			Tally {
				renders: self.renders.clone(),
			}
		}
	}

	let mut app = TestApp::new();
	let renders = app.update(|cx| {
		let renders = cx.new(|_| 0_u32);
		let page = Page {
			renders: renders.clone(),
		};
		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| page))
			.expect("the app has no window yet");
		renders
	});
	app.take_batches();

	app.update(|_| {});
	assert!(
		app.take_batches().is_empty(),
		"the window was not left dirty by a component it rendered"
	);
	assert_eq!(app.update(|cx| *renders.read(cx)), 1);
}

#[test]
fn an_empty_element_takes_its_place_among_its_siblings_and_no_room() {
	let mut app = TestApp::new();
	open(&mut app, Screen {
		build: || div().child(Empty).child("a").into_any_element(),
	});
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Container }",
		"SetProps { node: NodeId(1), props: [Set(Display(None))] }",
		"Create { node: NodeId(2), kind: Text }",
		"SetProps { node: NodeId(2), props: [Set(Text(\"a\"))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1), NodeId(2)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn the_render_derive_renders_the_empty_element() {
	#[derive(Render)]
	struct Blank;

	let mut app = TestApp::new();
	open(&mut app, Blank);
	assert_eq!(ops(&mut app), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Display(None))] }",
		"SetRoot { node: NodeId(0) }",
	]);
}
