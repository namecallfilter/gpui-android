use crate::android::Timing;
use crate::element::seal::Sealed;
use crate::{Pixels, Point};

/// What this engine adds to [`ScrollHandle`](crate::ScrollHandle): a scroll to an offset that the
/// host animates.
pub trait ScrollHandleExt: Sealed {
	/// Scrolls the element to `offset`, as [`set_offset`](crate::ScrollHandle::set_offset) does,
	/// but from where it is, a frame at a time, with `timing`, as Compose's `animateScrollTo` does.
	///
	/// The host starts the scroll once it has laid out the views of the turn, toward `offset`
	/// held inside what the element scrolls, so an offset past an end scrolls to that end.
	/// [`offset`](crate::ScrollHandle::offset) is where the host last said the element is as it
	/// moves, where `set_offset` gives it `offset` at once, and a new Activity starts the element
	/// there. A touch that goes down on the element stops the scroll where it is, as it stops a
	/// fling, and so do any other scroll, such as a drag or what an accessibility service scrolls,
	/// and a later `set_offset` or `scroll_to_bottom`. A later `animate_to` takes over from where
	/// the element is, and a spring at the speed it has. While the system's settings turn
	/// animations off, the element goes to `offset` at once.
	///
	/// A value that follows the element's offset follows the scroll, and one that follows its
	/// movement does not, as with a scroll that `set_offset` asks for.
	fn animate_to(&self, offset: Point<Pixels>, timing: Timing);
}
