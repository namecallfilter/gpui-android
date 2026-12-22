// Adapted from gpui 0.3.0, `src/interactive.rs`: the key and mouse events, `MouseButton`,
// `NavigationDirection`, and `ClickEvent`'s name, methods and default.

use gpui_android_wire::ClickSource;

use crate::{Keystroke, Modifiers, Pixels, Point};

/// The key down event equivalent for the platform.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyDownEvent {
	/// The keystroke that was generated.
	pub keystroke: Keystroke,

	/// Whether the key is currently held down.
	pub is_held: bool,
}

/// The key up event equivalent for the platform.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyUpEvent {
	/// The keystroke that was released.
	pub keystroke: Keystroke,
}

/// A mouse down event from the platform.
///
/// The mouse is the first finger of a touch, which presses the left button.
#[derive(Clone, Debug, Default)]
pub struct MouseDownEvent {
	/// Which mouse button was pressed.
	pub button: MouseButton,

	/// The position of the mouse on the window.
	pub position: Point<Pixels>,

	/// The modifiers that were held down when the mouse was pressed.
	pub modifiers: Modifiers,

	/// The number of times the button has been clicked.
	pub click_count: usize,

	/// Whether this is the first, focusing click.
	pub first_mouse: bool,
}

impl MouseDownEvent {
	/// Returns true if this mouse down event should focus the element.
	#[must_use]
	pub fn is_focusing(&self) -> bool {
		self.button == MouseButton::Left
	}
}

/// A mouse up event from the platform.
///
/// The mouse is the first finger of a touch, which releases the left button when it lifts.
#[derive(Clone, Debug, Default)]
pub struct MouseUpEvent {
	/// Which mouse button was released.
	pub button: MouseButton,

	/// The position of the mouse on the window.
	pub position: Point<Pixels>,

	/// The modifiers that were held down when the mouse was released.
	pub modifiers: Modifiers,

	/// The number of times the button has been clicked.
	pub click_count: usize,
}

impl MouseUpEvent {
	/// Returns true if this mouse up event should focus the element.
	#[must_use]
	pub fn is_focusing(&self) -> bool {
		self.button == MouseButton::Left
	}
}

/// A click event, generated when an element is tapped or clicked with a mouse, or is activated from
/// a keyboard or by an accessibility service.
#[derive(Debug, Clone)]
pub struct ClickEvent {
	pub(crate) source: ClickSource,
	pub(crate) position: Point<Pixels>,
	pub(crate) modifiers: Modifiers,
	pub(crate) click_count: usize,
}

impl ClickEvent {
	/// What made the click.
	///
	/// A click that the host's own code makes on a view, with `performClick`, counts as a touch.
	#[must_use]
	pub fn source(&self) -> ClickSource {
		self.source
	}

	/// Returns the modifiers that were held during the click event.
	///
	/// Only a click of a mouse has any: those that were held as its button was released.
	#[must_use]
	pub fn modifiers(&self) -> Modifiers {
		self.modifiers
	}

	/// Returns the position of the click event in the window.
	///
	/// It is where the finger lifted or the mouse's button was released, and the bottom left corner
	/// of the element for a click that neither made.
	#[must_use]
	pub fn position(&self) -> Point<Pixels> {
		self.position
	}

	/// Returns the mouse position of the click event, or `None` if no mouse made it.
	#[must_use]
	pub fn mouse_position(&self) -> Option<Point<Pixels>> {
		(self.source == ClickSource::Mouse).then_some(self.position)
	}

	/// Returns if this was a right click, which it never is.
	///
	/// Android clicks no view with the right button of a mouse.
	/// [`PointerEventElement`](crate::android::PointerEventElement) tells of it.
	#[must_use]
	pub fn is_right_click(&self) -> bool {
		false
	}

	/// Returns if this was a middle click, which it never is.
	///
	/// As in GPUI, [`on_click`](crate::StatefulInteractiveElement::on_click) is for the left button.
	/// [`PointerEventElement`](crate::android::PointerEventElement) tells of the others.
	#[must_use]
	pub fn is_middle_click(&self) -> bool {
		false
	}

	/// Returns whether the click is a secondary activation, i.e. a context menu trigger, which it
	/// never is.
	///
	/// A long press is one, and
	/// [`on_long_press`](crate::android::GestureElement::on_long_press) tells of it.
	#[must_use]
	pub fn is_secondary(&self) -> bool {
		false
	}

	/// Returns whether the click was a standard click, which it always is: a tap, a click of a
	/// mouse's left button, or an activation from a keyboard or by an accessibility service.
	#[must_use]
	pub fn standard_click(&self) -> bool {
		true
	}

	/// Returns whether the click focused the element, which it never did.
	///
	/// Android sends a touch to a window whether or not it has focus.
	#[must_use]
	pub fn first_focus(&self) -> bool {
		false
	}

	/// Returns the click count of the click event: how many clicks in a row a finger or a mouse has
	/// made on the element, each as soon after the last as a double tap is, so 2 for the second click
	/// of a double click. It is 1 for a click that neither made.
	#[must_use]
	pub fn click_count(&self) -> usize {
		self.click_count
	}

	/// Returns whether the click event is generated by a keyboard event.
	#[must_use]
	pub fn is_keyboard(&self) -> bool {
		self.source == ClickSource::Keyboard
	}
}

impl Default for ClickEvent {
	/// A click from a keyboard.
	fn default() -> Self {
		Self {
			source: ClickSource::Keyboard,
			position: Point::default(),
			modifiers: Modifiers::none(),
			click_count: 1,
		}
	}
}

/// An enum representing the mouse button that was pressed.
#[derive(Hash, PartialEq, Eq, Copy, Clone, Debug, Default)]
pub enum MouseButton {
	/// The left mouse button.
	#[default]
	Left,

	/// The right mouse button.
	Right,

	/// The middle mouse button.
	Middle,

	/// A navigation button, such as back or forward.
	Navigate(NavigationDirection),
}

impl MouseButton {
	/// Get all the mouse buttons in a list.
	#[must_use]
	pub fn all() -> Vec<Self> {
		vec![
			MouseButton::Left,
			MouseButton::Right,
			MouseButton::Middle,
			MouseButton::Navigate(NavigationDirection::Back),
			MouseButton::Navigate(NavigationDirection::Forward),
		]
	}
}

/// A navigation direction, such as back or forward.
#[derive(Hash, PartialEq, Eq, Copy, Clone, Debug, Default)]
pub enum NavigationDirection {
	/// The back button.
	#[default]
	Back,

	/// The forward button.
	Forward,
}

/// A mouse move event from the platform.
///
/// The mouse is the first finger of a touch, which moves with the left button pressed, or a mouse
/// or a stylus that hovers, which moves with no button pressed.
#[derive(Clone, Debug, Default)]
pub struct MouseMoveEvent {
	/// The position of the mouse on the window.
	pub position: Point<Pixels>,

	/// The mouse button that was pressed, if any.
	pub pressed_button: Option<MouseButton>,

	/// The modifiers that were held down when the mouse was moved.
	pub modifiers: Modifiers,
}

impl MouseMoveEvent {
	/// Returns true if the left mouse button is currently held down.
	#[must_use]
	pub fn dragging(&self) -> bool {
		self.pressed_button == Some(MouseButton::Left)
	}
}
