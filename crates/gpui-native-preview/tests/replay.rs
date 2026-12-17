//! What a user's taps, typing and backs do to an app in a preview.

use gpui::native::{
	AccessibleElement, BackHandlingElement, Role, TextInputState, Toggled, overlay, text_input,
};
use gpui::prelude::*;
use gpui::{App, ClickEvent, Entity, Window, WindowOptions, div, px, rgba};
use gpui_native_preview::{Error, NodeKind, Preview, Query, ViewNode};

#[test]
fn a_tap_on_a_tag_a_text_or_a_point_clicks_what_is_there() {
	let mut preview = counter();

	preview.tap_tag("add-one").expect("the button takes a tap");
	preview
		.tap_text("Add one")
		.expect("the button's text is in it");
	assert_eq!(text_of(&mut preview, "count"), "Count: 2");

	let reset = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("reset")
	});
	let (x, y) = reset.bounds.center();
	preview.tap(x, y).expect("the reset button is there");

	assert_eq!(text_of(&mut preview, "count"), "Count: 0");
	let last_click = find(&mut preview, |node| {
		node.text.as_deref() == Some("Last click: touch")
	});
	assert_eq!(last_click.kind, NodeKind::Text);
}

#[test]
fn a_tap_that_clicks_nothing_is_refused() {
	let mut preview = counter();

	assert_eq!(
		preview.tap_tag("missing"),
		Err(Error::NotFound(Query::Tag("missing".to_owned())))
	);
	let count = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("count")
	});
	assert_eq!(preview.tap_tag("count"), Err(Error::NotClickable(count.id)));
	assert_eq!(preview.tap(5., 5.), Err(Error::NothingAt { x: 5., y: 5. }));
	assert_eq!(
		preview.tap(-1., 100.),
		Err(Error::NothingAt { x: -1., y: 100. })
	);
	assert_eq!(
		Error::NotFound(Query::Label("Add".to_owned())).to_string(),
		"no node on the screen has the label \"Add\""
	);

	assert_eq!(text_of(&mut preview, "count"), "Count: 0");
}

/// A button, with an overlay above it.
struct Page {
	above: Above,
	clicked: Vec<&'static str>,
}

#[derive(Clone, Copy)]
enum Above {
	/// A menu that is not modal, which shows an item.
	Menu,
	/// A modal dialog, which shows an OK button.
	Dialog,
}

impl Render for Page {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let record = |what: &'static str| {
			cx.listener(move |page: &mut Self, _: &ClickEvent, _, cx| {
				page.clicked.push(what);
				cx.notify();
			})
		};
		let menu = overlay()
			.on_click_outside(record("outside the menu"))
			.child(
				div()
					.id("item")
					.mt(px(200.))
					.on_click(record("item"))
					.child("Item"),
			);
		let dialog = overlay()
			.modal()
			.flex()
			.items_center()
			.justify_center()
			.bg(rgba(0x0000_0080))
			.on_click_outside(record("outside the dialog"))
			.child(
				div()
					.id("ok")
					.w(px(100.))
					.on_click(record("ok"))
					.child("OK"),
			);
		let beneath = div()
			.id("beneath")
			.test_tag("beneath")
			.h(px(100.))
			.on_click(record("beneath"))
			.child("Beneath");
		let page = div().size_full().child(beneath);
		match self.above {
			Above::Menu => page.child(menu),
			Above::Dialog => page.child(dialog),
		}
	}
}

fn page(above: Above) -> (Preview, Entity<Page>) {
	open(|_| Page {
		above,
		clicked: Vec::new(),
	})
}

fn clicked(preview: &mut Preview, page: &Entity<Page>) -> Vec<&'static str> {
	preview
		.app()
		.update(|cx| page.update(cx, |page, _| page.clicked.split_off(0)))
}

#[test]
fn a_modal_overlay_takes_every_tap_and_is_drawn_above() {
	let (mut preview, page) = page(Above::Dialog);
	assert!(preview.svg().contains(">OK</text>"));

	preview
		.tap(10., 10.)
		.expect("the dialog takes a tap outside it");
	assert_eq!(clicked(&mut preview, &page), ["outside the dialog"]);

	let beneath = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("beneath")
	});
	assert_eq!(
		preview.tap_tag("beneath"),
		Err(Error::NotClickable(beneath.id))
	);
	preview
		.tap_text("OK")
		.expect("the dialog's button takes a tap");
	assert_eq!(clicked(&mut preview, &page), ["ok"]);
}

#[test]
fn a_tap_outside_an_overlay_that_is_not_modal_goes_on_beneath() {
	let (mut preview, page) = page(Above::Menu);

	preview
		.tap(10., 10.)
		.expect("the button beneath the menu takes a tap");
	assert_eq!(clicked(&mut preview, &page), [
		"outside the menu",
		"beneath"
	]);

	preview
		.tap_text("Item")
		.expect("the menu's item takes a tap");
	assert_eq!(clicked(&mut preview, &page), ["item"]);
}

/// A field for a name, which the screen greets and a button clears, a disabled field, a checkbox,
/// and a button that is disabled.
struct Form {
	name: Entity<TextInputState>,
	locked: Entity<TextInputState>,
	subscribed: bool,
}

impl Render for Form {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.subscribed = !form.subscribed;
			cx.notify();
		});
		let clear = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.name.update(cx, |name, cx| name.set_text("", cx));
		});
		let subscribed = self.subscribed;
		let greeting = format!("Hello, {}", self.name.read(cx).text());
		div()
			.flex()
			.flex_col()
			.size_full()
			.child(div().test_tag("name").child(text_input(&self.name)))
			.child(greeting)
			.child(div().id("clear").on_click(clear).child("Clear"))
			.child(text_input(&self.locked).test_tag("locked").disabled(true))
			.child(
				div()
					.id("subscribe")
					.test_tag("subscribe")
					.accessibility(|a| a.role(Role::Checkbox).checked(subscribed))
					.on_click(toggle)
					.child("Subscribe"),
			)
			.child(
				div()
					.id("send")
					.test_tag("send")
					.accessibility(|a| a.role(Role::Button).label("Send it").disabled(true))
					.child("Send"),
			)
	}
}

fn form() -> (Preview, Entity<Form>) {
	open(|cx| Form {
		name: cx.new(TextInputState::new),
		locked: cx.new(TextInputState::new),
		subscribed: false,
	})
}

#[test]
fn text_entered_in_a_field_reaches_the_app() {
	let (mut preview, form) = form();

	preview
		.enter_text("name", "Ada")
		.expect("the name field takes text");
	preview
		.enter_text("name", "Ada Lovelace")
		.expect("the name field takes more text");

	let name = preview
		.app()
		.update(|cx| form.read(cx).name.read(cx).text().clone());
	assert_eq!(name, "Ada Lovelace");
	let input = find(&mut preview, |node| node.kind == NodeKind::TextInput);
	assert_eq!(input.text.as_deref(), Some("Ada Lovelace"));
	find(&mut preview, |node| {
		node.text.as_deref() == Some("Hello, Ada Lovelace")
	});
	assert!(preview.svg().contains(">Ada Lovelace</text>"));

	preview
		.tap_text("Clear")
		.expect("the clear button takes a tap");

	let input = find(&mut preview, |node| node.kind == NodeKind::TextInput);
	assert_eq!(
		input.text.as_deref(),
		Some(""),
		"the app sets the text of the revision it heard of last"
	);
}

#[test]
fn text_is_refused_where_no_field_takes_it() {
	let (mut preview, _form) = form();
	let locked = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("locked")
	});
	let subscribe = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("subscribe")
	});

	assert_eq!(
		preview.enter_text("locked", "x"),
		Err(Error::NotEditable(locked.id))
	);
	assert_eq!(
		preview.enter_text("subscribe", "x"),
		Err(Error::NotEditable(subscribe.id))
	);
	assert_eq!(
		preview.enter_text("missing", "x"),
		Err(Error::NotFound(Query::Tag("missing".to_owned())))
	);
	assert_eq!(locked.text.as_deref(), Some(""));
}

#[test]
fn the_tree_tells_what_each_node_is_to_the_user() {
	let (mut preview, _form) = form();

	let subscribe = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("subscribe")
	});
	assert_eq!(subscribe.role, Some(Role::Checkbox));
	assert_eq!(subscribe.checked, Some(Toggled::False));
	assert!(subscribe.clickable);
	let send = find(&mut preview, |node| {
		node.label.as_deref() == Some("Send it")
	});
	assert_eq!(send.role, Some(Role::Button));
	assert!(send.disabled);
	assert!(!send.clickable);

	preview
		.tap_label("Send it")
		.expect_err("a disabled button has no click listener");
	preview
		.tap_tag("subscribe")
		.expect("the checkbox takes a tap");

	let subscribe = find(&mut preview, |node| {
		node.test_tag.as_deref() == Some("subscribe")
	});
	assert_eq!(subscribe.checked, Some(Toggled::True));
	let dump = preview.tree().expect("the form has a window").to_string();
	assert!(
		dump.contains(" tag=\"send\" label=\"Send it\" role=Button disabled\n"),
		"{dump}"
	);
}

/// A page that takes back, with a modal dialog over it as `dialog` says.
struct Pages {
	dialog: Dialog,
	backs: Vec<&'static str>,
}

#[derive(Clone, Copy)]
enum Dialog {
	Closed,
	Open,
	/// Open, and taking back.
	TakingBack,
}

impl Render for Pages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let record = |what: &'static str| {
			cx.listener(move |pages: &mut Self, _, _, cx| {
				pages.backs.push(what);
				cx.notify();
			})
		};
		let page = div().id("page").size_full().on_back(record("page"));
		let dialog = div().id("dialog").child("Dialog");
		match self.dialog {
			Dialog::Closed => page,
			Dialog::Open => page.child(overlay().modal().child(dialog)),
			Dialog::TakingBack => {
				page.child(overlay().modal().child(dialog.on_back(record("dialog"))))
			}
		}
	}
}

fn back(dialog: Dialog) -> Result<Vec<&'static str>, Error> {
	let (mut preview, pages) = open(|_| Pages {
		dialog,
		backs: Vec::new(),
	});
	preview.back()?;
	Ok(preview.app().update(|cx| pages.read(cx).backs.clone()))
}

#[test]
fn back_goes_to_the_last_handler_beneath_no_modal_overlay() {
	assert_eq!(back(Dialog::Closed), Ok(vec!["page"]));
	assert_eq!(back(Dialog::TakingBack), Ok(vec!["dialog"]));
	assert_eq!(back(Dialog::Open), Err(Error::NoBackHandler));
	assert_eq!(counter().back(), Err(Error::NoBackHandler));
}

/// Opens a window of the view that `view` makes, on a screen 400 dp wide and 600 dp tall.
fn open<V: Render>(view: impl FnOnce(&mut App) -> V) -> (Preview, Entity<V>) {
	let mut preview = Preview::new(400., 600.);
	let opened = preview
		.app()
		.update(|cx| {
			let opened = cx.new(|cx| view(cx));
			let root = opened.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.map(|_| opened)
		})
		.expect("the app has no window yet");
	(preview, opened)
}

fn counter() -> Preview {
	let mut preview = Preview::new(412., 915.);
	preview
		.app()
		.update(counter::open)
		.expect("the app has no window yet");
	preview
}

/// The first node on the screen, depth first, that `matches`.
fn find(preview: &mut Preview, matches: impl FnMut(&ViewNode) -> bool) -> ViewNode {
	let tree = preview.tree().expect("the app has a window");
	tree.find(matches)
		.expect("the screen shows a node that matches")
		.clone()
}

/// The text of the text in the node tagged `tag`.
fn text_of(preview: &mut Preview, tag: &str) -> String {
	let tagged = find(preview, |node| node.test_tag.as_deref() == Some(tag));
	let text = tagged.find(|node| node.kind == NodeKind::Text);
	text.and_then(|text| text.text.clone())
		.expect("the tagged node has a text in it")
}
