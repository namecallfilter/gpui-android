//! Where a container that scrolls sideways settles, which a desktop's scroll containers leave to
//! wherever the wheel stops.

use crate::InteractiveElement;

/// What this engine adds to [`InteractiveElement`]: offsets that a container that scrolls sideways
/// settles at.
pub trait ScrollSnapElement: InteractiveElement {
	/// Have the element, which scrolls sideways, settle at one of `offsets` once a finger lets it
	/// go: how far it is scrolled from the start of its content, in dp, as
	/// [`ScrollHandle::offset`](crate::ScrollHandle::offset) has it but positive. Either end of its
	/// content is one too, and an offset past the end is the end. A fling settles it on the next
	/// offset the way it moves, however fast, as Compose's
	/// `CarouselDefaults.singleAdvanceFlingBehavior` does, and a release with no fling on the
	/// nearest. It settles with the spring that Compose's does, from the speed of the fling.
	///
	/// Accessibility services' scrolls forward and backward, which go right and left, move it to
	/// the next offset that way. A view that is brought into sight in it, as one that takes the
	/// focus from a key or a screen reader is, takes it to the offset nearest where it would scroll
	/// to show the view, of those that show all of the view if any does.
	///
	/// # Panics
	///
	/// Panics if an offset is not a finite number above the one before. When the element is
	/// rendered, panics if it has offsets and does not scroll sideways only.
	#[must_use]
	fn snap_offsets(mut self, offsets: impl IntoIterator<Item = f32>) -> Self {
		let offsets: Vec<f32> = offsets.into_iter().collect();
		assert!(
			offsets.iter().all(|offset| offset.is_finite())
				&& offsets.windows(2).all(|pair| pair[0] < pair[1]),
			"snap offsets are finite numbers, each above the one before: {offsets:?}"
		);
		self.interactivity().extras_mut().snap_offsets = offsets.into_boxed_slice();
		self
	}
}

impl<E: InteractiveElement> ScrollSnapElement for E {}
