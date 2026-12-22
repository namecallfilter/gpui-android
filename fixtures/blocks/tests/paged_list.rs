use gpui::android::TestApp;
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, NodeId, Op, Prop, PropChange, PropId};

/// What the batches since the last call say of the list and the page buttons.
#[derive(Debug, Default)]
struct Paging {
	/// The list's node and its version, if a batch splices it.
	list: Option<(NodeId, u32)>,
	/// The distance of each `ListScrollBy` op.
	scrolls: Vec<f32>,
	/// Each button that is disabled or enabled, with whether it is disabled.
	disabled: Vec<(NodeId, bool)>,
}

fn paging(app: &mut TestApp) -> Paging {
	let mut paging = Paging::default();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::ListSplice { node, version, .. } => paging.list = Some((node, version)),
				Op::ListScrollBy { distance, .. } => paging.scrolls.push(distance),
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
fn the_page_buttons_page_the_list_where_it_can_go() {
	let mut app = TestApp::new();
	app.update(fixture_blocks::open)
		.expect("the app has no window yet");
	let up = app.find_tag("pages-up").expect("the page up is tagged");
	let down = app.find_tag("pages-down").expect("the page down is tagged");
	let opened = paging(&mut app);
	let (list, version) = opened.list.expect("the screen has a list");
	let disabled = opened.disabled;
	assert!(
		disabled.contains(&(up, true)) && disabled.contains(&(down, true)),
		"the list is not laid out yet: {disabled:?}"
	);
	let viewport = Bounds::new(point(px(16.), px(300.)), size(px(328.), px(132.)));
	let rows: Vec<_> = (0..4u8)
		.map(|row| {
			let top = viewport.top() + px(44. * f32::from(row));
			Bounds::new(
				point(viewport.left(), top),
				size(viewport.size.width, px(44.)),
			)
		})
		.collect();

	app.list_laid_out(list, version, 0, viewport, &rows, Some(false));
	assert_eq!(paging(&mut app).disabled, [(down, false)]);
	app.click(down);
	assert_eq!(paging(&mut app).scrolls, [132.]);

	app.list_laid_out(list, version, 3, viewport, &rows, Some(true));
	assert_eq!(paging(&mut app).disabled, [(up, false), (down, true)]);
	app.click(up);
	assert_eq!(paging(&mut app).scrolls, [-132.]);
}
