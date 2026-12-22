//! An overlay is a child of the element it is declared in, which lives and dies with it. Clicks do
//! not bubble out of it, a modal one hears of a touch outside it, and one that traps focus takes
//! focus when it is shown and gives it back when it goes. A touch outside it or back dismisses it
//! as its behavior says.

mod batches;

use std::mem;

use batches::batches;
use gpui::android::{
	AnchorAlign, AnchorSide, AttachmentId, ClickSource, DismissEvent, HostEvent, NodeId,
	OverlayBehavior, TestApp, overlay,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Div, Entity, FocusHandle, Window, WindowOptions, div, px};

type Act = fn(&mut Page, &mut Window, &mut Context<Page>);

/// A button that does `act`, and a page that logs a click on it, with a field that tracks `field`
/// and, while `open`, what `build` builds.
struct Page {
	field: FocusHandle,
	/// The handle that a field inside the overlay tracks.
	inner: FocusHandle,
	open: bool,
	build: fn(&mut Page, &mut Context<Page>) -> AnyElement,
	act: Act,
	log: Vec<&'static str>,
}

impl Render for Page {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let button = div()
			.id("button")
			.on_click(cx.listener(|page, _, window, cx| (page.act)(page, window, cx)));
		let built = self.open.then(|| (self.build)(self, cx));
		let page = div()
			.id("page")
			.on_click(log("page", cx))
			.child(div().id("field").track_focus(&self.field))
			.children(built);
		div().child(button).child(page)
	}
}

fn log(
	name: &'static str, cx: &Context<Page>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
	cx.listener(move |page, _, _, _| page.log.push(name))
}

const BUTTON: NodeId = NodeId(1);
const FIELD: NodeId = NodeId(3);
/// What `build` builds, and the field in the dialog.
const OVERLAY: NodeId = NodeId(4);
const INNER: NodeId = NodeId(5);

/// A modal dialog with a field that tracks `inner`, which logs a click on it and outside it.
fn dialog(page: &mut Page, cx: &mut Context<Page>) -> AnyElement {
	overlay()
		.modal()
		.on_click_outside(log("outside", cx))
		.child(
			div()
				.id("inner")
				.track_focus(&page.inner)
				.on_click(log("inner", cx)),
		)
		.into_any_element()
}

/// Opens a window that shows the page, whose overlay `build` builds, and drops the batch that
/// creates it.
fn open(app: &mut TestApp, build: fn(&mut Page, &mut Context<Page>) -> AnyElement) -> Entity<Page> {
	let page = app.update(|cx| {
		let page = cx.new(|cx| Page {
			field: cx.focus_handle(),
			inner: cx.focus_handle(),
			open: false,
			build,
			act: |_, _, _| {},
			log: Vec::new(),
		});
		let root = page.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		page
	});
	app.take_batches();
	page
}

/// Clicks the button, which does `act`.
fn act(app: &mut TestApp, page: &Entity<Page>, act: Act) {
	app.update(|cx| page.update(cx, |page, _| page.act = act));
	app.click(BUTTON);
}

fn show(page: &mut Page, _: &mut Window, cx: &mut Context<Page>) {
	page.open = true;
	cx.notify();
}

fn hide(page: &mut Page, _: &mut Window, cx: &mut Context<Page>) {
	page.open = false;
	cx.notify();
}

fn focus_field(page: &mut Page, window: &mut Window, cx: &mut Context<Page>) {
	page.field.focus(window, cx);
}

fn focus(node: NodeId) -> String {
	format!("Focus {{ node: {node:?} }}")
}

/// Which of the page's handles has focus, as the app has it.
fn focused(app: &mut TestApp, page: &Entity<Page>) -> &'static str {
	act(app, page, |page, window, cx| {
		let focused = if page.field.is_focused(window) {
			"field"
		} else if page.inner.is_focused(window) {
			"inner"
		} else if window.focused(cx).is_some() {
			"other"
		} else {
			"none"
		};
		page.log.push(focused);
	});
	let [focused] = logged(app, page)[..] else {
		panic!("`act` logs what has focus, and nothing else is logged");
	};
	focused
}

fn logged(app: &mut TestApp, page: &Entity<Page>) -> Vec<&'static str> {
	app.update(|cx| page.update(cx, |page, _| mem::take(&mut page.log)))
}

#[test]
fn an_overlay_is_a_child_of_the_element_it_is_declared_in_and_goes_with_it() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		overlay()
			.modal()
			.anchor(AnchorSide::Bottom, AnchorAlign::End)
			.anchor_offset(px(4.), px(-2.))
			.edge_margin(px(8.), px(48.))
			.child("Menu")
			.into_any_element()
	});
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	for op in [
		"Create { node: NodeId(4), kind: Overlay }",
		"SetChildren { node: NodeId(2), children: [NodeId(3), NodeId(4)] }",
	] {
		assert!(
			sent.iter().any(|sent| sent == op),
			"{op} is not in {sent:?}"
		);
	}
	let props = sent
		.iter()
		.find(|op| op.starts_with("SetProps { node: NodeId(4)"))
		.expect("the overlay is given props");
	for prop in [
		"Set(OverlayModal(true))",
		"Set(AnchorSide(Some(Bottom)))",
		"Set(AnchorAlign(End))",
		"Set(AnchorOffsetAlong(4.0))",
		"Set(AnchorOffsetAway(-2.0))",
		"Set(OverlayOrder(1))",
		"Set(OverlayEdgeMarginX(8.0))",
		"Set(OverlayEdgeMarginY(48.0))",
		"Set(Focusable(true))",
	] {
		assert!(props.contains(prop), "{prop} is not in {props}");
	}

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(
		sent.iter().any(|op| op == "Delete { node: NodeId(4) }"),
		"{sent:?}"
	);
}

#[test]
fn overlays_are_numbered_in_the_order_they_were_mounted_and_keep_their_number() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		div()
			.child(overlay().id("first").child("First"))
			.into_any_element()
	});
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(
		sent.iter().any(|op| op.contains("Set(OverlayOrder(1))")),
		"{sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = |_, _| {
			div()
				.child(overlay().id("later").child("Later"))
				.child(overlay().id("first").child("First"))
				.into_any_element()
		};
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	let numbered: Vec<&String> = sent
		.iter()
		.filter(|op| op.contains("OverlayOrder"))
		.collect();
	assert_eq!(numbered.len(), 1, "the first keeps its number: {sent:?}");
	assert!(
		numbered[0].contains("Set(OverlayOrder(2))"),
		"the one mounted later comes later, though it comes first in the tree: {sent:?}"
	);
}

#[test]
fn a_click_inside_an_overlay_does_not_bubble_out_of_it() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, show);
	app.click(INNER);
	assert_eq!(logged(&mut app, &page), ["inner"]);
}

#[test]
fn a_touch_outside_a_modal_overlay_runs_its_listeners_for_one() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, show);
	app.click_outside(OVERLAY);
	assert_eq!(logged(&mut app, &page), ["outside"]);
}

#[test]
fn a_touch_outside_a_modal_overlay_with_no_listener_for_one_does_nothing() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		overlay().modal().child("Busy").into_any_element()
	});
	act(&mut app, &page, show);
	app.click_outside(OVERLAY);
	assert_eq!(logged(&mut app, &page), [""; 0]);
}

#[test]
fn a_touch_outside_a_modal_overlay_runs_the_listeners_it_had_when_the_host_was_touched() {
	/// A modal dialog that shows `name`, and logs it and what made the click on a touch outside it.
	fn named(name: &'static str, cx: &mut Context<Page>) -> AnyElement {
		let outside = cx.listener(move |page: &mut Page, event: &ClickEvent, _, _| {
			page.log.push(name);
			page.log.push(match event.source() {
				ClickSource::Touch => "touch",
				ClickSource::Keyboard => "keyboard",
				ClickSource::Accessibility => "accessibility",
				ClickSource::Mouse => "mouse",
			});
		});
		overlay()
			.modal()
			.on_click_outside(outside)
			.child(name)
			.into_any_element()
	}

	let mut app = TestApp::new();
	let page = open(&mut app, |_, cx| named("first", cx));
	act(&mut app, &page, show);
	app.hold_acknowledgements();
	act(&mut app, &page, |page, _, cx| {
		page.build = |_, cx| named("second", cx);
		cx.notify();
	});

	app.click_outside(OVERLAY);
	assert_eq!(logged(&mut app, &page), ["first", "touch"]);
}

#[test]
fn a_click_inside_an_overlay_with_no_listener_of_its_own_does_not_bubble_out_of_it() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, cx| {
		overlay()
			.child(div().id("inner").on_click(log("inner", cx)))
			.into_any_element()
	});
	act(&mut app, &page, show);
	app.click(INNER);
	assert_eq!(logged(&mut app, &page), ["inner"]);
}

/// An overlay with a field that tracks `inner`, which behaves as `behavior` says, and logs how it
/// is dismissed.
fn behaving(page: &mut Page, behavior: OverlayBehavior, cx: &mut Context<Page>) -> AnyElement {
	let dismissed = cx.listener(|page: &mut Page, event: &DismissEvent, _, _| {
		page.log.push(match event {
			DismissEvent::ClickOutside => "dismissed outside",
			DismissEvent::Back => "dismissed back",
			other => {
				panic!("the overlay's behavior turns on no other way to dismiss it: {other:?}")
			}
		});
	});
	overlay()
		.behavior(behavior)
		.on_dismiss(dismissed)
		.child(div().id("inner").track_focus(&page.inner))
		.into_any_element()
}

/// What the batches sent set of the overlay's props.
fn overlay_props(sent: &[String]) -> Vec<&str> {
	let node = format!("SetProps {{ node: {OVERLAY:?}, ");
	sent.iter()
		.filter_map(|op| op.strip_prefix(&node))
		.collect()
}

#[test]
fn an_overlay_s_behaviors_are_sent_each_as_its_own_prop() {
	let mut app = TestApp::new();
	let page = open(&mut app, |page, cx| {
		behaving(page, OverlayBehavior::NONE.block_underneath(true), cx)
	});
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert_eq!(overlay_props(&sent), [
		"props: [Set(OverlayModal(true)), Set(OverlayOrder(1))] }"
	]);

	act(&mut app, &page, |page, _, cx| {
		page.build = |page, cx| behaving(page, OverlayBehavior::NONE.trap_focus(true), cx);
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert_eq!(overlay_props(&sent), [
		"props: [Set(Focusable(true)), Reset(OverlayModal), Set(OverlayTrapsFocus(true))] }"
	]);
}

#[test]
fn an_overlay_that_blocks_what_is_beneath_it_and_traps_no_focus_leaves_focus_where_it_is() {
	let mut app = TestApp::new();
	let page = open(&mut app, |page, cx| {
		behaving(page, OverlayBehavior::MODAL.trap_focus(false), cx)
	});
	act(&mut app, &page, focus_field);
	batches(&mut app);

	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(!sent.contains(&focus(OVERLAY)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn an_overlay_that_traps_focus_and_blocks_nothing_takes_focus_and_gives_it_back() {
	let mut app = TestApp::new();
	let page = open(&mut app, |page, cx| {
		behaving(page, OverlayBehavior::NONE.trap_focus(true), cx)
	});
	act(&mut app, &page, focus_field);
	batches(&mut app);

	act(&mut app, &page, show);
	assert!(batches(&mut app).concat().contains(&focus(OVERLAY)));
	assert_eq!(focused(&mut app, &page), "other");
	act(&mut app, &page, hide);
	assert!(batches(&mut app).concat().contains(&focus(FIELD)));
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_touch_outside_and_back_dismiss_an_overlay_only_as_its_behavior_says() {
	let mut app = TestApp::new();
	let page = open(&mut app, |page, cx| {
		behaving(
			page,
			OverlayBehavior::MODAL
				.dismiss_on_outside(true)
				.dismiss_on_back(true),
			cx,
		)
	});
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(
		sent.iter().any(|op| op.contains("Set(BackHandler(Some(")),
		"an overlay that back dismisses takes back: {sent:?}"
	);
	app.click_outside(OVERLAY);
	app.back(OVERLAY, false);
	assert_eq!(logged(&mut app, &page), [
		"dismissed outside",
		"dismissed back"
	]);

	act(&mut app, &page, |page, _, cx| {
		page.build = |page, cx| behaving(page, OverlayBehavior::MODAL, cx);
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		sent.iter().any(|op| op.contains("Reset(BackHandler)")),
		"an overlay that back does not dismiss gives back up: {sent:?}"
	);
	app.click_outside(OVERLAY);
	assert_eq!(logged(&mut app, &page), [""; 0]);
}

#[test]
fn a_modal_overlay_takes_focus_when_it_is_shown_and_gives_it_back_when_it_goes() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, focus_field);
	assert_eq!(batches(&mut app), [[focus(FIELD)]]);

	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(OVERLAY)),
		"the host focuses the overlay's own view: {sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "other");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn focus_in_a_modal_overlay_goes_back_when_the_overlay_goes() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.focus_changed(Some(INNER));
	assert_eq!(focused(&mut app, &page), "inner");
	app.take_batches();

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn an_element_focused_in_the_turn_that_shows_a_modal_overlay_keeps_focus() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, focus_field);
	app.take_batches();

	act(&mut app, &page, |page, window, cx| {
		show(page, window, cx);
		page.inner.focus(window, cx);
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(INNER)), "{sent:?}");
	assert!(!sent.contains(&focus(OVERLAY)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "inner");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(FIELD)),
		"focus goes back to what the host had focused before the turn: {sent:?}"
	);
}

#[test]
fn a_new_host_focuses_a_modal_overlay_that_is_shown_and_focus_still_goes_back() {
	let mut app = TestApp::new();
	let page = open(&mut app, dialog);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.take_batches();

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(OVERLAY)),
		"the new host is told to focus the overlay: {sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "other");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_in_a_hidden_element_takes_focus_only_while_the_element_is_shown() {
	fn hidden(page: &mut Page, cx: &mut Context<Page>) -> AnyElement {
		div().invisible().child(dialog(page, cx)).into_any_element()
	}
	fn shown(page: &mut Page, cx: &mut Context<Page>) -> AnyElement {
		div().child(dialog(page, cx)).into_any_element()
	}
	let dialog = NodeId(5);
	let mut app = TestApp::new();
	let page = open(&mut app, hidden);
	act(&mut app, &page, focus_field);
	app.take_batches();
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&"Create { node: NodeId(5), kind: Overlay }".to_owned()));
	assert!(
		!sent.iter().any(|op| op.starts_with("Focus")),
		"a hidden overlay moves no focus when it is mounted: {sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "field");

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(FIELD)) && !sent.contains(&focus(dialog)),
		"a new host is told to focus the field: {sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(dialog)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "other");

	act(&mut app, &page, |page, _, cx| {
		page.build = hidden;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

/// A modal dialog with a card in it, and in the card a menu that is an overlay too, with a field
/// that tracks `inner` and is node 7.
fn menu_in_a_dialog(page: &mut Page, _: &mut Context<Page>) -> AnyElement {
	let menu = overlay().child(div().id("inner").track_focus(&page.inner));
	overlay()
		.modal()
		.child(div().id("card").child(menu))
		.into_any_element()
}

#[test]
fn focus_in_an_overlay_inside_a_modal_one_goes_back_when_the_modal_one_goes() {
	let mut app = TestApp::new();
	let page = open(&mut app, menu_in_a_dialog);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.focus_changed(Some(NodeId(7)));
	assert_eq!(focused(&mut app, &page), "inner");
	app.take_batches();

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn focus_in_an_overlay_inside_a_modal_one_goes_back_when_the_modal_one_goes_on_a_new_host() {
	let mut app = TestApp::new();
	let page = open(&mut app, menu_in_a_dialog);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.focus_changed(Some(NodeId(7)));
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(focused(&mut app, &page), "inner");
	app.take_batches();

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

/// Two modal overlays that `build` builds, the lower one mounted first.
const LOWER: NodeId = NodeId(6);
const UPPER: NodeId = NodeId(8);

/// The lower modal overlay, in an element that comes before the upper one.
fn lower() -> Div {
	div().child(overlay().modal().child("Lower"))
}

fn upper() -> impl IntoElement {
	overlay().modal().child("Upper")
}

fn no_focus_moves(sent: &[String]) -> bool {
	!sent
		.iter()
		.any(|op| op.starts_with("Focus") || op.starts_with("Blur"))
}

#[test]
fn a_modal_overlay_beneath_a_shown_one_that_goes_with_focus_in_it_leaves_focus_to_the_host() {
	fn both(page: &mut Page, _: &mut Context<Page>) -> AnyElement {
		let field = div().id("inner").track_focus(&page.inner);
		div()
			.child(div().child(overlay().modal().child(field)))
			.child(upper())
			.into_any_element()
	}
	fn upper_alone(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(div()).child(upper()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, both);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	act(&mut app, &page, |page, window, cx| {
		page.inner.focus(window, cx);
	});
	app.take_batches();

	act(&mut app, &page, |page, _, cx| {
		page.build = upper_alone;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(no_focus_moves(&sent), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "inner");

	app.focus_changed(None);
	assert_eq!(focused(&mut app, &page), "none");
}

#[test]
fn focus_goes_back_past_a_modal_overlay_and_one_inside_it_when_both_go() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		let menu = overlay().modal().child("Menu");
		overlay()
			.modal()
			.child(div().child(menu))
			.into_any_element()
	});
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(NodeId(6))),
		"the menu takes focus: {sent:?}"
	);

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_mounted_after_one_with_a_higher_z_index_is_beneath_it_until_it_goes() {
	fn raised() -> Div {
		div().child(overlay().modal().z_index(1).child("Lower"))
	}
	fn raised_alone(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(raised()).into_any_element()
	}
	fn both(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(raised()).child(upper()).into_any_element()
	}
	fn upper_alone(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(div()).child(upper()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, raised_alone);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(LOWER)), "{sent:?}");
	assert!(
		sent.iter().any(
			|op| op.starts_with(&format!("SetProps {{ node: {LOWER:?},"))
				&& op.contains("Set(OverlayZIndex(1))")
		),
		"{sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = both;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		no_focus_moves(&sent),
		"focus stays in the overlay with the higher z-index: {sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = upper_alone;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(UPPER)), "{sent:?}");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_raised_above_the_topmost_one_takes_focus_and_keeps_it_as_that_one_goes() {
	fn raised() -> Div {
		div().child(overlay().modal().z_index(1).child("Lower"))
	}
	fn both(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).child(upper()).into_any_element()
	}
	fn lower_raised(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(raised()).child(upper()).into_any_element()
	}
	fn lower_raised_alone(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(raised()).child(div()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, both);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(UPPER)), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = lower_raised;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(LOWER)), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = lower_raised_alone;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		no_focus_moves(&sent),
		"focus stays in the overlay raised above the one that goes: {sent:?}"
	);

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_shown_beneath_a_shown_one_takes_focus_only_when_that_one_goes() {
	fn upper_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div()
			.child(lower().invisible())
			.child(upper())
			.into_any_element()
	}
	fn both_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).child(upper()).into_any_element()
	}
	fn lower_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, upper_shown);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(UPPER)), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = both_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		no_focus_moves(&sent),
		"focus stays in the upper one: {sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = lower_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(LOWER)), "{sent:?}");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn hiding_a_modal_overlay_beneath_a_shown_one_leaves_focus_in_that_one() {
	fn both_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).child(upper()).into_any_element()
	}
	fn upper_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div()
			.child(lower().hidden())
			.child(upper())
			.into_any_element()
	}
	fn none_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower().hidden()).into_any_element()
	}
	fn lower_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, both_shown);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(UPPER)), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = upper_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		no_focus_moves(&sent),
		"focus stays in the upper one: {sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = none_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(FIELD)),
		"focus goes back past the hidden one: {sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "field");

	act(&mut app, &page, |page, _, cx| {
		page.build = lower_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(LOWER)), "{sent:?}");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
}

#[test]
fn an_element_focused_in_the_upper_of_two_modal_overlays_shown_at_once_keeps_focus() {
	let mut app = TestApp::new();
	let page = open(&mut app, |page, _| {
		let upper = overlay()
			.modal()
			.child(div().id("inner").track_focus(&page.inner));
		div().child(lower()).child(upper).into_any_element()
	});
	act(&mut app, &page, focus_field);
	app.take_batches();

	act(&mut app, &page, |page, window, cx| {
		show(page, window, cx);
		page.inner.focus(window, cx);
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(NodeId(9))), "{sent:?}");
	assert!(
		!sent.contains(&focus(LOWER)) && !sent.contains(&focus(UPPER)),
		"{sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "inner");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(FIELD)),
		"focus goes back past both: {sent:?}"
	);
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn closing_a_modal_menu_shown_with_its_dialog_gives_focus_to_the_dialog() {
	fn with_menu(page: &mut Page, _: &mut Context<Page>) -> AnyElement {
		let menu = overlay()
			.modal()
			.child(div().id("inner").track_focus(&page.inner));
		overlay()
			.modal()
			.child(div().child(menu))
			.into_any_element()
	}
	fn without_menu(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		overlay().modal().child(div()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, with_menu);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, |page, window, cx| {
		show(page, window, cx);
		page.inner.focus(window, cx);
	});
	assert_eq!(focused(&mut app, &page), "inner");
	app.take_batches();

	act(&mut app, &page, |page, _, cx| {
		page.build = without_menu;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(OVERLAY)), "{sent:?}");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_that_replaces_another_with_an_element_in_it_focused_gives_focus_back_past_it() {
	fn first(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		overlay().modal().child("First").into_any_element()
	}
	fn second(page: &mut Page, _: &mut Context<Page>) -> AnyElement {
		let second = overlay()
			.modal()
			.child(div().id("inner").track_focus(&page.inner));
		div().child(second).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, first);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.take_batches();

	act(&mut app, &page, |page, window, cx| {
		page.build = second;
		page.inner.focus(window, cx);
		cx.notify();
	});
	assert_eq!(focused(&mut app, &page), "inner");
	app.take_batches();

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn a_modal_overlay_shown_beneath_two_shown_ones_keeps_its_place_as_they_go() {
	fn middle() -> impl IntoElement {
		overlay().modal().id("middle").child("Middle")
	}
	fn top() -> impl IntoElement {
		overlay().modal().id("top").child("Top")
	}
	fn two_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div()
			.child(lower().invisible())
			.child(middle())
			.child(top())
			.into_any_element()
	}
	fn three_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div()
			.child(lower())
			.child(middle())
			.child(top())
			.into_any_element()
	}
	fn without_middle(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).child(top()).into_any_element()
	}
	fn lower_shown(_: &mut Page, _: &mut Context<Page>) -> AnyElement {
		div().child(lower()).into_any_element()
	}
	let mut app = TestApp::new();
	let page = open(&mut app, two_shown);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	let sent = batches(&mut app).concat();
	assert!(
		sent.contains(&focus(NodeId(10))),
		"the top one takes focus: {sent:?}"
	);

	act(&mut app, &page, |page, _, cx| {
		page.build = three_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(no_focus_moves(&sent), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = without_middle;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(no_focus_moves(&sent), "{sent:?}");

	act(&mut app, &page, |page, _, cx| {
		page.build = lower_shown;
		cx.notify();
	});
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(LOWER)), "{sent:?}");

	act(&mut app, &page, hide);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(FIELD)), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn an_overlay_in_a_row_is_mounted_with_the_row_and_deleted_with_it() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		gpui::uniform_list("rows", 10, |rows, _, _| {
			rows.map(|row| div().child(overlay().child(format!("Menu {row}"))))
				.collect::<Vec<_>>()
		})
		.into_any_element()
	});
	act(&mut app, &page, show);
	app.take_batches();

	let list = OVERLAY;
	app.list_range(list, 1, 0..1);
	let sent = batches(&mut app).concat();
	let created: Vec<&String> = sent.iter().filter(|op| op.starts_with("Create")).collect();
	assert_eq!(
		created,
		[
			"Create { node: NodeId(5), kind: Container }",
			"Create { node: NodeId(6), kind: Overlay }",
			"Create { node: NodeId(7), kind: Text }",
		],
		"{sent:?}"
	);

	app.release_row(list, NodeId(5));
	let sent = batches(&mut app).concat();
	for deleted in [5, 6, 7] {
		let op = format!("Delete {{ node: NodeId({deleted}) }}");
		assert!(sent.contains(&op), "{op} is not in {sent:?}");
	}
}

#[test]
fn a_modal_overlay_in_a_row_takes_focus_when_the_row_is_shown() {
	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		gpui::uniform_list("rows", 10, |rows, _, _| {
			rows.map(|row| div().child(overlay().modal().child(format!("Menu {row}"))))
				.collect::<Vec<_>>()
		})
		.into_any_element()
	});
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	app.take_batches();

	app.list_range(OVERLAY, 1, 0..1);
	let sent = batches(&mut app).concat();
	assert!(sent.contains(&focus(NodeId(6))), "{sent:?}");
	assert_eq!(focused(&mut app, &page), "other");
}

#[test]
fn a_hidden_modal_overlay_that_goes_leaves_where_focus_goes_back_to_from_one_above_it() {
	fn with_hidden(page: &mut Page, cx: &mut Context<Page>) -> AnyElement {
		div()
			.child(div().invisible().child(overlay().modal().child("Hidden")))
			.child(dialog(page, cx))
			.into_any_element()
	}
	fn without_hidden(page: &mut Page, cx: &mut Context<Page>) -> AnyElement {
		div()
			.child(div().invisible())
			.child(dialog(page, cx))
			.into_any_element()
	}

	let mut app = TestApp::new();
	let page = open(&mut app, with_hidden);
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	assert_eq!(focused(&mut app, &page), "other");
	act(&mut app, &page, |page, _, cx| {
		page.build = without_hidden;
		cx.notify();
	});

	act(&mut app, &page, hide);
	assert_eq!(focused(&mut app, &page), "field");
}

#[test]
fn focus_goes_back_down_modal_overlays_in_the_order_they_were_mounted_not_their_order_in_the_tree()
{
	fn modal(id: &'static str) -> impl IntoElement {
		overlay().modal().id(id).child(id)
	}
	fn rebuild(
		app: &mut TestApp, page: &Entity<Page>,
		build: fn(&mut Page, &mut Context<Page>) -> AnyElement,
	) {
		app.update(|cx| {
			page.update(cx, |page, cx| {
				page.build = build;
				cx.notify();
			});
		});
	}

	let mut app = TestApp::new();
	let page = open(&mut app, |_, _| {
		div().child(modal("x")).child(modal("y")).into_any_element()
	});
	act(&mut app, &page, focus_field);
	act(&mut app, &page, show);
	rebuild(&mut app, &page, |_, _| {
		div()
			.child(modal("x"))
			.child(modal("z"))
			.child(modal("y"))
			.into_any_element()
	});
	// x goes from beneath y and z. Focus was to go back from y to where x had it, and still does,
	// though z, mounted after y, comes before it in the tree.
	rebuild(&mut app, &page, |_, _| {
		div().child(modal("z")).child(modal("y")).into_any_element()
	});

	rebuild(&mut app, &page, |_, _| {
		div().child(modal("y")).into_any_element()
	});
	assert_eq!(focused(&mut app, &page), "other", "y has focus");
	rebuild(&mut app, &page, |_, _| div().into_any_element());
	assert_eq!(focused(&mut app, &page), "field");
}
