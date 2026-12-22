//! Drags that the host runs, which GPUI leaves to the app's mouse listeners on a desktop, where the
//! app thread draws every frame.

use std::iter;
use std::ops::RangeInclusive;

use gpui_android_wire::{
	self as wire, ContentScroll, DragKind, NodeKind, SnapPointsBuf, TravelUnit, ValueSource,
};

use super::driven_value::{NamedValues, wire_axis};
use super::{DrivenValue, Timing};
use crate::node_props::{DEFAULT_REM_SIZE, definite_length};
use crate::{App, Axis, DefiniteLength, Entity, EventEmitter, Pixels, relative};

/// A drag that an element declares with [`DrivenElement::drag`](super::DrivenElement::drag). Once
/// a touch that comes down on the element moves past Android's touch slop, further along the
/// drag's axis than across it, the host takes the touch from the elements under the finger, which
/// are no longer pressed and make no click, and moves a [free](DrivenValue::free) value with the
/// finger, whether or not the app thread is free: as far as the finger moves for a drag that
/// [`new`](Self::new) makes, to where the finger is for one that [`position`](Self::position)
/// makes, or to the step nearest to it for one that [`steps`](Self::steps) makes. When the finger
/// lifts, the host settles the value on a [snap point](Self::snap_points), or has it
/// [coast](Self::coast). The value emits [`DragStarted`] as the host takes it, [`DragReleased`] as
/// the finger lets it go, with where it is to settle, and [`DragEnded`] once it comes to rest.
///
/// The value follows the finger that started the drag, measured in the window, so an element
/// that the value moves still moves with the finger one to one. Moving right or down raises the
/// value, or left in a right-to-left layout, unless the travel is negative. Content that a drag
/// lets scroll moves the value with its scroll instead, which follows the last finger to come
/// down, as [`scrolls_content_at`](Self::scrolls_content_at) says. A drag that starts
/// [`after_long_press`](Self::after_long_press) leaves a finger that moves before then to whatever
/// scrolls or drags under it.
#[derive(Debug, Clone)]
#[must_use]
pub struct Drag {
	kind: DragKind,
	axis: Axis,
	value: Entity<DrivenValue>,
	bounds: RangeInclusive<f32>,
	travel: DefiniteLength,
	snap_points: Vec<f32>,
	settle: Timing,
	scrolls_content_at: Option<DragBound>,
	presses: Vec<Entity<DrivenValue>>,
	velocity_threshold: Option<f32>,
	positional_threshold: Option<Pixels>,
	coast: Option<f32>,
	after_long_press: bool,
	across: Option<Box<Drag>>,
}

/// A bound of a [`Drag`]'s value, as [`Drag::scrolls_content_at`] names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DragBound {
	/// The start of the drag's bounds, its least number.
	Start,
	/// The end of the drag's bounds, its greatest number.
	End,
}

impl Drag {
	/// A drag along `axis` that moves `value` from 0 to 1 as the finger moves the element's own
	/// size, with no snap points.
	pub fn new(axis: Axis, value: &Entity<DrivenValue>) -> Self {
		Self {
			kind: DragKind::Movement,
			axis,
			value: value.clone(),
			bounds: 0.0..=1.,
			travel: relative(1.),
			snap_points: Vec::new(),
			settle: Timing::spring(SETTLE_STIFFNESS, SETTLE_DAMPING_RATIO),
			scrolls_content_at: None,
			presses: Vec::new(),
			velocity_threshold: None,
			positional_threshold: None,
			coast: None,
			after_long_press: false,
			across: None,
		}
	}

	/// A drag along `axis` that puts `value` where the finger is along the element, from the start
	/// of its bounds at the element's left or top edge to the end at its right or bottom edge, as a
	/// slider's track does. A tap sets the value too, and the value emits [`DragEnded`] for it as it
	/// does for a drag, but the tap leaves the touch to the elements under the finger, so it still
	/// clicks them. Of the position drags along an axis under a finger, the innermost is the one
	/// that a tap sets, as it is the one that a drag moves. When the finger lifts, the value settles
	/// on the snap point nearest to it, with no fling.
	///
	/// Where the finger came down is measured in the element as it was drawn then, and how far it
	/// moves after that in the window, so an element that the value moves does not move the value.
	pub fn position(axis: Axis, value: &Entity<DrivenValue>) -> Self {
		Self {
			kind: DragKind::Position,
			..Self::new(axis, value)
		}
	}

	/// A [position](Self::position) drag whose value moves in steps, as a slider with stops does:
	/// while the finger moves, and where a tap lands, the value is on the one of `steps` nearest
	/// to where the finger is, and it stays there when the finger lifts. The steps are the drag's
	/// snap points, which [`snap_points`](Self::snap_points) replaces, and lie within its
	/// [bounds](Self::bounds).
	///
	/// # Panics
	///
	/// Panics if a step is not a finite number above the one before, and, once an element shows
	/// the drag, if it has no steps or one is outside its bounds.
	pub fn steps(
		axis: Axis, value: &Entity<DrivenValue>, steps: impl IntoIterator<Item = f32>,
	) -> Self {
		Self {
			kind: DragKind::Steps,
			..Self::new(axis, value)
		}
		.snap_points(steps)
	}

	/// Keeps the value from `bounds.start()` to `bounds.end()` while the finger moves it.
	///
	/// # Panics
	///
	/// Panics if the bounds are not finite numbers, or the start is above the end.
	pub fn bounds(mut self, bounds: RangeInclusive<f32>) -> Self {
		assert!(
			bounds.start().is_finite()
				&& bounds.end().is_finite()
				&& bounds.start() <= bounds.end(),
			"a drag's bounds are finite numbers, the start no more than the end"
		);
		self.bounds = bounds;
		self
	}

	/// Has the finger move `travel` along the axis to take the value from the start of its bounds
	/// to the end: a length, or a fraction of the element's own size along the axis, as
	/// `relative(1.)` is all of it. A negative travel has moving left or up raise the value, as a
	/// sheet that opens upward needs. A [position](Self::position) drag's travel starts at the
	/// element's left or top edge, or its right or bottom edge if it is negative.
	///
	/// # Panics
	///
	/// Panics if the travel is 0 or not a finite number.
	pub fn travel(mut self, travel: impl Into<DefiniteLength>) -> Self {
		let travel = travel.into();
		let (_, length) = wire_travel(travel, DEFAULT_REM_SIZE);
		assert!(
			length.is_finite() && length != 0.,
			"a drag's travel is a finite length that is not 0"
		);
		self.travel = travel;
		self
	}

	/// Has the host settle the value, when the finger lifts, on one of `snap_points`, as Compose's
	/// anchored drags choose one, from the snap points at or below the value and at or above it:
	///
	/// - The nearer, if the finger lifts at rest, as it always does from a
	///   [position](Self::position) drag.
	/// - The one ahead, the way the value moves, if the finger flings it at the
	///   [velocity threshold](Self::velocity_threshold) or faster.
	/// - Otherwise, the one ahead if the finger has moved the value the
	///   [positional threshold](Self::positional_threshold) past the one behind, which by default is
	///   the nearer, and else the one behind.
	///
	/// Without snap points the value stays where the finger left it, unless it
	/// [coasts](Self::coast).
	///
	/// # Panics
	///
	/// Panics if a snap point is not a finite number above the one before.
	pub fn snap_points(mut self, snap_points: impl IntoIterator<Item = f32>) -> Self {
		let snap_points: Vec<f32> = snap_points.into_iter().collect();
		assert!(
			snap_points.iter().all(|point| point.is_finite())
				&& snap_points.is_sorted_by(|before, after| before < after),
			"a drag's snap points are finite numbers, each above the one before"
		);
		self.snap_points = snap_points;
		self
	}

	/// Has the value move to a snap point with `settle`. A spring, which is the default, starts
	/// at the speed the finger left the value at, or at rest for a [position](Self::position)
	/// drag.
	pub fn settle(mut self, settle: Timing) -> Self {
		self.settle = settle;
		self
	}

	/// Has the content in the element that scrolls along the drag's axis, a list, a scroll
	/// container whose content is longer than it, or a native view whose view scrolls along it and
	/// takes part in nested scrolling, as a `NestedScrollView` does, scroll while the value is at
	/// `bound`, as a sheet that holds a list scrolls it once the sheet is open, or a
	/// pull-to-refresh around a scroll container pulls only once the content is at its top. A
	/// finger that comes down on such content scrolls it and does not start the drag, and the
	/// value moves with its scroll:
	///
	/// - Movement toward `bound` moves the value until it is there, and scrolls the content with
	///   the rest.
	/// - Movement the other way scrolls the content first, and moves the value with what the
	///   content does not take.
	///
	/// A list does this whether or not its rows fill it, and a scroll container whose content
	/// fits leaves the touch to the drag. Elsewhere in the element, the drag runs as it does
	/// without this. The value follows the finger that the content follows, as Android's lists
	/// and scroll containers do: the last to come down, and another when that one lifts.
	///
	/// If the finger lifts with the value moved away from `bound`, the content does not fling,
	/// and the value settles as it does after a drag, at the speed the finger lifts at. Otherwise
	/// the content flings if the finger is fast enough, and its fling moves the value on with what
	/// the content does not take, and the value then settles on the snap point nearest to it.
	/// The scrolls that accessibility services and a mouse wheel make move the value too.
	///
	/// The content stretches at an end only with the movement that the value does not take.
	///
	/// A scroll container that scrolls sideways takes no part in nested scrolling, so a horizontal
	/// drag lets a list or such a native view scroll, and not a scroll container.
	///
	/// # Panics
	///
	/// Panics, once an element shows the drag, if the element is itself a list or scrolls: the drag
	/// is declared on an element around the content.
	pub fn scrolls_content_at(mut self, bound: DragBound) -> Self {
		self.scrolls_content_at = Some(bound);
		self
	}

	/// Has a release at `dp_per_second` or faster along the axis fling the value, so that it
	/// settles on the snap point ahead of it, the way it moves, as Compose's `velocityThreshold`
	/// has it, whether the finger lifts from the element or from content that
	/// [`scrolls_content_at`](Self::scrolls_content_at) lets move the value. The default is
	/// Android's minimum fling velocity, 50 dp a second unless the phone sets another. Compose's
	/// sheet has 125.
	///
	/// # Panics
	///
	/// Panics if the drag is not one that [`new`](Self::new) makes, as the finger lifts from
	/// any other at rest, or `dp_per_second` is not a finite number above 0.
	pub fn velocity_threshold(mut self, dp_per_second: f32) -> Self {
		assert!(
			self.kind == DragKind::Movement,
			"only a drag that follows the finger's movement has a velocity threshold"
		);
		assert!(
			dp_per_second.is_finite() && dp_per_second > 0.,
			"a drag's velocity threshold is a finite number above 0"
		);
		self.velocity_threshold = Some(dp_per_second);
		self
	}

	/// Has a release that does not fling the value settle it on the snap point ahead of it, the
	/// way it moves, once the finger has moved it `threshold` past the one behind, and on the one
	/// behind before that, as Compose's `positionalThreshold` has it. The default is half the way
	/// between the two, which leaves the value on the nearer. Compose's sheet has 56 dp. A finger
	/// that lifts at rest leaves the value on the nearer all the same.
	///
	/// # Panics
	///
	/// Panics if the drag is not one that [`new`](Self::new) makes, as the finger lifts from
	/// any other at rest, or `threshold` is not a finite length above 0.
	pub fn positional_threshold(mut self, threshold: Pixels) -> Self {
		assert!(
			self.kind == DragKind::Movement,
			"only a drag that follows the finger's movement has a positional threshold"
		);
		assert!(
			f32::from(threshold).is_finite() && threshold > Pixels::ZERO,
			"a drag's positional threshold is a finite length above 0"
		);
		self.positional_threshold = Some(threshold);
		self
	}

	/// Has a released value with no snap point to settle on coast on from the speed the finger left
	/// it at, slowing as `friction` has it, until it comes to rest or to a bound of the drag, where
	/// it stops, as a list goes on after a fling, and then emit [`DragEnded`]. `friction` is a
	/// multiple of the friction of Android's `FlingAnimation` and of Compose's `exponentialDecay`,
	/// which 1 is: the value's speed falls by a factor of e every 1 / (4.2 × `friction`) seconds,
	/// so it travels its speed at the release, per second, divided by 4.2 × `friction`. A value
	/// that something else moves while it coasts stops coasting, as when a finger takes it again.
	///
	/// # Panics
	///
	/// Panics if the drag is not one that [`new`](Self::new) makes, as the finger lifts from
	/// any other at rest, or `friction` is not a finite number above 0, and, once an element shows
	/// the drag, if it has snap points.
	pub fn coast(mut self, friction: f32) -> Self {
		assert!(
			self.kind == DragKind::Movement,
			"only a drag that follows the finger's movement coasts"
		);
		assert!(
			friction.is_finite() && friction > 0.,
			"a drag's coast has a friction that is a finite number above 0"
		);
		self.coast = Some(friction);
		self
	}

	/// Has the host press `value` while a finger runs the drag, as an element that
	/// [presses](super::DrivenElement::presses) it does while it is pressed: from when the finger
	/// takes the touch until the drag lets the value go, as the finger lifts or another writer
	/// takes the value over. The drag presses it before the elements under the finger are no
	/// longer pressed, so a value that the element presses too stays at 1 from the finger's press
	/// to the end of the drag, as a slider's thumb that narrows under a finger needs. A tap that
	/// sets a [position](Self::position) drag's value does not press it, nor do the scrolls of
	/// content that [`scrolls_content_at`](Self::scrolls_content_at) lets move the value.
	///
	/// # Panics
	///
	/// Panics, once an element shows the drag, if `value` is not
	/// [`pressed`](DrivenValue::pressed).
	pub fn presses(mut self, value: &Entity<DrivenValue>) -> Self {
		if !self.presses.contains(value) {
			self.presses.push(value.clone());
		}
		self
	}

	/// Has the drag start once a finger has held still on the element for a long press, instead of
	/// as it moves, as a card of a board that scrolls or an event on a calendar's day needs. The time
	/// is the one the user has set for the phone, and still is within Android's touch slop.
	///
	/// Until then the touch is that of whatever would have it without the drag: a tap clicks, and a
	/// finger that moves scrolls the content or starts another drag, and does not start this one. A
	/// second finger ends the hold too, and so does a touch that stops a fling. A tap does not set
	/// the value of a [position](Self::position) drag with a hold.
	///
	/// From the hold on, the host takes the touch from everything else, the element's own scrolling
	/// too, so nothing scrolls or is clicked under the finger, and it gives the phone's haptic
	/// feedback for a long press. The value emits [`DragStarted`] at once, before the finger moves,
	/// and what the drag [`presses`](Self::presses) is pressed, so that the host can lift the
	/// element without waiting for the app. The value then follows the finger from where it was
	/// held, and is let go as it is after any drag.
	///
	/// A drag that a hold started goes on until the finger lifts, whatever the app shows by then: the
	/// element may stop declaring the drag or go away, as a row does that a list scrolls out of view.
	/// The app ends it early by moving the value itself.
	///
	/// # With other gestures
	///
	/// The hold is that of the innermost element under the finger that uses a long press, and the
	/// drag of an element around that one does not start. An element uses one if it has a drag like
	/// this, an [`on_long_press`] listener or raw pointers that claim the touch
	/// [after one](super::PointerClaim::AfterLongPress), if it is text that can be selected or has a
	/// long press of its own, or if it is a row that a list lets the user reorder. All that one
	/// element declares for a long press runs together: its listener first, which tells the app what
	/// was picked up, and then the drag.
	///
	/// That listener also runs for a long press that no finger makes, such as an accessibility
	/// service's or a key's, which starts no drag. Its event then has no
	/// [`position`](super::LongPressEvent::position).
	///
	/// # Examples
	///
	/// A card that lifts and follows the finger once it is held, in a column that scrolls:
	///
	/// ```
	/// use gpui::android::{Bound, Drag, DrivenElement, DrivenValue};
	/// use gpui::prelude::*;
	/// use gpui::{Axis, Div, Entity, div, px};
	///
	/// fn card(y: &Entity<DrivenValue>, lifted: &Entity<DrivenValue>) -> Div {
	/// 	let drag = Drag::new(Axis::Vertical, y)
	/// 		.bounds(-1000.0..=1000.)
	/// 		.travel(px(2000.))
	/// 		.snap_points([0.])
	/// 		.presses(lifted)
	/// 		.after_long_press();
	/// 	div()
	/// 		.h(px(80.))
	/// 		.bind(
	/// 			y,
	/// 			Bound::translate_y([(-1000., px(-1000.)), (1000., px(1000.))]),
	/// 		)
	/// 		.bind(lifted, Bound::scale_x([(0., 1.), (1., 1.05)]))
	/// 		.bind(lifted, Bound::scale_y([(0., 1.), (1., 1.05)]))
	/// 		.drag(drag)
	/// }
	/// ```
	///
	/// # Panics
	///
	/// Panics, once an element shows the drag, if it lets
	/// [content scroll](Self::scrolls_content_at) at a bound, which moves the value with no hold, or
	/// if it is the drag [across](Self::across) another: the hold is the other's, and starts both.
	///
	/// [`on_long_press`]: super::GestureElement::on_long_press
	pub fn after_long_press(mut self) -> Self {
		self.after_long_press = true;
		self
	}

	/// Has the finger that runs this drag run `drag` too, along the other axis, so that the element
	/// moves both ways at once, as a card that is dragged freely or the handle of a color picker
	/// does. A touch that moves past touch slop along either axis starts both, or a hold does if this
	/// drag starts [after a long press](Self::after_long_press). Each moves its own value, within its
	/// own bounds, presses its own values, and settles on its own snap points at the finger's speed
	/// along its axis, and each value emits its own [`DragEnded`]. A value that something else takes
	/// over leaves the other with the finger.
	///
	/// # Examples
	///
	/// A card that the finger moves up to 200 dp either way from where it is laid out, and that
	/// springs back when the finger lifts:
	///
	/// ```
	/// use gpui::android::{Drag, DrivenElement, DrivenValue};
	/// use gpui::prelude::*;
	/// use gpui::{Axis, Div, Entity, div, px};
	///
	/// fn card(x: &Entity<DrivenValue>, y: &Entity<DrivenValue>) -> Div {
	/// 	let along = |axis, value| {
	/// 		Drag::new(axis, value)
	/// 			.bounds(-200.0..=200.)
	/// 			.travel(px(400.))
	/// 			.snap_points([0.])
	/// 	};
	/// 	div()
	/// 		.size(px(80.))
	/// 		.drag(along(Axis::Horizontal, x).across(along(Axis::Vertical, y)))
	/// }
	/// ```
	///
	/// # Panics
	///
	/// Panics if `drag` is along the same axis, moves the same value or has a drag across it
	/// itself, and, once an element shows the drag, if either has
	/// [content scroll](Self::scrolls_content_at) at a bound.
	pub fn across(mut self, drag: Self) -> Self {
		assert!(
			drag.axis != self.axis,
			"a drag across another is along the other axis"
		);
		assert!(
			drag.value != self.value,
			"a drag and the one across it move different values"
		);
		assert!(
			drag.across.is_none(),
			"a drag across another has none across it"
		);
		self.across = Some(Box::new(drag));
		self
	}

	/// The drag as a node of `kind` that shows the element declares it.
	///
	/// # Panics
	///
	/// Panics if the value is not [free](DrivenValue::free), a snap point is outside the bounds,
	/// the drag moves in steps and has none, the drag coasts and has snap points, the drag has
	/// content scroll at a bound and is
	/// horizontal or the element scrolls itself, a value it presses is not
	/// [`pressed`](DrivenValue::pressed), the drag starts after a long press and has content scroll
	/// at a bound, or the drag across it is any of these or starts after a long press itself, or
	/// either of the two has content scroll at a bound.
	pub(crate) fn lower(mut self, kind: NodeKind, rem_size: Pixels, cx: &App) -> NodeDrag {
		if let Some(across) = &mut self.across {
			assert!(
				self.scrolls_content_at.is_none() && across.scrolls_content_at.is_none(),
				"a drag with one across it has no content scroll at a bound"
			);
			assert!(
				!across.after_long_press,
				"the drag across another starts with it: the other has `after_long_press`"
			);
			across.after_long_press = self.after_long_press;
		}
		assert!(
			!self.after_long_press || self.scrolls_content_at.is_none(),
			"a drag that starts after a long press has no content scroll at a bound"
		);
		let value = cx.read_untracked(&self.value);
		assert!(
			value.source() == ValueSource::Free,
			"an element drags only a value that `DrivenValue::free` made"
		);
		assert!(
			self.kind != DragKind::Steps || !self.snap_points.is_empty(),
			"a drag in steps has at least one step"
		);
		assert!(
			self.snap_points
				.iter()
				.all(|point| self.bounds.contains(point)),
			"a drag's snap points are within its bounds"
		);
		assert!(
			self.coast.is_none() || self.snap_points.is_empty(),
			"a drag that coasts has no snap points"
		);
		let scrolls_content_at = match self.scrolls_content_at {
			None => ContentScroll::Never,
			Some(DragBound::Start) => ContentScroll::Start,
			Some(DragBound::End) => ContentScroll::End,
		};
		assert!(
			scrolls_content_at.allowed_on(kind),
			"a drag has content scroll at a bound only on an element around the content, not a {kind:?}"
		);
		let id = value.id();
		let (travel_unit, travel) = wire_travel(self.travel, rem_size);
		let mut snap_points = SnapPointsBuf::default();
		for point in &self.snap_points {
			snap_points.push(point);
		}
		NodeDrag {
			kind: self.kind,
			axis: wire_axis(self.axis),
			id,
			min: *self.bounds.start(),
			max: *self.bounds.end(),
			travel_unit,
			travel,
			snap_points,
			settle: self.settle.to_wire(),
			scrolls_content_at,
			presses: NamedValues::pressed(self.presses, cx),
			velocity_threshold: self.velocity_threshold,
			positional_threshold: self.positional_threshold.map(f32::from),
			coast: self.coast,
			after_long_press: self.after_long_press,
			value: self.value,
			across: self
				.across
				.map(|across| Box::new(across.lower(kind, rem_size, cx))),
		}
	}
}

/// The stiffness of the spring that settles a drag by default, Material's default for a spatial
/// spring.
const SETTLE_STIFFNESS: f32 = 700.;
const SETTLE_DAMPING_RATIO: f32 = 0.9;

fn wire_travel(travel: DefiniteLength, rem_size: Pixels) -> (TravelUnit, f32) {
	match definite_length(travel, rem_size) {
		wire::DefiniteLength::Dp(dp) => (TravelUnit::Dp, dp),
		wire::DefiniteLength::Fraction(fraction) => (TravelUnit::OwnSize, fraction),
	}
}

/// A drag as the tree keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodeDrag {
	value: Entity<DrivenValue>,
	kind: DragKind,
	axis: wire::Axis,
	id: wire::ValueId,
	min: f32,
	max: f32,
	travel_unit: TravelUnit,
	travel: f32,
	snap_points: SnapPointsBuf,
	settle: wire::Timing,
	scrolls_content_at: ContentScroll,
	presses: NamedValues,
	velocity_threshold: Option<f32>,
	positional_threshold: Option<f32>,
	coast: Option<f32>,
	after_long_press: bool,
	across: Option<Box<NodeDrag>>,
}

impl NodeDrag {
	/// The values that the drag and the one across it move and press.
	pub(crate) fn values(&self) -> impl Iterator<Item = &Entity<DrivenValue>> {
		iter::once(self)
			.chain(self.across())
			.flat_map(|drag| iter::once(&drag.value).chain(drag.presses.values()))
	}

	/// The drag that a finger runs together with this one, if there is one.
	pub(crate) fn across(&self) -> Option<&Self> {
		self.across.as_deref()
	}

	/// The value of the node's `Drag` prop, or of its `DragAcross` for the drag across another.
	pub(crate) fn wire(&self) -> wire::Drag<'_> {
		wire::Drag {
			kind: self.kind,
			axis: self.axis,
			value: self.id,
			min: self.min,
			max: self.max,
			travel_unit: self.travel_unit,
			travel: self.travel,
			snap_points: self.snap_points.as_records(),
			settle: self.settle,
			scrolls_content_at: self.scrolls_content_at,
			presses: self.presses.ids(),
			velocity_threshold: self.velocity_threshold,
			positional_threshold: self.positional_threshold,
			coast: self.coast,
			after_long_press: self.after_long_press,
		}
	}
}

/// Where a [`DrivenValue`] that a [`Drag`] or a [`Pinch`](super::Pinch) moved came to rest, which the
/// value emits once for each. App code hears of it with [`subscribe`](crate::Context::subscribe), on
/// the value and not on an element, so a drag's end reaches the value even if the element that
/// started it is gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragEnded {
	/// The value settled at `number`: on the snap point at `snap` in the drag's snap points, or,
	/// if the drag has none, as a pinch never does, where the finger left it or its
	/// [coast](Drag::coast) ended.
	Settled { snap: Option<usize>, number: f32 },
	/// Something else moved the value before it came to rest, such as a command of the app's or
	/// another drag, and it was at the number when it did, or the host detached before it told of
	/// the drag's end.
	Cancelled(f32),
}

impl DragEnded {
	/// The value's number when the drag ended.
	#[must_use]
	pub fn number(self) -> f32 {
		match self {
			Self::Settled { number, .. } | Self::Cancelled(number) => number,
		}
	}
}

impl EventEmitter<DragEnded> for DrivenValue {}

/// That the finger let go of a [`DrivenValue`] that a [`Drag`] or a [`Pinch`](super::Pinch)
/// moved, and where the host settles it, which the value emits once for each drag that lets it go:
/// after the drag's [`DragStarted`], and before its [`DragEnded`], which comes once the value is at
/// rest. The host tells of it as it lets go of the value, even one that is at rest there already,
/// so that app code can act on where the value goes while it gets there, as a mini player that
/// takes taps once it is let go toward its open snap point does. App code hears of it with
/// [`subscribe`](crate::Context::subscribe) on the value, as of [`DragEnded`].
///
/// A drag lets go of its value as the finger lifts, at the finger's speed. One that ends while the
/// finger is down lets go of it at rest and is [`cancelled`](Self::cancelled), and the value settles
/// all the same. Content that [scrolls](Drag::scrolls_content_at) lets go of the value as the finger
/// lifts or its fling ends. A tap that sets a [position](Drag::position) drag's value emits
/// [`DragStarted`], this and [`DragEnded`] in turn. A pinch lets go of its values as its last finger
/// lifts: a pan that [coasts](super::Pinch::coast) to where its coast ends, and each other value
/// where it is.
///
/// A value that something else takes while the finger holds it, such as a command of the app's or
/// another drag, emits [`DragEnded::Cancelled`] without this. One that a finger takes again while
/// it settles emits [`DragEnded::Cancelled`] where the finger took it, and then [`DragStarted`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragReleased {
	/// The index in the drag's snap points of the one that the value settles on, or `None` if the
	/// drag has none, as a pinch never does.
	pub snap: Option<usize>,
	/// The number at which the value comes to rest unless something else moves it first: its snap
	/// point's, where its [coast](Drag::coast) ends, or where the finger left it.
	pub target: f32,
	/// How fast the value moved as the finger let it go, in its numbers a second, at which a spring
	/// that settles it starts. A value let go at rest, as a [position](Drag::position) drag's always
	/// is, has 0, and so has one that a pinch lets go of without a [coast](super::Pinch::coast).
	pub velocity: f32,
	/// Whether the drag ended without the finger lifting: the system cancelled the touch, another
	/// drag or a pinch took it over, the element stopped declaring the drag or went away, or the
	/// host detached. The user dropped nothing then, so an app that acts on a drop puts back what
	/// the finger carried. The value settles as after a lift, so its [`DragEnded`] is
	/// [`Settled`](DragEnded::Settled) unless something else moves it first.
	pub cancelled: bool,
}

impl EventEmitter<DragReleased> for DrivenValue {}

/// That a finger took a [`DrivenValue`] to move it with a [`Drag`] or a
/// [`Pinch`](super::Pinch), which the value emits once for each, before the [`DragReleased`] and
/// the [`DragEnded`] that end it. A drag takes the value once the finger moves past touch slop, or
/// has held still for a [long press](Drag::after_long_press), content that
/// [scrolls](Drag::scrolls_content_at) takes it once its scroll first moves it, and a tap that sets
/// a [position](Drag::position) drag's value takes it and ends at once. App code hears of it with
/// [`subscribe`](crate::Context::subscribe) on the value, as of [`DragEnded`], and
/// [`DrivenValue::is_dragging`] says whether a drag that started has yet to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DragStarted;

impl EventEmitter<DragStarted> for DrivenValue {}
