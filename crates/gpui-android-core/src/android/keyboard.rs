//! Room for the on-screen keyboard, which a desktop window has none of.

use crate::InteractiveElement;

/// What this engine adds to [`InteractiveElement`]: room for the keyboard.
pub trait KeyboardAvoidingElement: InteractiveElement {
	/// Avoid the keyboard: how far up from the bottom of the host's view the keyboard covers it is
	/// added to the element's own bottom padding. An element that is also
	/// [padded by the safe area](super::SafeAreaElement::safe_area_padding_at) at its bottom is
	/// padded there by whichever of the two covers more, and one padded by it at other sides alone
	/// by the keyboard alone.
	///
	/// The host pads it without waiting for a render: from Android 11 on in each frame as the
	/// keyboard slides, and before that once the keyboard has moved. It adds what covers the
	/// bottom of its view, so the element is one that reaches that edge, such as the root.
	///
	/// See [`WindowExt::keyboard_inset`](super::WindowExt::keyboard_inset) for how far it reaches.
	#[must_use]
	fn avoid_keyboard(mut self) -> Self {
		self.interactivity().extras_mut().avoids_keyboard = true;
		self
	}
}

impl<E: InteractiveElement> KeyboardAvoidingElement for E {}
