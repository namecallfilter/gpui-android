//! Whether a finger went down on an element while an overlay that is not modal was shown.

use std::mem;

use gpui::prelude::*;
use gpui::{App, Entity, MouseButton};

/// Whether a finger went down on an element while an overlay that is not modal was shown, which is
/// also a touch outside the overlay, so that the overlay's listener for a touch outside, which runs
/// after the element's for the finger going down, can leave the touch to the element.
#[derive(Default)]
pub(crate) struct DownWhileShown(bool);

impl DownWhileShown {
	/// Has `element` keep in `down` whether a finger goes down on it while the overlay is `shown`.
	pub(crate) fn keep<E: InteractiveElement>(element: E, shown: bool, down: &Entity<Self>) -> E {
		let pressed = down.clone();
		element.on_mouse_down(MouseButton::Left, move |_, _, cx| {
			pressed.update(cx, |down, _| down.0 = shown);
		})
	}

	/// Whether the finger went down on the element, which `down` then forgets.
	pub(crate) fn take(down: &Entity<Self>, cx: &mut App) -> bool {
		down.update(cx, |down, _| mem::take(&mut down.0))
	}
}
