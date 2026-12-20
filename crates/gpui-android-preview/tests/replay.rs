//! What a user's taps, typing and backs do to an app in a preview.

use gpui::android::{
	AccessibleElement, AttachmentId, BackHandlingElement, HostEvent, Role, TextInputEvent,
	TextInputState, Toggled, overlay, text_input,
};
use gpui::prelude::*;
use gpui::{ClickEvent, Entity, SharedString, Window, WindowOptions, div, px, rgba};
use gpui_android_preview::{Error, NodeKind, Preview, Query, ViewNode};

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
		"no node on the screen that a user can reach has the label \"Add\""
	);

	assert_eq!(text_of(&mut preview, "count"), "Count: 0");
}

/// A button, with the overlays `above` over it, each mounted after those before it.
struct Page {
	above: Vec<Above>,
	clicked: Vec<&'static str>,
}

#[derive(Clone, Copy, PartialEq)]
enum Above {
	/// A menu that is not modal, which shows an item and closes on a touch outside it.
	Menu,
	/// The menu, with a submenu declared in its item, which is not modal either and shows an item
	/// of its own.
	MenuWithSubmenu,
	/// The menu, stacked above the overlays mounted after it by its z-index.
	RaisedMenu,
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
		let beneath = div()
			.id("beneath")
			.test_tag("beneath")
			.h(px(100.))
			.on_click(record("beneath"))
			.child("Beneath");
		let mut page = div().size_full().child(beneath);
		for &above in &self.above {
			let overlay = match above {
				Above::Menu | Above::MenuWithSubmenu | Above::RaisedMenu => {
					let close = cx.listener(|page: &mut Self, _: &ClickEvent, _, cx| {
						page.clicked.push("outside the menu");
						page.above.retain(|&above| above == Above::Dialog);
						cx.notify();
					});
					let subitem = div()
						.id("subitem")
						.mt(px(300.))
						.on_click(record("subitem"))
						.child("Subitem");
					let item = div()
						.id("item")
						.mt(px(200.))
						.on_click(record("item"))
						.child("Item")
						.when(above == Above::MenuWithSubmenu, |item| {
							item.child(overlay().child(subitem))
						});
					overlay()
						.when(above == Above::RaisedMenu, |menu| menu.z_index(1))
						.on_click_outside(close)
						.id("menu")
						.child(item)
				}
				Above::Dialog => overlay()
					.modal()
					.flex()
					.items_center()
					.justify_center()
					.bg(rgba(0x0000_0080))
					.on_click_outside(record("outside the dialog"))
					.id("dialog")
					.child(
						div()
							.id("ok")
							.w(px(100.))
							.on_click(record("ok"))
							.child("OK"),
					),
			};
			page = page.child(overlay);
		}
		page
	}
}

fn page(above: Vec<Above>) -> (Preview, Entity<Page>) {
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
	let (mut preview, page) = page(vec![Above::Dialog]);
	assert!(preview.svg().contains(">OK</text>"));

	preview
		.tap(10., 10.)
		.expect("the dialog takes a tap outside it");
	assert_eq!(clicked(&mut preview, &page), ["outside the dialog"]);

	assert_eq!(
		preview.tap_tag("beneath"),
		Err(Error::NotFound(Query::Tag("beneath".to_owned())))
	);
	preview
		.tap_text("OK")
		.expect("the dialog's button takes a tap");
	assert_eq!(clicked(&mut preview, &page), ["ok"]);
}

#[test]
fn a_tap_outside_an_overlay_that_is_not_modal_goes_on_beneath() {
	let (mut preview, page) = page(vec![Above::Menu]);

	preview
		.tap_text("Item")
		.expect("the menu's item takes a tap");
	assert_eq!(clicked(&mut preview, &page), ["item"]);

	preview
		.tap(10., 10.)
		.expect("the button beneath the menu takes a tap");
	assert_eq!(clicked(&mut preview, &page), [
		"outside the menu",
		"beneath"
	]);
}

#[test]
fn a_tap_on_an_overlay_beneath_a_modal_one_is_outside_both() {
	let (mut preview, page) = page(vec![Above::Menu, Above::Dialog]);
	let item = find(&mut preview, |node| node.text.as_deref() == Some("Item"));

	assert_eq!(
		preview.tap_text("Item"),
		Err(Error::NotFound(Query::Text("Item".to_owned())))
	);
	let (x, y) = item.bounds.center();
	preview
		.tap(x, y)
		.expect("the dialog takes a tap outside it");

	assert_eq!(clicked(&mut preview, &page), [
		"outside the menu",
		"outside the dialog"
	]);
}

#[test]
fn an_overlay_with_a_higher_z_index_is_above_a_modal_one_mounted_after_it() {
	let (mut preview, page) = page(vec![Above::RaisedMenu, Above::Dialog]);

	preview
		.tap_text("Item")
		.expect("the menu above the dialog takes a tap");

	assert_eq!(clicked(&mut preview, &page), ["item"]);
}

#[test]
fn a_tap_whose_node_goes_as_the_tap_goes_down_clicks_nothing() {
	let (mut preview, page) = page(vec![Above::MenuWithSubmenu]);

	preview
		.tap_text("Subitem")
		.expect("the submenu's item takes a tap");

	assert_eq!(
		clicked(&mut preview, &page),
		["outside the menu"],
		"the menu closes, and the submenu with it, before the tap ends"
	);
}

/// A field for a name in a row that is clickable, which the screen greets and a button clears, a
/// disabled field, a checkbox, and a button that is disabled.
struct Form {
	name: Entity<TextInputState>,
	locked: Entity<TextInputState>,
	subscribed: bool,
	row_clicked: bool,
}

impl Render for Form {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.subscribed = !form.subscribed;
			cx.notify();
		});
		let clear = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.name.update(cx, |name, cx| name.set_text("", cx));
		});
		let click_row = cx.listener(|form: &mut Self, _: &ClickEvent, _, cx| {
			form.row_clicked = true;
			cx.notify();
		});
		let subscribed = self.subscribed;
		let name = self.name.read(cx);
		let greeting = format!("Hello, {}", name.text());
		let focus = if name.focus_handle().is_focused(window) {
			"The name has focus"
		} else {
			"The name has no focus"
		};
		let row = div()
			.id("name-row")
			.test_tag("name")
			.on_click(click_row)
			.child(text_input(&self.name).w_full());
		div()
			.flex()
			.flex_col()
			.size_full()
			.child(row)
			.child(greeting)
			.child(focus)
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
		row_clicked: false,
	})
}

#[test]
fn a_tap_on_a_text_input_focuses_it_and_clicks_nothing_beneath() {
	let (mut preview, form) = form();

	preview
		.tap_tag("name")
		.expect("the name field in the row takes a tap");

	find(&mut preview, |node| {
		node.text.as_deref() == Some("The name has focus")
	});
	let row_clicked = preview.app().update(|cx| form.read(cx).row_clicked);
	assert!(!row_clicked, "the field keeps the tap from its row");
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

/// A field whose text the app keeps each time the user submits it.
struct Search {
	query: Entity<TextInputState>,
	submitted: Vec<SharedString>,
}

impl Render for Search {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		text_input(&self.query).test_tag("query")
	}
}

#[test]
fn text_submitted_in_a_field_reaches_the_app() {
	let (mut preview, search) = open(|cx| {
		let query = cx.new(TextInputState::new);
		cx.subscribe(&query, |search: &mut Search, _, event, _| {
			if let TextInputEvent::Submit { text } = event {
				search.submitted.push(text.clone());
			}
		})
		.detach();
		Search {
			query,
			submitted: Vec::new(),
		}
	});

	preview
		.enter_text("query", "lovelace")
		.expect("the field takes text");
	preview.submit_text("query").expect("the field submits");

	let submitted = preview.app().update(|cx| search.read(cx).submitted.clone());
	assert_eq!(submitted, ["lovelace"]);
	assert_eq!(
		preview.submit_text("missing"),
		Err(Error::NotFound(Query::Tag("missing".to_owned())))
	);
}

struct Label(&'static str);

impl Render for Label {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().size_full().child(self.0)
	}
}

#[test]
fn the_screen_is_the_window_of_the_host_that_the_user_acts_on() {
	let mut preview = counter();
	let second = AttachmentId(2);
	preview.app().send(HostEvent::Attached {
		attachment: second,
		window: Some("second".into()),
		environment: Box::default(),
	});
	let options = WindowOptions {
		name: Some("second".into()),
	};
	preview
		.app()
		.update(|cx| cx.open_window(options, |_, cx| cx.new(|_| Label("Second"))))
		.expect("no window has that name yet");

	assert!(preview.find(&Query::Text("Second".to_owned())).is_some());
	preview.app().use_host(AttachmentId(1));
	preview.tap_tag("add-one").expect("the counter takes a tap");
	let batches = preview.sync_batches();

	assert!(!batches.is_empty(), "the tap drew the count again");
	assert_eq!(text_of(&mut preview, "count"), "Count: 1");
	preview.app().use_host(second);
	assert!(preview.find(&Query::Text("Second".to_owned())).is_some());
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
fn open<V: Render>(view: impl FnOnce(&mut Context<V>) -> V) -> (Preview, Entity<V>) {
	let mut preview = Preview::new(400., 600.);
	let opened = preview
		.app()
		.update(|cx| {
			let opened = cx.new(view);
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
