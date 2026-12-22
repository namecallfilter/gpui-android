//! The menu of extras, which closes as focus or a finger goes elsewhere, and the fader, which is set
//! where it is clicked.

use gpui::android::{BatchSeq, ClickSource, HostEvent, NodeId, PointerPhase, TestApp};
use gpui::{Bounds, Modifiers, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn open() -> TestApp {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	app.window_active(true);
	app
}

fn tagged(app: &TestApp, tag: &str) -> NodeId {
	app.find_tag(tag).expect("each control is tagged")
}

/// The last text that starts with `start` that the app shows since the last call, and the last batch.
fn last(app: &mut TestApp, start: &str) -> (Option<String>, BatchSeq) {
	let mut last = (None, BatchSeq(0));
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		last.1 = batch.header().seq;
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(text)) = change
					&& text.starts_with(start)
				{
					last.0 = Some(text.to_owned());
				}
			}
		}
	}
	last
}

/// What the app focused since the last call.
fn focused(app: &mut TestApp) -> Vec<NodeId> {
	let mut focused = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		focused.extend(batch.ops().filter_map(|op| match op {
			Op::Focus { node } => Some(node),
			_ => None,
		}));
	}
	focused
}

/// Clicks the view of `node` with a mouse, as the batch `seq` left it.
fn click_with_mouse(app: &mut TestApp, seq: BatchSeq, node: NodeId, modifiers: Modifiers) {
	let attachment = app.host().expect("the app has a host");
	app.send(HostEvent::Click {
		attachment,
		seq,
		node,
		source: ClickSource::Mouse,
		x: 0.,
		y: 0.,
		modifiers,
		click_count: 1,
	});
}

#[test]
fn a_tap_adds_an_extra_and_a_click_picks_it_alone_unless_ctrl_is_held() {
	let mut app = open();
	app.click(tagged(&app, "extras"));
	let [milk, honey, lemon] = [0, 1, 2].map(|extra| tagged(&app, &format!("extra-{extra}")));

	app.click(milk);
	app.click(honey);
	assert_eq!(
		last(&mut app, "Extras").0.as_deref(),
		Some("Extras: Milk, Honey")
	);
	app.click(milk);
	let (shown, seq) = last(&mut app, "Extras");
	assert_eq!(shown.as_deref(), Some("Extras: Honey"));

	click_with_mouse(&mut app, seq, lemon, Modifiers::none());
	let (shown, seq) = last(&mut app, "Extras");
	assert_eq!(shown.as_deref(), Some("Extras: Lemon"));
	click_with_mouse(&mut app, seq, milk, Modifiers::control());
	assert_eq!(
		last(&mut app, "Extras").0.as_deref(),
		Some("Extras: Milk, Lemon")
	);
}

#[test]
fn the_menu_closes_as_a_finger_comes_down_elsewhere() {
	let mut app = open();
	let menu = tagged(&app, "extras");
	app.click(menu);
	app.pointer(Some(menu), PointerPhase::Down, 0., 0.);
	assert!(app.find_tag("extra-0").is_some());

	app.pointer(None, PointerPhase::Down, 0., 0.);
	assert_eq!(app.find_tag("extra-0"), None);
}

#[test]
fn the_menu_closes_as_a_keyboard_moves_on_from_it() {
	let mut app = open();
	app.click(tagged(&app, "extras"));
	app.focus_changed(Some(tagged(&app, "extra-0")));
	app.focus_changed(Some(tagged(&app, "extra-2")));
	assert!(app.find_tag("extra-0").is_some());

	app.take_batches();
	app.focus_changed(Some(tagged(&app, "wifi")));
	assert_eq!(app.find_tag("extra-0"), None);
	assert_eq!(focused(&mut app), [], "focus stays where it moved to");
}

#[test]
fn a_keyboard_goes_on_from_the_menu_that_escape_closed() {
	let mut app = open();
	let menu = tagged(&app, "extras");
	app.click(menu);
	app.focus_changed(Some(tagged(&app, "extra-1")));
	app.take_batches();

	app.key_down("escape");
	assert_eq!(app.find_tag("extra-0"), None);
	assert_eq!(focused(&mut app), [menu]);
}

#[test]
fn the_fader_is_set_where_it_is_clicked_and_in_the_middle_by_a_double_click() {
	let mut app = open();
	let fader = tagged(&app, "fader");
	app.laid_out_in_window(
		fader,
		Bounds::new(point(px(100.), px(500.)), size(px(200.), px(32.))),
	);
	let (mut shown, mut seq) = last(&mut app, "Volume");
	assert_eq!(shown.as_deref(), Some("Volume 50%"));

	for (x, click_count, volume) in [
		(150., 1, "Volume 25%"),
		(250., 1, "Volume 75%"),
		(250., 2, "Volume 50%"),
		(90., 1, "Volume 0%"),
	] {
		let attachment = app.host().expect("the app has a host");
		app.send(HostEvent::Click {
			attachment,
			seq,
			node: fader,
			source: ClickSource::Touch,
			x,
			y: 510.,
			modifiers: Modifiers::none(),
			click_count,
		});
		(shown, seq) = last(&mut app, "Volume");
		assert_eq!(shown.as_deref(), Some(volume));
	}
}
