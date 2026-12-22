use gpui::android::TestApp;
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, NodeId, Op, Prop, PropChange, PropId, RevealAt};

/// Each node that the app scrolls to, with where along the strip it goes.
fn scrolled_to(app: &mut TestApp) -> Vec<(NodeId, RevealAt)> {
	let mut nodes = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::ScrollToNode { target, x, .. } = op {
				nodes.push((target, x));
			}
		}
	}
	nodes
}

#[test]
fn the_strip_scrolls_to_the_day_that_is_tapped_and_back_to_today() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let today = app.find_tag("day-14").expect("each day is tagged");
	let later = app.find_tag("day-20").expect("each day is tagged");
	assert_eq!(scrolled_to(&mut app), []);

	app.click(later);
	assert_eq!(scrolled_to(&mut app), [(later, RevealAt::Nearest)]);
	app.click(app.find_tag("today").expect("the button is tagged"));
	assert_eq!(scrolled_to(&mut app), [(today, RevealAt::Start)]);
}

/// What the batches since the last call say of the strip and its arrows.
#[derive(Debug, Default, PartialEq)]
struct Paging {
	/// How far along the strip it is scrolled.
	scrolled: Option<f32>,
	/// Each node that is disabled or enabled, with whether it is disabled.
	disabled: Vec<(NodeId, bool)>,
}

fn paging(app: &mut TestApp) -> Paging {
	let mut paging = Paging::default();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::ScrollTo { x, .. } => paging.scrolled = Some(x),
				Op::SetProps { node, props } => {
					paging
						.disabled
						.extend(props.filter_map(|change| match change {
							PropChange::Set(Prop::Disabled(disabled)) => Some((node, disabled)),
							PropChange::Reset(PropId::Disabled) => Some((node, false)),
							_ => None,
						}));
				}
				_ => {}
			}
		}
	}
	paging
}

#[test]
fn the_arrows_page_the_strip_by_its_width_where_it_can_go() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let strip = app.find_tag("days").expect("the strip is tagged");
	let back = app.find_tag("days-back").expect("the arrow is tagged");
	let on = app.find_tag("days-on").expect("the arrow is tagged");
	let opened = paging(&mut app).disabled;
	assert!(
		opened.contains(&(back, true)) && opened.contains(&(on, true)),
		"the strip is not laid out yet: {opened:?}"
	);

	let viewport = Bounds::new(point(px(60.), px(500.)), size(px(200.), px(36.)));
	app.scroll_laid_out(strip, viewport, point(px(300.), px(0.)), &[]);
	assert_eq!(paging(&mut app).disabled, [(on, false)]);
	app.click(on);
	assert_eq!(paging(&mut app).scrolled, Some(200.));

	app.scroll(strip, 300., 0.);
	assert_eq!(paging(&mut app).disabled, [(back, false), (on, true)]);
	app.click(back);
	assert_eq!(paging(&mut app).scrolled, Some(100.));
}
