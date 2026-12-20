//! A swipe-to-dismiss box drags its content as far as its width either way that it can be
//! dismissed, with Compose's thresholds, and tells the app once the content settles dismissed,
//! whether a finger or its state took it there. A dismissed box takes no swipe until its state
//! puts the content back.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::android::{DragEnded, Settled, TestApp, ValueId};
use gpui::prelude::*;
use gpui::{Entity, Task, div, px};
use gpui_android_components::{SwipeToDismissBox, SwipeToDismissBoxState, SwipeToDismissBoxValue};

use crate::navigation_drawer::values_of;
use crate::support;

const SETTLE: gpui_android_wire::Timing = support::spring(1500., 1.);

struct Shown {
	app: TestApp,
	state: Entity<SwipeToDismissBoxState>,
	dismissed: Rc<RefCell<Vec<SwipeToDismissBoxValue>>>,
	offset: ValueId,
	opened: Vec<String>,
}

impl Shown {
	fn open(start_to_end: bool) -> Self {
		Self::with_state(start_to_end, |state| state)
	}

	fn with_state(
		start_to_end: bool, with: impl FnOnce(SwipeToDismissBoxState) -> SwipeToDismissBoxState,
	) -> Self {
		let mut app = TestApp::new();
		let state = app.update(|cx| {
			cx.new(|cx| {
				with(SwipeToDismissBoxState::new(
					SwipeToDismissBoxValue::Settled,
					cx,
				))
			})
		});
		let dismissed: Rc<RefCell<Vec<SwipeToDismissBoxValue>>> = Rc::default();
		let (shown, told) = (state.clone(), Rc::clone(&dismissed));
		support::open(&mut app, move || {
			let told = Rc::clone(&told);
			SwipeToDismissBox::new("row", &shown)
				.enable_dismiss_from_start_to_end(start_to_end)
				.background_content(div().flex_1().child("Delete"))
				.on_dismiss(move |direction, _, _| told.borrow_mut().push(*direction))
				.child(div().h(px(56.)).child("Message"))
				.into_any_element()
		});
		let opened = support::ops(&mut app);
		let offset = values_of(&opened, "Free")
			.next()
			.expect("the content's offset is a value");
		Self {
			app,
			state,
			dismissed,
			offset,
			opened,
		}
	}

	fn command(
		&mut self,
		command: impl FnOnce(
			&mut SwipeToDismissBoxState,
			&mut Context<SwipeToDismissBoxState>,
		) -> Task<()>,
	) -> (u32, f32, gpui_android_wire::Timing) {
		let state = self.state.clone();
		self.app
			.update(|cx| state.update(cx, |state, cx| command(state, cx).detach()));
		let bytes = support::batch(&mut self.app);
		let [(value, token, target, timing)] = support::animations(&bytes)[..] else {
			panic!("one animation starts");
		};
		assert_eq!(value, self.offset);
		(token, target, timing)
	}

	fn settled_value(&mut self) -> SwipeToDismissBoxValue {
		let state = self.state.clone();
		self.app.update(|cx| state.read(cx).settled_value())
	}

	fn dismissed(&self) -> Vec<SwipeToDismissBoxValue> {
		self.dismissed.borrow().clone()
	}
}

fn drag_of(ops: &[String]) -> &str {
	ops.iter()
		.find_map(|op| {
			let start = op.find("Set(Drag(Some(")?;
			Some(&op[start..])
		})
		.unwrap_or_else(|| panic!("no node takes a drag: {ops:#?}"))
}

#[test]
fn a_box_drags_its_content_as_far_as_its_width_either_way_that_it_can_be_dismissed() {
	let both = Shown::open(true);
	let drag = drag_of(&both.opened);
	for part in [
		&format!(
			"axis: Horizontal, value: {:?}, min: -1.0, max: 1.0",
			both.offset
		),
		"travel_unit: OwnSize, travel: 2.0, snap_points: [-1.0, 0.0, 1.0]",
		"stiffness: 1500.0, damping_ratio: 1.0, delay: 0.0 }",
		"velocity_threshold: Some(125.0), positional_threshold: Some(56.0)",
	] {
		assert!(drag.contains(part), "{part} is not in {drag}");
	}
	let moved = format!(
		"Bind(Binding {{ value: {:?}, mapping: Stops([(-1.0, TranslateX(Fraction(-1.0))), (1.0, \
		 TranslateX(Fraction(1.0)))]) }})",
		both.offset
	);
	assert!(
		both.opened.iter().any(|op| op.contains(&moved)),
		"{:#?}",
		both.opened
	);

	let end_to_start = Shown::open(false);
	let drag = drag_of(&end_to_start.opened);
	assert!(
		drag.contains("min: -1.0, max: 0.0, travel_unit: OwnSize, travel: 1.0")
			&& drag.contains("snap_points: [-1.0, 0.0]"),
		"{drag}"
	);
}

#[test]
fn a_swipe_that_settles_the_content_out_dismisses_the_box_which_takes_no_swipe_until_it_is_back() {
	let mut shown = Shown::open(true);
	shown.app.drag_ended(shown.offset, DragEnded::Settled {
		snap: Some(1),
		number: 0.,
	});
	assert_eq!(shown.dismissed(), []);
	shown.app.drag_ended(shown.offset, DragEnded::Settled {
		snap: Some(2),
		number: 1.,
	});
	assert_eq!(shown.settled_value(), SwipeToDismissBoxValue::StartToEnd);
	assert_eq!(shown.dismissed(), [SwipeToDismissBoxValue::StartToEnd]);
	let ops = support::ops(&mut shown.app);
	assert!(
		!ops.iter().any(|op| op.contains("Set(Drag(Some("))
			&& ops.iter().any(|op| op.contains("Drag")),
		"a dismissed box takes no swipe: {ops:#?}"
	);

	let (token, target, timing) = shown.command(SwipeToDismissBoxState::reset);
	assert_eq!((target, timing), (0., SETTLE));
	assert_eq!(shown.settled_value(), SwipeToDismissBoxValue::StartToEnd);
	shown
		.app
		.value_settled(shown.offset, token, Settled::Completed(0.));
	assert_eq!(shown.settled_value(), SwipeToDismissBoxValue::Settled);
	drag_of(&support::ops(&mut shown.app));
	assert_eq!(shown.dismissed(), [SwipeToDismissBoxValue::StartToEnd]);
}

#[test]
fn a_swipe_settles_the_content_back_from_a_direction_that_the_state_does_not_allow() {
	let mut shown = Shown::with_state(true, |state| {
		state.confirm_value_change(|value, _| value != SwipeToDismissBoxValue::EndToStart)
	});
	let drag = drag_of(&shown.opened);
	assert!(
		drag.contains(
			"min: -1.0, max: 1.0, travel_unit: OwnSize, travel: 2.0, snap_points: [0.0, 1.0]"
		),
		"the content still follows the finger either way: {drag}"
	);
	let progress = |shown: &mut Shown| {
		let state = shown.state.clone();
		shown.app.update(|cx| state.read(cx).progress(cx))
	};
	shown.app.value_changed(shown.offset, -0.5);
	support::ops(&mut shown.app);
	assert_eq!(progress(&mut shown), 0.5);

	shown.app.drag_ended(shown.offset, DragEnded::Settled {
		snap: Some(1),
		number: 1.,
	});
	assert_eq!(shown.dismissed(), [SwipeToDismissBoxValue::StartToEnd]);
	assert_eq!(progress(&mut shown), 1.);
}

#[test]
fn the_state_dismisses_the_box_once_its_animation_has_taken_the_content_out() {
	let mut shown = Shown::open(true);
	let (token, target, timing) =
		shown.command(|state, cx| state.dismiss(SwipeToDismissBoxValue::EndToStart, cx));
	assert_eq!((target, timing), (-1., SETTLE));
	shown
		.app
		.value_settled(shown.offset, token, Settled::Interrupted(-0.4));
	assert_eq!(shown.settled_value(), SwipeToDismissBoxValue::Settled);
	assert_eq!(shown.dismissed(), []);

	let (token, ..) =
		shown.command(|state, cx| state.dismiss(SwipeToDismissBoxValue::EndToStart, cx));
	shown
		.app
		.value_settled(shown.offset, token, Settled::Completed(-1.));
	assert_eq!(shown.settled_value(), SwipeToDismissBoxValue::EndToStart);
	assert_eq!(shown.dismissed(), [SwipeToDismissBoxValue::EndToStart]);
}
