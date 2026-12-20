use std::rc::Rc;

use gpui_android_wire::{AnchorAlign, AnchorSide};

use super::BackEvent;
use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::listeners::{ElementListener, Listeners};
use crate::{
	AnyElement, App, ClickEvent, Element, InteractiveElement, Interactivity, ParentElement, Pixels,
	Size, StyleRefinement, Styled, Window,
};

/// An element whose children the host shows in a layer above the window's content, such as a
/// dialog, a menu or a snackbar. See [`overlay`].
#[derive(Debug)]
pub struct Overlay {
	pub(crate) interactivity: Interactivity,
	pub(crate) children: Vec<AnyElement>,
	pub(crate) behavior: OverlayBehavior,
	pub(crate) dismiss: Option<ElementListener<DismissEvent>>,
	pub(crate) anchor: Option<Anchor>,
	pub(crate) anchor_offset: AnchorOffset,
	pub(crate) edge_margin: Size<Pixels>,
	pub(crate) z_index: i32,
}

/// How an [`overlay`] treats what is beneath it and input focus while it is shown, and which of
/// the user's ways to dismiss it call its [`on_dismiss`](Overlay::on_dismiss) listener. Each
/// behavior is off unless it is turned on, as in [`NONE`](Self::NONE), and
/// [`MODAL`](Self::MODAL) has the two that [`Overlay::modal`] gives.
///
/// An overlay is as large as the host's view, so its own background is the scrim that dims what
/// is beneath it.
///
/// # Examples
///
/// ```
/// use gpui::android::OverlayBehavior;
///
/// // A dialog that a touch outside it or back dismisses.
/// const DIALOG: OverlayBehavior = OverlayBehavior::MODAL
/// 	.dismiss_on_outside(true)
/// 	.dismiss_on_back(true);
/// // A menu that leaves what is beneath it to the user, and that a touch outside it closes.
/// const MENU: OverlayBehavior = OverlayBehavior::NONE
/// 	.trap_focus(true)
/// 	.dismiss_on_outside(true);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is a behavior of its own that an app turns on or off, as Compose's \
	          PopupProperties has them"
)]
pub struct OverlayBehavior {
	pub(crate) blocks_underneath: bool,
	pub(crate) traps_focus: bool,
	dismisses_on_outside: bool,
	dismisses_on_back: bool,
}

impl OverlayBehavior {
	/// The behavior that [`Overlay::modal`] gives: the overlay
	/// [blocks what is beneath it](Self::block_underneath) and
	/// [traps focus](Self::trap_focus).
	pub const MODAL: Self = Self::NONE.block_underneath(true).trap_focus(true);
	/// The behavior of an overlay that is given none: what is beneath it takes the input that its
	/// children do not, it takes no focus, and nothing that the user does dismisses it.
	pub const NONE: Self = Self {
		blocks_underneath: false,
		traps_focus: false,
		dismisses_on_outside: false,
		dismisses_on_back: false,
	};

	/// Have the overlay take every touch, mouse and hover event, whether or not one of its children
	/// does, and keep back and accessibility services from what is beneath it, if `blocks`.
	///
	/// A touch on none of the overlay's children is outside it: its
	/// [`on_click_outside`](Overlay::on_click_outside) listeners run as it ends, and it goes to
	/// nothing beneath. Back goes to the element in the overlay that was given a back listener
	/// last, if one in the topmost overlay that blocks what is beneath it has one, or in an overlay
	/// above that one.
	///
	/// An overlay that does not block what is beneath it takes a touch only where one of its
	/// children is drawn: its [`on_click_outside`](Overlay::on_click_outside) listeners run as any
	/// other touch goes down, and the touch goes on to what it is on.
	#[must_use]
	pub const fn block_underneath(mut self, blocks: bool) -> Self {
		self.blocks_underneath = blocks;
		self
	}

	/// Have the overlay take input focus while it is shown, and keep the keys that move focus
	/// inside it, if `traps`.
	///
	/// When it is shown, the overlay takes input focus from the element that has it, and the
	/// on-screen keyboard goes. App code focuses an element inside it with that element's
	/// [`FocusHandle`](crate::FocusHandle), in the same turn that shows the overlay or later. When
	/// the overlay goes, or stops trapping focus, while it or an element inside it has focus, focus
	/// returns to the element that had it when the overlay was shown, if that element tracks the
	/// same handle then, and nothing has focus otherwise. While another overlay that traps focus,
	/// mounted after it, stays shown, the overlay gives no focus back, and an element inside it
	/// that has focus and goes with it is like any focused element that is removed: its handle
	/// keeps the app's focus until the host says that nothing has it.
	///
	/// Tab and the arrow keys move focus only among the elements in the topmost overlay that traps
	/// focus and in the overlays above it. A touch still focuses what it is on: an overlay that
	/// does not also [block what is beneath it](Self::block_underneath) lets a tap on a text input
	/// beneath it take focus, which the overlay then does not give back as it goes.
	#[must_use]
	pub const fn trap_focus(mut self, traps: bool) -> Self {
		self.traps_focus = traps;
		self
	}

	/// Have a touch outside the overlay, as its [`on_click_outside`](Overlay::on_click_outside)
	/// listeners are called for, call its [`on_dismiss`](Overlay::on_dismiss) listener with
	/// [`DismissEvent::ClickOutside`], if `dismisses`. Its other
	/// [`on_click_outside`](Overlay::on_click_outside) listeners run before it, and one that
	/// stops propagation keeps it from being called.
	#[must_use]
	pub const fn dismiss_on_outside(mut self, dismisses: bool) -> Self {
		self.dismisses_on_outside = dismisses;
		self
	}

	/// Have the system's back call the overlay's [`on_dismiss`](Overlay::on_dismiss) listener
	/// with [`DismissEvent::Back`], if `dismisses`. While it has that listener, the overlay takes
	/// back, as an element with an [`on_back`](super::BackHandlingElement::on_back) listener
	/// does. Its other back listeners run before it, and one that stops propagation keeps it from
	/// being called.
	#[must_use]
	pub const fn dismiss_on_back(mut self, dismisses: bool) -> Self {
		self.dismisses_on_back = dismisses;
		self
	}

	/// Adds to `listeners` those that call `dismiss` for each way to dismiss the overlay that the
	/// behavior turns on.
	pub(crate) fn listen_for_dismissal(
		self, dismiss: ElementListener<DismissEvent>, listeners: &mut Listeners,
	) {
		let dismiss = Rc::new(dismiss);
		if self.dismisses_on_outside {
			let dismiss = Rc::clone(&dismiss);
			listeners.click_outside.push(ElementListener::new(
				move |_: &ClickEvent, window, cx| {
					dismiss.call(&DismissEvent::ClickOutside, window, cx);
				},
			));
		}
		if self.dismisses_on_back {
			listeners
				.back
				.push(ElementListener::new(move |_: &BackEvent, window, cx| {
					dismiss.call(&DismissEvent::Back, window, cx);
				}));
		}
	}
}

/// What an overlay's [`on_dismiss`](Overlay::on_dismiss) listener is told: how the user asked
/// to dismiss it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DismissEvent {
	/// A touch outside the overlay, while its behavior has it
	/// [dismiss on one](OverlayBehavior::dismiss_on_outside).
	ClickOutside,
	/// The system's back, while the overlay's behavior has it
	/// [dismiss on back](OverlayBehavior::dismiss_on_back).
	Back,
}

/// Where an anchored overlay's children are placed against the element it is declared in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Anchor {
	pub(crate) side: AnchorSide,
	pub(crate) align: AnchorAlign,
}

/// How far an anchored overlay's children are moved from where they are placed against the
/// element it is declared in, as [`Overlay::anchor_offset`] says.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct AnchorOffset {
	pub(crate) along: Pixels,
	pub(crate) away: Pixels,
}

/// Creates an overlay: an element placed in the tree like any other child, whose children are
/// shown in a layer above the window's content.
///
/// An overlay lives and dies with the place it is declared in, and inherits the text style from
/// there. It is shown while the element it is declared in is: not while that element is hidden or
/// in a hidden one, nor while it is in a row of a list that the list does not show. The window's
/// overlays are shown in the order they were mounted, the one mounted last on top.
///
/// An overlay is laid out on its own, as large as the host's view whatever its style says, and its
/// style lays its children out in that space: [`safe_area_padding`] and [`avoid_keyboard`] pad it
/// as they pad the root. The overlay is drawn there with its background, and its children over it.
///
/// A click inside an overlay does not bubble out of it. A touch on one of its children, where the
/// child is drawn, is the overlay's, and goes to nothing outside it even if nothing inside takes
/// it. A touch on none of its children is outside it, and runs its
/// [`on_click_outside`](Overlay::on_click_outside) listeners. On an overlay that does not
/// [block what is beneath it](OverlayBehavior::block_underneath), they run as it goes down, and it
/// goes on to what is beneath. One that blocks it takes it, and they run when it ends. A scrim
/// that closes a dialog is either the overlay's own background, with a behavior that
/// [dismisses it on a touch outside](OverlayBehavior::dismiss_on_outside), or a child with a
/// click listener of its own.
///
/// [`safe_area_padding`]: super::SafeAreaElement::safe_area_padding
/// [`avoid_keyboard`]: super::KeyboardAvoidingElement::avoid_keyboard
///
/// # Examples
///
/// ```
/// use gpui::android::{OverlayBehavior, overlay};
/// use gpui::prelude::*;
/// use gpui::{Window, div, px, rgb, rgba};
///
/// struct Page {
/// 	confirming: bool,
/// }
///
/// impl Render for Page {
/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// 		let close = cx.listener(|page: &mut Self, _, _, cx| {
/// 			page.confirming = false;
/// 			cx.notify();
/// 		});
/// 		div().child("Page").when(self.confirming, |page| {
/// 			page.child(
/// 				overlay()
/// 					.behavior(OverlayBehavior::MODAL.dismiss_on_outside(true))
/// 					.on_dismiss(close)
/// 					.flex()
/// 					.items_center()
/// 					.justify_center()
/// 					.bg(rgba(0x0000_0080))
/// 					.child(div().w(px(280.)).bg(rgb(0xffffff)).child("Delete it?")),
/// 			)
/// 		})
/// 	}
/// }
/// ```
#[must_use]
pub fn overlay() -> Overlay {
	Overlay {
		interactivity: Interactivity::default(),
		children: Vec::new(),
		behavior: OverlayBehavior::NONE,
		dismiss: None,
		anchor: None,
		anchor_offset: AnchorOffset::default(),
		edge_margin: Size::default(),
		z_index: 0,
	}
}

impl Overlay {
	/// Have the overlay take all input while it is shown: it
	/// [blocks what is beneath it](OverlayBehavior::block_underneath) and
	/// [traps focus](OverlayBehavior::trap_focus), as [`OverlayBehavior::MODAL`] has it. This
	/// replaces the overlay's [behavior](Self::behavior).
	#[must_use]
	pub fn modal(self) -> Self {
		self.behavior(OverlayBehavior::MODAL)
	}

	/// Have the overlay behave as `behavior` says while it is shown. This replaces the behavior
	/// that the overlay was given before, which is [`OverlayBehavior::NONE`] unless it was given
	/// one.
	#[must_use]
	pub fn behavior(mut self, behavior: OverlayBehavior) -> Self {
		self.behavior = behavior;
		self
	}

	/// Call `listener` when the user asks to dismiss the overlay in a way that its
	/// [behavior](Self::behavior) turns on: with a [touch outside it](OverlayBehavior::dismiss_on_outside)
	/// or [back](OverlayBehavior::dismiss_on_back). The overlay stays until the app stops
	/// rendering it. A later listener replaces this one.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	pub fn on_dismiss(
		mut self, listener: impl Fn(&DismissEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.dismiss = Some(ElementListener::new(listener));
		self
	}

	/// Place the overlay's children against `side` of the element the overlay is declared in,
	/// lined up with that element by `align`, where they fit.
	///
	/// The children are laid out in the overlay as for one that is not anchored, and then moved
	/// together until the box around them is against the element where the element is drawn,
	/// through what scrolls it and how it is moved, scaled and turned. They follow the element on
	/// any frame that it moves in.
	///
	/// The box is kept inside the window's safe area, above the on-screen keyboard, and inside that
	/// by the [`edge_margin`](Self::edge_margin), as Compose places a menu. Where it does not fit
	/// against `side`, it goes against the opposite side, then, for the top and bottom, centered on
	/// the element's top edge, then against the edge of the area nearer the element. Where it does
	/// not fit lined up by its start or its end, it is lined up by the other, then against the
	/// nearer edge, and where it does not fit centered, against the nearer edge. Where it fits
	/// nowhere, it is moved the least way inside the margins, or centered in the area if it is too
	/// big for them.
	///
	/// The overlay and its children are scaled and turned about the point of the box that faces the
	/// element: along each axis, the box's edge nearer the element, or the middle of where the two
	/// overlap. So a menu that scales as it enters or exits grows out of, or shrinks into, what
	/// opened it.
	///
	/// A child can be as wide as the element, as Compose's `ExposedDropdownMenuBox` makes a menu
	/// as wide as its field: the element [tracks](super::FrameElement::track_frame) a
	/// [`FrameHandle`](super::FrameHandle), and the child takes the handle's
	/// [width](super::FrameHandle::width) with [`w_frame`](super::FrameElement::w_frame). The
	/// overlay itself is as large as the host's view whatever its style says.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{AnchorAlign, AnchorSide, FrameElement, FrameHandle, overlay};
	/// use gpui::prelude::*;
	/// use gpui::{Div, div, px};
	///
	/// // A field with a menu under it, 4 pixels down and as wide as the field.
	/// fn field_with_menu(field: FrameHandle) -> Div {
	/// 	div().track_frame(&field).child("Fruit").child(
	/// 		overlay()
	/// 			.anchor(AnchorSide::Bottom, AnchorAlign::Start)
	/// 			.anchor_offset(px(0.), px(4.))
	/// 			.child(div().w_frame(field.width()).child("Apple")),
	/// 	)
	/// }
	/// ```
	#[must_use]
	pub fn anchor(mut self, side: AnchorSide, align: AnchorAlign) -> Self {
		self.anchor = Some(Anchor { side, align });
		self
	}

	/// Move an [`anchor`](Self::anchor)ed overlay's children `along` the side of the element that
	/// they are placed against, and `away` from the element, as a menu is moved off what opened
	/// it. Both are 0 unless this sets them.
	///
	/// `along` moves the children toward the end of the side: right in a left-to-right layout
	/// and left in a right-to-left one, against the top or the bottom, and down against the left
	/// or the right. It moves them however they are lined up with the element, as Compose's
	/// `DropdownMenu` moves a menu by its `offset`. `away` moves them away from the side they are
	/// against, which is the other side where they fit only there, and a negative `away` moves
	/// them over the element. Neither moves children that fit only against an edge of the area,
	/// or centered on the element's top edge.
	///
	/// The children are kept inside the area and its [`edge_margin`](Self::edge_margin) as they
	/// are moved: where they no longer fit, they are placed as where they did not fit before.
	#[must_use]
	pub fn anchor_offset(mut self, along: Pixels, away: Pixels) -> Self {
		self.anchor_offset = AnchorOffset { along, away };
		self
	}

	/// Keep an [`anchor`](Self::anchor)ed overlay's children `x` inside the left and right edges
	/// of the area they are placed in, and `y` inside its top and bottom edges. Both are 0 unless
	/// this sets them.
	#[must_use]
	pub fn edge_margin(mut self, x: Pixels, y: Pixels) -> Self {
		self.edge_margin = Size {
			width: x,
			height: y,
		};
		self
	}

	/// Stack the overlay at `z_index` among the window's overlays, as Compose's `Modifier.zIndex`
	/// stacks siblings: above every overlay with a lower one and below every overlay with a
	/// higher one. Of overlays with the same z-index, which is 0 unless this sets it, the one
	/// mounted later is above. Every overlay is above the window's content.
	///
	/// The overlay is drawn, takes touches and back, and is seen by accessibility services as
	/// stacked so: an overlay above one that
	/// [blocks what is beneath it](OverlayBehavior::block_underneath) is not blocked by it, and
	/// the topmost overlay that [traps focus](OverlayBehavior::trap_focus) is the one with the
	/// highest z-index. An overlay that traps focus and is shown beneath another that does takes
	/// no focus: it has focus once those above it go. When a change of z-index makes another
	/// overlay that traps focus the topmost, focus goes back to what had it in that one.
	#[must_use]
	pub fn z_index(mut self, z_index: i32) -> Self {
		self.z_index = z_index;
		self
	}

	/// Bind the given callback to a touch outside the overlay. On an overlay that
	/// [blocks what is beneath it](OverlayBehavior::block_underneath), that is a touch that starts
	/// and ends on none of its children, and the callback is called as it ends. On one that does
	/// not, it is a touch that goes down on none of its children, or where an overlay above takes
	/// it, and the callback is called as it goes down, while the touch goes on to what it is on.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	pub fn on_click_outside(
		mut self, listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity
			.listeners_mut()
			.click_outside
			.push(ElementListener::new(listener));
		self
	}
}

impl ParentElement for Overlay {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Styled for Overlay {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl InteractiveElement for Overlay {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for Overlay {}

impl Element for Overlay {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Overlay(Box::new(self))))
	}
}
