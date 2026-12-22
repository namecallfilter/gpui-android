//! A finger that holds a card moves it to the other column, unless the drag is cut short.

use fixture_board::CARD_HEIGHT;
use gpui::android::{DragEnded, DragReleased, TestApp};
use gpui::{Bounds, point, px, size};
use gpui_android_wire::{Batch, Op, Prop, PropChange, ValueId};

/// How far the finger moves the held card along each axis, in the order that the board makes the
/// values.
const X: ValueId = ValueId(0);
const Y: ValueId = ValueId(1);

/// The first card of the second column.
const CARD: &str = "card-30";

/// The last line that says what became of a card.
fn last_line(app: &mut TestApp) -> Option<String> {
	let mut last = None;
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			for change in props {
				if let PropChange::Set(Prop::Text(text)) = change
					&& ["Holding", "Moved", "Put"]
						.iter()
						.any(|start| text.starts_with(start))
				{
					last = Some(text.to_owned());
				}
			}
		}
	}
	last
}

/// What the board says once a finger has held [`CARD`], moved it to the first column, `down` dp down
/// from where it was, and let go, or lost the touch if `cancelled`.
fn line_after_a_drag(down: f32, cancelled: bool) -> Option<String> {
	let mut app = TestApp::new();
	app.update(fixture_board::open)
		.expect("the app has no window yet");
	for (name, left) in [("To do", 0.), ("Done", 200.)] {
		let column = app.find_tag(name).expect("each column is tagged");
		let bounds = Bounds::new(point(px(left), px(50.)), size(px(192.), px(700.)));
		app.laid_out_in_window(column, bounds);
	}
	let card = app.find_tag(CARD).expect("each card is tagged");
	app.long_press(card, 40., 20.);
	assert_eq!(last_line(&mut app).as_deref(), Some("Holding Card 30"));

	let moved = [(X, -200.), (Y, down)];
	for (value, _) in moved {
		app.drag_started(value);
	}
	for (value, number) in moved {
		app.drag_released(value, DragReleased {
			snap: None,
			target: number,
			velocity: 0.,
			cancelled,
		});
		app.drag_ended(value, DragEnded::Settled { snap: None, number });
	}
	last_line(&mut app)
}

#[test]
fn a_held_card_moves_to_where_the_finger_lets_go_of_it() {
	assert_eq!(
		line_after_a_drag(3. * CARD_HEIGHT, false).as_deref(),
		Some("Moved Card 30 to To do at 3")
	);
}

#[test]
fn a_card_whose_touch_is_cancelled_goes_back() {
	assert_eq!(
		line_after_a_drag(3. * CARD_HEIGHT, true).as_deref(),
		Some("Put Card 30 back")
	);
}
