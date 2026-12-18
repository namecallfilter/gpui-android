//! Whether a component that expands and collapses is expanded, and the values it moves by between
//! the two.

use std::array;

use gpui::android::{DrivenValue, Settled, Timing};
use gpui::{Context, Entity, Task};

/// Whether a component is expanded, and the `N` values, each from 0, collapsed, to 1, expanded,
/// that the host moves it by between the two. The component is laid out as the values move while
/// they move, and at rest otherwise.
pub(crate) struct Expansion<const N: usize = 1> {
	values: [Entity<DrivenValue>; N],
	expanded: bool,
	moving: bool,
	/// Ends the move once every value gets where it is going. A later move, or a rest where a drag
	/// left the values, drops it, which stops it.
	settles: Option<Task<()>>,
}

impl<const N: usize> Expansion<N> {
	pub(crate) fn new(expanded: bool, cx: &mut Context<Self>) -> Self {
		use gpui::AppContext as _;

		Self {
			values: array::from_fn(|_| cx.new(|cx| DrivenValue::free(progress(expanded), cx))),
			expanded,
			moving: false,
			settles: None,
		}
	}

	/// Whether the component is expanded, or on its way there.
	pub(crate) fn expanded(&self) -> bool {
		self.expanded
	}

	pub(crate) fn moving(&self) -> bool {
		self.moving
	}

	/// The values, in the order of the timings that [`go_to`](Self::go_to) takes.
	pub(crate) fn values(&self) -> &[Entity<DrivenValue>; N] {
		&self.values
	}

	/// Has the host move each value to where the component is `expanded` or not with its timing in
	/// `timings`, unless they are moving there, and has the component laid out as they move until
	/// all of them get there.
	pub(crate) fn go_to(&mut self, expanded: bool, timings: [Timing; N], cx: &mut Context<Self>) {
		if expanded == self.expanded {
			return;
		}
		self.expanded = expanded;
		self.moving = true;
		let settles: [_; N] = array::from_fn(|index| {
			self.values[index].update(cx, |value, cx| {
				value.animate_to(progress(expanded), timings[index], cx)
			})
		});
		self.settles = Some(cx.spawn(async move |expansion, cx| {
			for settled in settles {
				if !matches!(settled.await, Settled::Completed(_)) {
					return;
				}
			}
			// The component is gone once its view is, and with it what it would lay out.
			let _gone = expansion.update(cx, |expansion, cx| {
				expansion.moving = false;
				cx.notify();
			});
		}));
	}

	/// Puts the values where the component is `expanded` or not at once, and has it laid out at
	/// rest, unless it is there. What observes the expansion hears that it stopped, as when a move
	/// settles.
	pub(crate) fn jump_to(&mut self, expanded: bool, cx: &mut Context<Self>) {
		if expanded == self.expanded && !self.moving {
			return;
		}
		self.expanded = expanded;
		self.moving = false;
		for value in &self.values {
			value.update(cx, |value, cx| value.set(progress(expanded), cx));
		}
		// The component jumps as it renders, when a notify tells no observer.
		let expansion = cx.weak_entity();
		cx.defer(move |cx| {
			let _gone = expansion.update(cx, |_, cx| cx.notify());
		});
	}

	/// Has the component laid out at rest, `expanded` or not, where something other than a move,
	/// such as a drag, has left its values.
	pub(crate) fn rest_at(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded;
		self.moving = false;
		self.settles = None;
		cx.notify();
	}
}

impl Expansion {
	pub(crate) fn value(&self) -> &Entity<DrivenValue> {
		let [value] = &self.values;
		value
	}
}

fn progress(expanded: bool) -> f32 {
	if expanded { 1. } else { 0. }
}
