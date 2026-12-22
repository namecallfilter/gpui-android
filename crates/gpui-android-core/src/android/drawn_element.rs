use std::fmt::{self, Debug, Formatter};

use gpui_android_wire::DisplayListBuf;

use crate::{App, Bounds, InteractiveElement, Pixels, Size, Window};

/// What this engine adds to [`InteractiveElement`]: an element that draws behind and over what it
/// shows, with everything that a [`canvas`](crate::canvas) draws with.
///
/// The closures are given the bounds of the element from its top left corner, and can draw past
/// them, and past its rounded corners, which cut only its [`Content`]. Of an element that is drawn as
/// one picture, as [`StyledExt::layer`](super::StyledExt::layer) says, they draw in that picture,
/// which ends at the element's bounds.
///
/// They run as a canvas's do, as the element is rendered, once its size is known. An element whose
/// style gives it an absolute width and height is drawn on in the render that adds it. Any other
/// element is shown without its drawings until the host has laid it out and its view is rendered
/// again, or not at all until then if it has a [`draw_with_content`](Self::draw_with_content). When
/// the host lays the element out at another size, it scales the drawings to that size, but not the
/// content, until the next render draws them at it.
///
/// [`Animated::Drawing`](super::Animated::Drawing) moves the drawings from one render's to the
/// next's. They change nothing about where the element is touched, and accessibility services do
/// not read them.
///
/// An element that is given several draws each one around the content with those before it.
pub trait DrawnElement: InteractiveElement {
	/// Draw what `paint` paints behind the element's content.
	#[must_use]
	fn draw_behind(
		self, paint: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
	) -> Self {
		draw(self, false, |content, bounds, window, cx| {
			paint(bounds, window, cx);
			content.paint(window);
		})
	}

	/// Draw what `paint` paints over the element's content.
	#[must_use]
	fn draw_over(
		self, paint: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
	) -> Self {
		draw(self, false, |content, bounds, window, cx| {
			content.paint(window);
			paint(bounds, window, cx);
		})
	}

	/// Draw what `paint` paints in place of the element's content, which it paints with
	/// [`Content::paint`]: in a transform, a clip, a layer or a blend mode, any number of times, or
	/// not at all.
	#[must_use]
	fn draw_with_content(
		self, paint: impl FnOnce(&Content, Bounds<Pixels>, &mut Window, &mut App) + 'static,
	) -> Self {
		draw(self, true, paint)
	}
}

impl<E: InteractiveElement> DrawnElement for E {}

fn draw<E: InteractiveElement>(
	mut element: E, places_content: bool,
	paint: impl FnOnce(&Content, Bounds<Pixels>, &mut Window, &mut App) + 'static,
) -> E {
	let paint = Box::new(paint);
	let drawings = &mut element.interactivity().extras_mut().drawings;
	drawings.push(DrawingAround {
		paint,
		places_content,
	});
	element
}

/// What an element shows: its background, its border and what is in it, but not its shadows, with
/// the drawings that it was given before the one that [paints](Self::paint) this.
#[derive(Debug)]
pub struct Content {
	list: DisplayListBuf,
}

impl Content {
	/// Paint the content where it is laid out, in the transforms and clips around the call. A
	/// [blend mode](super::BlendedDrawing::with_blend_mode) around the call combines it as one
	/// picture.
	///
	/// # Panics
	///
	/// Panics outside of the closure that was given the content.
	pub fn paint(&self, window: &mut Window) {
		let list = window.drawing();
		let as_layer = self.list.as_list().commands().len() > 1 && list.is_blending();
		if as_layer {
			list.layer(1., None);
		}
		list.append(&self.list);
		if as_layer {
			list.end();
		}
	}
}

/// A drawing around what an element shows.
pub(crate) struct DrawingAround {
	paint: Box<PaintAround>,
	/// Whether it decides where the content is drawn, and if it is.
	places_content: bool,
}

type PaintAround = dyn FnOnce(&Content, Bounds<Pixels>, &mut Window, &mut App);

impl DrawingAround {
	/// Records `drawings`, each around those before it, on an element of `size`. While the size is not
	/// known, only the content is drawn, or nothing if one of them places it.
	pub(crate) fn record(
		drawings: Vec<Self>, size: Option<Size<Pixels>>, window: &mut Window, cx: &mut App,
	) -> DisplayListBuf {
		let mut list = DisplayListBuf::default();
		if size.is_some() || !drawings.iter().any(|drawing| drawing.places_content) {
			list.content();
		}
		let Some(size) = size else {
			return list;
		};
		for Self { paint, .. } in drawings {
			let content = Content { list };
			let paint = |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
				paint(&content, bounds, window, cx);
			};
			list = window.record(size, paint, cx);
		}
		list
	}
}

impl Debug for DrawingAround {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("DrawingAround").finish_non_exhaustive()
	}
}
