use crate::{InteractiveElement, Path, Pixels, Size};

/// What this engine adds to [`InteractiveElement`]: an element cut to the shape of a path.
pub trait ClippedElement: InteractiveElement {
	/// Cut the element to the inside of `path`, which is drawn in a box `view_box` big from its top
	/// left corner. The path is stretched with that box to the element's, whatever size the element
	/// is laid out at. A path that is stroked cuts as one filled with the even-odd rule does, and a
	/// `view_box` with no area leaves nothing of the element.
	///
	/// Everything the element draws is cut: its background, its border, its ripple and what is in
	/// it. Its shadows are those of its box, and are not cut, and it takes touches in all of its
	/// bounds.
	#[must_use]
	fn clip_path(mut self, path: &Path, view_box: Size<Pixels>) -> Self {
		self.interactivity().extras_mut().clip_shape = Some(path.clip_shape(view_box));
		self
	}
}

impl<E: InteractiveElement> ClippedElement for E {}
