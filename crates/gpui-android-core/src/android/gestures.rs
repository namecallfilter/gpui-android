use super::ClickSource;
use crate::listeners::ElementListener;
use crate::{App, InteractiveElement, Pixels, Point, Window};

/// What an [`on_long_press`](GestureElement::on_long_press) listener is told of a long press.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LongPressEvent {
	/// What made the long press.
	pub source: ClickSource,
	/// Where in the window the finger came down, or `None` for a long press that a keyboard or an
	/// accessibility service made, which is at no point.
	pub position: Option<Point<Pixels>>,
}

/// What an [`on_double_tap`](GestureElement::on_double_tap) listener is told of a double tap.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct DoubleTapEvent {
	/// Where in the window the finger came down for the second tap.
	pub position: Point<Pixels>,
}

/// What this engine adds to [`InteractiveElement`]: the long press and the double tap, which
/// Android's views and Compose tell apart from a click.
///
/// Like an element with click listeners, one with either of these is a click target: Android
/// presses it, and a click on it runs the click listeners of the elements around it too. A touch is
/// on the innermost click target under the finger, so a double tap on a button inside the element
/// is none of the element's. A long press on a click target inside the element that takes none
/// itself and does not [occlude](InteractiveElement::occlude), such as a button, is the element's,
/// unless an overlay or an element that occludes is between them. A text input takes its own long
/// presses, which select its text. Only the listeners of the element that takes the gesture run,
/// from the first added to the last, unless one of them calls [`App::stop_propagation`].
pub trait GestureElement: InteractiveElement {
	/// Bind the given callback to long presses of this element, or of a click target inside it
	/// that takes none itself: a finger that stays down on it for the time that the user has set
	/// in Android, Enter or Space held down while it has focus, or an accessibility service that
	/// asks for one.
	///
	/// The listener runs while the finger is still down, as Android gives its haptic feedback for
	/// a long press, and the press makes no click when the finger lifts. A finger that moves off
	/// the element it pressed, or that something around it starts to scroll or drag with, makes
	/// none.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_long_press(
		mut self, listener: impl Fn(&LongPressEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.long_press
			.push(ElementListener::new(listener));
		self
	}

	/// Bind the given callback to double taps of this element: two taps of a finger on it, the
	/// second of which comes down near the first within 300 ms of it, as Android has it.
	///
	/// The two taps make no click. A tap that no second follows is a click, which the click
	/// listeners of this element and of those around it are told of only once the 300 ms have
	/// passed, so only an element that needs a double tap takes one. A second touch that ends as
	/// no tap, as one that scrolls or is a long press does, leaves the first a click, which is told
	/// of before the long press.
	///
	/// A click that a keyboard or an accessibility service makes is told of at once and never makes
	/// a double tap, so what a double tap does is offered to their users in another way too.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::GestureElement;
	/// use gpui::prelude::*;
	/// use gpui::{ClickEvent, Window, div};
	///
	/// struct Photo {
	/// 	liked: bool,
	/// 	open: bool,
	/// }
	///
	/// impl Render for Photo {
	/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
	/// 		div()
	/// 			.id("photo")
	/// 			.size_full()
	/// 			.on_click(cx.listener(|photo: &mut Self, _: &ClickEvent, _, cx| {
	/// 				photo.open = true;
	/// 				cx.notify();
	/// 			}))
	/// 			.on_double_tap(cx.listener(|photo: &mut Self, _, _, cx| {
	/// 				photo.liked = true;
	/// 				cx.notify();
	/// 			}))
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_double_tap(
		mut self, listener: impl Fn(&DoubleTapEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.double_tap
			.push(ElementListener::new(listener));
		self
	}
}

impl<E: InteractiveElement> GestureElement for E {}
