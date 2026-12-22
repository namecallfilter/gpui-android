use std::ops::Add;

use gpui_android_wire::{self as wire, FrameId, FrameQuantity, PropId, ValueSource};

use crate::{App, InteractiveElement, Interactivity, Pixels};

/// A handle to the frame that the host lays an element out in, which props of other elements take
/// their lengths from, as CSS's `anchor()` and `anchor-size()` take them from an anchor's box.
///
/// An element tracks the handle with [`track_frame`](FrameElement::track_frame), and another
/// element follows its frame with a length that [`width`](Self::width), [`height`](Self::height)
/// or [`left`](Self::left) makes, given to [`w_frame`](FrameElement::w_frame),
/// [`h_frame`](FrameElement::h_frame), [`pt_frame`](FrameElement::pt_frame) and the other
/// paddings, [`translate_x_frame`](FrameElement::translate_x_frame),
/// [`translate_y_frame`](FrameElement::translate_y_frame),
/// [`translate_x_relative_to`](FrameElement::translate_x_relative_to),
/// [`translate_y_relative_to`](FrameElement::translate_y_relative_to) or a list's
/// [`refresh_offset_frame`](super::ListElement::refresh_offset_frame). A
/// [`list_movement`](super::DrivenValue::list_movement) or a
/// [`scroll_movement`](super::DrivenValue::scroll_movement) can range up to such a length too.
///
/// The host gives the prop its length in the layout that first lays out both elements, before it
/// draws the frame, and again after each layout that moves the frame, as it shows a value that a
/// render gives the prop: a change moves under the prop's transition. The frame is that of the
/// element that the handle names: of the elements that track it and are laid out with the prop's,
/// in the same window, the same overlay or the same row of a list, the last in tree order. An
/// element in a row of a list, or in an overlay, that no element in the row or the overlay tracks
/// the handle for takes a width or a height from the frame that the handle names where the list,
/// or the element that the overlay is declared in, is laid out, as the host last laid it out. So
/// a row can follow a header that floats over the list, and a menu can be as wide as the field
/// that opens it. A width, a height or a padding follows it only where it can move no frame that a
/// handle names: the element or one around it is absolutely positioned, or the frame is outside
/// its row or its overlay, and the nearest such element, or else the row or the overlay, neither
/// is nor holds one that a handle names. The layout that the
/// width, height or padding then takes is laid out again in the same frame. So a height follows a
/// frame whose text grows with the system's font scale in the layout that grows it.
/// Until it has a length, and while it follows no frame, the prop shows the value that the
/// element gives it otherwise, which is its default if it gives none.
///
/// A handle names its frame for as long as the app keeps it. One made in each render names
/// another frame each time, which the host is sent for both elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameHandle(FrameId);

/// A length that a prop takes from the frame of a [`FrameHandle`]: a scale times one of the
/// frame's lengths, plus an offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameLength {
	frame: FrameId,
	quantity: FrameQuantity,
	scale: f32,
	offset: Pixels,
}

/// What this engine adds to [`InteractiveElement`]: a frame that props of other elements take their
/// lengths from, and props that take theirs from the frame of another element, as
/// [`FrameHandle`] says. A later length for one prop replaces an earlier one.
pub trait FrameElement: InteractiveElement {
	/// Has the frame that the host lays the element out in be the one that `handle` names.
	#[must_use]
	fn track_frame(mut self, handle: &FrameHandle) -> Self {
		self.interactivity().extras_mut().tracked_frame = Some(*handle);
		self
	}

	/// Has the element's width be `length`, which is one of a frame's [width](FrameHandle::width)
	/// or [height](FrameHandle::height).
	#[must_use]
	fn w_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::Width, length)
	}

	/// Has the element's height be `length`, which is one of a frame's
	/// [width](FrameHandle::width) or [height](FrameHandle::height).
	#[must_use]
	fn h_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::Height, length)
	}

	/// Has the padding at the element's top be `length`, which is one of a frame's
	/// [width](FrameHandle::width) or [height](FrameHandle::height). So the content under a
	/// header that floats over it starts below the header, as the header's height changes.
	#[must_use]
	fn pt_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::PaddingTop, length)
	}

	/// Has the padding at the element's right be `length`, as [`pt_frame`](Self::pt_frame) has
	/// it at the top.
	#[must_use]
	fn pr_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::PaddingRight, length)
	}

	/// Has the padding at the element's bottom be `length`, as [`pt_frame`](Self::pt_frame) has
	/// it at the top.
	#[must_use]
	fn pb_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::PaddingBottom, length)
	}

	/// Has the padding at the element's left be `length`, as [`pt_frame`](Self::pt_frame) has it
	/// at the top.
	#[must_use]
	fn pl_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::PaddingLeft, length)
	}

	/// Has how far right of where it is laid out the element is drawn, as
	/// [`translate_x`](super::StyledExt::translate_x) gives it, be `length`.
	#[must_use]
	fn translate_x_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::TranslateX, length)
	}

	/// Has how far down from where it is laid out the element is drawn, as
	/// [`translate_y`](super::StyledExt::translate_y) gives it, be `length`.
	#[must_use]
	fn translate_y_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::TranslateY, length)
	}

	/// Has a fraction of how far right of where it is laid out the element is drawn be of
	/// `length` rather than of the element's own width, whether
	/// [`translate_x`](super::StyledExt::translate_x), a transition, an entrance, an exit or a
	/// [`Bound::translate_x`](super::Bound::translate_x) gives it, as `relative(-1.)`.
	#[must_use]
	fn translate_x_relative_to(self, length: FrameLength) -> Self {
		follow(self, PropId::TranslateXRelativeTo, length)
	}

	/// Has a fraction of how far down from where it is laid out the element is drawn be of
	/// `length` rather than of the element's own height, as
	/// [`translate_x_relative_to`](Self::translate_x_relative_to) has it across. A
	/// [`Bound::translate_y`](super::Bound::translate_y) to `relative(-1.)` then slides the
	/// element up by the height of a header that `length` follows, as the header's height changes.
	#[must_use]
	fn translate_y_relative_to(self, length: FrameLength) -> Self {
		follow(self, PropId::TranslateYRelativeTo, length)
	}

	/// Has how long the [gap](super::StyledExt::border_gap) in the element's border is be
	/// `length`.
	#[deprecated(
		note = "give `w_frame` to a hole that `BlendMode::DestinationOut` cuts in a `layer`"
	)]
	#[must_use]
	fn border_gap_length_frame(self, length: FrameLength) -> Self {
		follow(self, PropId::BorderGapLength, length)
	}
}

impl<E: InteractiveElement> FrameElement for E {}

/// The ids of an app's frame handles. Each handle takes the next, so no id names a second frame.
#[derive(Debug, Default)]
pub(crate) struct FrameIds {
	next: u32,
}

impl FrameIds {
	fn next(&mut self) -> FrameId {
		let id = FrameId(self.next);
		self.next = self
			.next
			.checked_add(1)
			.expect("an app makes fewer than 2^32 frame handles");
		id
	}
}

impl FrameHandle {
	/// Makes a handle that names a frame no other handle names.
	#[must_use]
	pub fn new(cx: &mut App) -> Self {
		Self(cx.frame_ids.next())
	}

	/// The width of the frame.
	#[must_use]
	pub fn width(self) -> FrameLength {
		self.length(FrameQuantity::Width)
	}

	/// The height of the frame.
	#[must_use]
	pub fn height(self) -> FrameLength {
		self.length(FrameQuantity::Height)
	}

	/// How far right the frame's left edge is of the left edge of the element whose prop takes
	/// the length, each where it is laid out, before either is translated.
	#[must_use]
	pub fn left(self) -> FrameLength {
		self.length(FrameQuantity::Left)
	}

	pub(crate) fn id(self) -> FrameId {
		self.0
	}

	fn length(self, quantity: FrameQuantity) -> FrameLength {
		FrameLength {
			frame: self.0,
			quantity,
			scale: 1.,
			offset: Pixels::ZERO,
		}
	}
}

impl FrameLength {
	/// This length times `scale`.
	///
	/// # Panics
	///
	/// Panics if `scale` is not a finite number.
	#[must_use]
	pub fn times(self, scale: f32) -> Self {
		assert!(
			scale.is_finite(),
			"a frame length is scaled by a finite number"
		);
		Self {
			scale: self.scale * scale,
			offset: self.offset * scale,
			..self
		}
	}

	/// The source of a value that scrolls along `axis` move from 0 to this length.
	pub(super) fn scroll_movement(self, axis: wire::Axis) -> ValueSource {
		ValueSource::ScrollMovementToFrame {
			axis,
			frame: self.frame,
			quantity: self.quantity,
			scale: self.scale,
			offset: self.offset.into(),
		}
	}

	fn of(self, prop: PropId) -> wire::FrameLength {
		wire::FrameLength {
			prop,
			frame: self.frame,
			quantity: self.quantity,
			scale: self.scale,
			offset: self.offset.into(),
		}
	}
}

impl Add<Pixels> for FrameLength {
	type Output = Self;

	/// This length plus `offset`.
	///
	/// # Panics
	///
	/// Panics if `offset` is not a finite length.
	fn add(self, offset: Pixels) -> Self {
		assert!(
			f32::from(offset).is_finite(),
			"a frame length is offset by a finite length"
		);
		Self {
			offset: self.offset + offset,
			..self
		}
	}
}

fn follow<E: InteractiveElement>(mut element: E, prop: PropId, length: FrameLength) -> E {
	follow_in(element.interactivity(), prop, length);
	element
}

/// Has `prop` of the element whose interactivity is `interactivity` take `length`, in place of
/// any length it took before.
pub(crate) fn follow_in(interactivity: &mut Interactivity, prop: PropId, length: FrameLength) {
	follow_length(
		&mut interactivity.extras_mut().frame_lengths,
		length.of(prop),
	);
}

/// Adds `length` to `lengths`, in place of any length they had for its prop.
pub(crate) fn follow_length(lengths: &mut Vec<wire::FrameLength>, length: wire::FrameLength) {
	lengths.retain(|kept| kept.prop != length.prop);
	lengths.push(length);
}
