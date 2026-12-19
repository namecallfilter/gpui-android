// Adapted from gpui 0.3.0, `src/elements/canvas.rs`.

use std::fmt::{self, Debug, Formatter};
use std::marker::PhantomData;

use crate::android::Transitioned;
use crate::element::seal::Sealed;
use crate::element::{CanvasNodeElement, ElementKind, NodeElement, PaintCanvas};
use crate::{
	AnyElement, App, Bounds, Element, Interactivity, Pixels, StyleRefinement, Styled, Window,
};

/// Construct a canvas element with the given paint callback.
/// Useful for adding short term custom drawing to a view.
///
/// The callbacks draw with [`Window::paint_path`] and [`Window::with_content_mask`]. They are
/// given the canvas's bounds, whose origin is zero: what they draw is in pixels from the canvas's
/// top left corner. What they draw is sent to the host, which draws it again whenever the canvas
/// is shown.
///
/// The callbacks run as the canvas is rendered, once its size is known. A canvas whose style gives
/// it an absolute width and height is drawn in the render that adds it, at that size. Any other
/// canvas is blank until the host lays it out and reports its size, which renders the view the
/// canvas is in again. When the host lays a canvas out at another size than it was drawn at, it
/// scales the drawing to that size and reports the size once, and the next render draws the
/// canvas at it.
pub fn canvas<T>(
	prepaint: impl 'static + FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> T,
	paint: impl 'static + FnOnce(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T> {
	let draw = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
		let prepainted = prepaint(bounds, window, cx);
		paint(bounds, prepainted, window, cx);
	};
	Canvas::new(PaintCanvas::Once(Box::new(draw)))
}

/// A canvas element, meant for accessing the low level paint API without defining a whole
/// custom element.
pub struct Canvas<T> {
	interactivity: Interactivity,
	paint: PaintCanvas,
	prepainted: PhantomData<fn() -> T>,
}

impl<T> Canvas<T> {
	pub(crate) fn new(paint: PaintCanvas) -> Self {
		Self {
			interactivity: Interactivity::default(),
			paint,
			prepainted: PhantomData,
		}
	}
}

impl<T> Debug for Canvas<T> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Canvas")
			.field("interactivity", &self.interactivity)
			.finish_non_exhaustive()
	}
}

impl<T> Styled for Canvas<T> {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl<T> Sealed for Canvas<T> {}

impl<T> Transitioned for Canvas<T> {
	fn transition_state(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl<T: 'static> Element for Canvas<T> {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Canvas(Box::new(
			CanvasNodeElement {
				interactivity: self.interactivity,
				paint: self.paint,
			},
		))))
	}
}
