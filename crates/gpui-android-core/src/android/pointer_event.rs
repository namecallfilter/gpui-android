use std::time::Duration;

use gpui_android_wire::{PointerAction, PointerTool};

use crate::listeners::ElementListener;
use crate::{
	App, InteractiveElement, Modifiers, MouseButton, NavigationDirection, Pixels, Point, Window,
};

/// What an [`on_pointer_event`](PointerEventElement::on_pointer_event) listener is told of a
/// pointer: what one of them did, and where each of them is.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PointerEvent {
	pub action: PointerAction,
	/// When it happened, since an arbitrary point that stays the same while the app's process runs.
	/// It is to compare with the times of the pointer's other events and
	/// [samples](Pointer::history), as for a speed. From one of a touch to the next, it never goes
	/// back, but it can stay the same.
	pub time: Duration,
	/// The [`id`](Pointer::id) of the pointer that `action` is of.
	pub pointer_id: u32,
	/// Each pointer of the touch that is down, with one that comes up or is cancelled, or the one
	/// that hovers or scrolls, in the order that Android lists them.
	pub pointers: Vec<Pointer>,
	/// The buttons of the mouse or the stylus that are down.
	pub buttons: PointerButtons,
	/// The modifier keys that are down.
	pub modifiers: Modifiers,
	/// How far a [`Scroll`](PointerAction::Scroll) turned a mouse's wheel, in its notches, or
	/// scrolled a touchpad: `x` toward the right and `y` up, as Android's `AXIS_HSCROLL` and
	/// `AXIS_VSCROLL` have it. It is 0 for the other actions.
	pub scroll_delta: Point<f32>,
}

impl PointerEvent {
	/// `action` of the pointer `pointer_id`, one of `pointers`, for a test to give
	/// [`TestApp::pointer_event`](super::TestApp::pointer_event). It is at time 0, with no button and
	/// no key down, unless the test sets its fields.
	#[cfg(feature = "test-support")]
	#[must_use]
	pub fn new(action: PointerAction, pointer_id: u32, pointers: Vec<Pointer>) -> Self {
		Self {
			action,
			time: Duration::ZERO,
			pointer_id,
			pointers,
			buttons: PointerButtons::default(),
			modifiers: Modifiers::default(),
			scroll_delta: Point::default(),
		}
	}

	/// The pointer that [`action`](Self::action) is of.
	///
	/// # Panics
	///
	/// Panics if the event has no pointer of that id, which a host always gives it.
	#[must_use]
	pub fn pointer(&self) -> &Pointer {
		self.pointers
			.iter()
			.find(|pointer| pointer.id == self.pointer_id)
			.expect("a host lists the pointer that an event is of")
	}
}

/// One pointer of a [`PointerEvent`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Pointer {
	/// What tells this pointer apart from the others that are down with it, from when it goes
	/// down until it comes up. Android reuses the ids of pointers that came up.
	pub id: u32,
	pub tool: PointerTool,
	/// Where the pointer is in the window.
	pub position: Point<Pixels>,
	/// How hard the pointer presses, usually from 0 to 1, or 1 for one that cannot tell.
	pub pressure: f32,
	/// How far a stylus leans from upright, in radians, or 0 for a pointer that cannot tell.
	pub tilt: f32,
	/// Which way a stylus leans, or a finger's touch is longest, in radians clockwise from up, from
	/// -π to π, or 0 for a pointer that cannot tell.
	pub orientation: f32,
	/// Where the pointer was between the event before this one and now, from the oldest sample to the
	/// newest. A screen can sense a finger or a stylus several times for each frame that it shows,
	/// and Android tells of a move or a hover once a frame, with those samples. It is empty if there
	/// were none, and for every other action.
	pub history: Vec<PointerSample>,
}

#[cfg(feature = "test-support")]
impl Pointer {
	/// A finger `id` at `position` in the window, which presses as hard as one that cannot tell and
	/// has no history, unless the test that makes it sets its fields.
	#[must_use]
	pub fn finger(id: u32, position: Point<Pixels>) -> Self {
		Self {
			id,
			tool: PointerTool::Finger,
			position,
			pressure: 1.,
			tilt: 0.,
			orientation: 0.,
			history: Vec::new(),
		}
	}
}

/// Where a [`Pointer`] was before its event, as the screen sensed it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PointerSample {
	/// When the screen sensed it, on the clock of [`PointerEvent::time`], or the time of the event
	/// before, if that is later.
	pub time: Duration,
	/// Where the pointer was in the window.
	pub position: Point<Pixels>,
	/// How hard it pressed, as [`Pointer::pressure`] is.
	pub pressure: f32,
	/// How far it leaned, as [`Pointer::tilt`] is.
	pub tilt: f32,
	/// Which way it leaned, as [`Pointer::orientation`] is.
	pub orientation: f32,
}

#[cfg(feature = "test-support")]
impl PointerSample {
	/// Where a [finger](Pointer::finger) was at `time`, for the history that a test gives it.
	#[must_use]
	pub fn new(time: Duration, position: Point<Pixels>) -> Self {
		Self {
			time,
			position,
			pressure: 1.,
			tilt: 0.,
			orientation: 0.,
		}
	}
}

/// The buttons of a mouse or a stylus that are down, as Android's `MotionEvent.getButtonState`
/// gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PointerButtons(pub(crate) u32);

const BUTTON_PRIMARY: u32 = 1;
const BUTTON_SECONDARY: u32 = 2;
const BUTTON_TERTIARY: u32 = 4;
const BUTTON_BACK: u32 = 8;
const BUTTON_FORWARD: u32 = 16;
const BUTTON_STYLUS_PRIMARY: u32 = 32;
const BUTTON_STYLUS_SECONDARY: u32 = 64;

impl PointerButtons {
	/// Whether `button` of a mouse is down. A finger presses none.
	#[must_use]
	pub fn is_pressed(self, button: MouseButton) -> bool {
		let bit = match button {
			MouseButton::Left => BUTTON_PRIMARY,
			MouseButton::Right => BUTTON_SECONDARY,
			MouseButton::Middle => BUTTON_TERTIARY,
			MouseButton::Navigate(NavigationDirection::Back) => BUTTON_BACK,
			MouseButton::Navigate(NavigationDirection::Forward) => BUTTON_FORWARD,
		};
		self.0 & bit != 0
	}

	/// Whether the button of a stylus nearer its tip is down.
	#[must_use]
	pub fn stylus_primary(self) -> bool {
		self.0 & BUTTON_STYLUS_PRIMARY != 0
	}

	/// Whether the button of a stylus farther from its tip is down.
	#[must_use]
	pub fn stylus_secondary(self) -> bool {
		self.0 & BUTTON_STYLUS_SECONDARY != 0
	}
}

/// How an [`on_pointer_event`](PointerEventElement::on_pointer_event) listener takes its pointers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PointerOptions {
	/// When the element takes a touch that comes down on it from the scroll containers, lists, drags
	/// and pinches around it. Of the listeners of one element, the one that claims it the earliest
	/// claims it for all.
	pub claim: PointerClaim,
}

/// When an element with [`PointerOptions`] claims a touch that comes down on it, so that it
/// follows every finger of it until the last lifts. A touch that comes down elsewhere is not its to
/// claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum PointerClaim {
	/// Never: what would take the touch without the listener does, and the listener is told that it
	/// was [cancelled](PointerAction::Cancel) then.
	#[default]
	Never,
	/// As the first finger comes down, from what is around the element, as Android's
	/// `requestDisallowInterceptTouchEvent` does, for a canvas that is drawn on.
	OnDown,
	/// Once the first finger has held still for a long press, for photos in a grid that a held
	/// finger selects. The element is told of a [`LongPress`](PointerAction::LongPress) then, and has
	/// the touch from everything else from there on, its own scrolling and clicks too. Before that
	/// the touch is as for [`Never`](Self::Never), and a finger that moves or a second one ends the
	/// hold. Which element a hold is of, and how it goes with the element's other gestures, is as
	/// [`Drag::after_long_press`](super::Drag::after_long_press) has it.
	AfterLongPress,
}

/// What this engine adds to [`InteractiveElement`]: every pointer over an element as Android has
/// it, which GPUI's mouse events, made of the first finger alone, do not tell of.
pub trait PointerEventElement: InteractiveElement {
	/// Bind the given callback to each pointer over this element: each finger of a touch that comes
	/// down on it, from when the first goes down until the last comes up or the touch is cancelled,
	/// wherever the fingers move, and a mouse or a stylus that hovers over it or scrolls its wheel
	/// there. It is told of each pointer's tool, pressure, tilt and orientation, the buttons that
	/// are down and how far the wheel turned.
	///
	/// A touch is told of to the innermost element under its first finger that has such a
	/// listener, and to none around it, as is a hover or a scroll to the one under the pointer,
	/// out to one that [occludes](InteractiveElement::occlude). Only the listeners of that element
	/// run, from the first added to the last, unless one calls [`App::stop_propagation`]. The
	/// element's mouse, click and gesture listeners, and the scroll containers, lists, drags and
	/// pinches around it, take the touch as they would without this one, unless `options`
	/// [claims](PointerClaim) it from them. A move of the pointers is told of as Android reports it,
	/// at most once a frame, with where each was since the last one in its
	/// [history](Pointer::history).
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{
	/// 	PointerAction, PointerClaim, PointerEvent, PointerEventElement, PointerOptions,
	/// };
	/// use gpui::prelude::*;
	/// use gpui::{Pixels, Point, Window, div};
	///
	/// struct Sketch {
	/// 	strokes: Vec<Vec<(Point<Pixels>, f32)>>,
	/// }
	///
	/// impl Render for Sketch {
	/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
	/// 		let options = PointerOptions {
	/// 			claim: PointerClaim::OnDown,
	/// 		};
	/// 		div().size_full().on_pointer_event(
	/// 			options,
	/// 			cx.listener(|sketch: &mut Self, event: &PointerEvent, _, cx| {
	/// 				let pointer = event.pointer();
	/// 				if event.action == PointerAction::Down {
	/// 					sketch.strokes.push(Vec::new());
	/// 				} else if event.action != PointerAction::Move {
	/// 					return;
	/// 				}
	/// 				if let Some(stroke) = sketch.strokes.last_mut() {
	/// 					let since = pointer.history.iter();
	/// 					stroke.extend(since.map(|sample| (sample.position, sample.pressure)));
	/// 					stroke.push((pointer.position, pointer.pressure));
	/// 				}
	/// 				cx.notify();
	/// 			}),
	/// 		)
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_pointer_event(
		mut self, options: PointerOptions,
		listener: impl Fn(&PointerEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.pointer
			.push((options, ElementListener::new(listener)));
		self
	}
}

impl<E: InteractiveElement> PointerEventElement for E {}
