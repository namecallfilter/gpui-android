//! Pinches that the host runs, which GPUI has no event for.

use std::ops::RangeInclusive;

use gpui_android_wire::{self as wire, ValueId, ValueSource};

use super::DrivenValue;
use crate::{App, Entity};

/// What two fingers do to the element that declares this with
/// [`DrivenElement::pinch`](super::DrivenElement::pinch): [scale](Self::scale) it, [turn](Self::rotate)
/// it and [move](Self::pan) it, each if the pinch is given [free](DrivenValue::free) values for it,
/// which the host moves with the fingers, whether or not the app thread is free.
///
/// The host takes the touch from the elements under the fingers, which are no longer pressed and
/// make no click, once two fingers that came down on the element have moved past Android's touch slop
/// toward, away from or around each other, or either of them has moved past it if the pinch pans,
/// each measured from where it came down. That is before an element around it or in it scrolls with
/// the first finger, which it measures so too. Two fingers that move side by side on a pinch that
/// does not pan still scroll such an element, which then keeps the touch, as it does one it took from
/// the first finger before the second came down.
///
/// The values say how an element is drawn that is bound to all of them, the one that declares the
/// pinch or one centered in it, and the point of that element between the fingers stays between them
/// if the pinch pans, and otherwise the element is scaled and turned about its middle. While more
/// than two fingers are down, the pinch follows the two that came down first. While one is, the pinch
/// pans with it, so fingers can lift and come down again.
///
/// When the last finger lifts, every value stays where it is and emits
/// [`DragEnded`](super::DragEnded): the scale first, then the rotation and the pan, so that an app
/// that hears where the pan ended knows the scale. An app that wants the element back within some
/// bounds [animates](DrivenValue::animate_to) the values there then. A value that something else
/// takes over during the pinch leaves the others with the fingers.
///
/// # Examples
///
/// A picture that two fingers zoom up to eight times, turn and move:
///
/// ```
/// use gpui::android::{Bound, DrivenElement, DrivenValue, Pinch};
/// use gpui::prelude::*;
/// use gpui::{Entity, Img, img, px};
///
/// struct Zoom {
/// 	scale: Entity<DrivenValue>,
/// 	rotation: Entity<DrivenValue>,
/// 	x: Entity<DrivenValue>,
/// 	y: Entity<DrivenValue>,
/// }
///
/// impl Zoom {
/// 	fn picture(&self) -> Img {
/// 		let Self {
/// 			scale,
/// 			rotation,
/// 			x,
/// 			y,
/// 		} = self;
/// 		img("file:///android_asset/picture.jpg")
/// 			.pinch(
/// 				Pinch::new()
/// 					.scale(scale, 1.0..=8.)
/// 					.rotate(rotation)
/// 					.pan(x, y),
/// 			)
/// 			.bind(scale, Bound::scale_x([(1., 1.), (8., 8.)]))
/// 			.bind(scale, Bound::scale_y([(1., 1.), (8., 8.)]))
/// 			.bind(rotation, Bound::rotate([(-3600., -3600.), (3600., 3600.)]))
/// 			.bind(
/// 				x,
/// 				Bound::translate_x([(-4000., px(-4000.)), (4000., px(4000.))]),
/// 			)
/// 			.bind(
/// 				y,
/// 				Bound::translate_y([(-4000., px(-4000.)), (4000., px(4000.))]),
/// 			)
/// 	}
/// }
/// ```
#[derive(Debug, Clone, Default)]
#[must_use]
pub struct Pinch {
	scale: Option<Scale>,
	rotation: Option<Entity<DrivenValue>>,
	pan: Option<Pan>,
}

#[derive(Debug, Clone)]
struct Scale {
	value: Entity<DrivenValue>,
	bounds: RangeInclusive<f32>,
}

#[derive(Debug, Clone)]
struct Pan {
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
}

impl Pinch {
	/// A pinch that does nothing until it is given what it moves.
	pub fn new() -> Self {
		Self::default()
	}

	/// Has `value`, how many times its size the element is drawn, grow as many times as the distance
	/// between the fingers does, within `bounds`.
	///
	/// # Panics
	///
	/// Panics if the bounds are not finite numbers above 0, or the start is above the end.
	pub fn scale(mut self, value: &Entity<DrivenValue>, bounds: RangeInclusive<f32>) -> Self {
		assert!(
			*bounds.start() > 0. && bounds.end().is_finite() && bounds.start() <= bounds.end(),
			"a pinch's scale is kept between finite numbers above 0, from the lower to the higher, \
			 not {bounds:?}"
		);
		self.scale = Some(Scale {
			value: value.clone(),
			bounds,
		});
		self
	}

	/// Has `value`, how far the element is turned in degrees clockwise, turn with the fingers. It
	/// goes on past a full turn, either way.
	pub fn rotate(mut self, value: &Entity<DrivenValue>) -> Self {
		self.rotation = Some(value.clone());
		self
	}

	/// Has `x` and `y`, how far the element is drawn from where it is laid out in logical pixels,
	/// follow the fingers, with no bounds. `x` grows to the right, or to the left in a right-to-left
	/// layout, as [`translate_x`](super::StyledExt::translate_x) does.
	///
	/// One finger alone does not start the pinch. An element that one finger pans too
	/// [drags](super::DrivenElement::drag) the same values, and a second finger that comes down
	/// during that drag pinches from there, for which each value that the drag moved emits
	/// [`DragEnded::Cancelled`](super::DragEnded::Cancelled).
	pub fn pan(mut self, x: &Entity<DrivenValue>, y: &Entity<DrivenValue>) -> Self {
		self.pan = Some(Pan {
			x: x.clone(),
			y: y.clone(),
		});
		self
	}

	/// The pinch as a node that shows the element declares it.
	///
	/// # Panics
	///
	/// Panics if the pinch moves no value, the same one twice, or one that is not
	/// [free](DrivenValue::free).
	pub(crate) fn lower(self, cx: &App) -> NodePinch {
		let mut values = Vec::new();
		let mut name = |value: Entity<DrivenValue>| {
			let free = cx.read_untracked(&value);
			assert!(
				free.source() == ValueSource::Free,
				"a pinch moves only values that `DrivenValue::free` made"
			);
			assert!(
				!values.contains(&value),
				"a pinch moves a different value for each thing it does"
			);
			values.push(value);
			free.id()
		};
		let (min_scale, max_scale) = self.scale.as_ref().map_or((1., 1.), |scale| {
			(*scale.bounds.start(), *scale.bounds.end())
		});
		let scale = self.scale.map(|scale| name(scale.value));
		let rotation = self.rotation.map(&mut name);
		let pan: Option<(ValueId, ValueId)> = self.pan.map(|pan| (name(pan.x), name(pan.y)));
		let (pan_x, pan_y) = pan.unzip();
		assert!(
			!values.is_empty(),
			"a pinch scales, rotates or pans its element"
		);
		NodePinch {
			values,
			wire: wire::Pinch {
				scale,
				min_scale,
				max_scale,
				rotation,
				pan_x,
				pan_y,
			},
		}
	}
}

/// A pinch as the tree keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodePinch {
	values: Vec<Entity<DrivenValue>>,
	wire: wire::Pinch,
}

impl NodePinch {
	/// The values that the pinch moves.
	pub(crate) fn values(&self) -> &[Entity<DrivenValue>] {
		&self.values
	}

	/// The value of the node's `Pinch` prop.
	pub(crate) fn wire(&self) -> wire::Pinch {
		self.wire
	}
}
