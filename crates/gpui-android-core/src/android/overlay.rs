use gpui_android_wire::{AnchorAlign, AnchorSide};

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::listeners::ElementListener;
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
	pub(crate) modal: bool,
	pub(crate) anchor: Option<Anchor>,
	pub(crate) edge_margin: Size<Pixels>,
}

/// Where an anchored overlay's children are placed against the element it is declared in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Anchor {
	pub(crate) side: AnchorSide,
	pub(crate) align: AnchorAlign,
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
/// [`on_click_outside`](Overlay::on_click_outside) listeners. On an overlay that is not
/// [`modal`](Overlay::modal), they run as it goes down, and it goes on to what is beneath. A modal
/// overlay takes it, and they run when it ends. A scrim that closes a dialog is either the
/// overlay's own background, with a listener for a click outside, or a child with a click listener
/// of its own.
///
/// [`safe_area_padding`]: super::SafeAreaElement::safe_area_padding
/// [`avoid_keyboard`]: super::KeyboardAvoidingElement::avoid_keyboard
///
/// # Examples
///
/// ```
/// use gpui::android::overlay;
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
/// 					.modal()
/// 					.flex()
/// 					.items_center()
/// 					.justify_center()
/// 					.bg(rgba(0x0000_0080))
/// 					.on_click_outside(close)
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
		modal: false,
		anchor: None,
		edge_margin: Size::default(),
	}
}

impl Overlay {
	/// Have the overlay take all input while it is shown.
	///
	/// When it is shown, the overlay takes input focus from the element that has it, and the
	/// on-screen keyboard goes. App code focuses an element inside it with that element's
	/// [`FocusHandle`](crate::FocusHandle), in the same turn that shows the overlay or later. When
	/// the overlay goes, or stops being modal, while it or an element inside it has focus, focus
	/// returns to the element that had it when the overlay was shown, if that element tracks the
	/// same handle then, and nothing has focus otherwise. While another modal overlay, mounted after
	/// it, stays shown, the overlay gives no focus back, and an element inside it that has focus and
	/// goes with it is like any focused element that is removed: its handle keeps the app's focus
	/// until the host says that nothing has it.
	///
	/// What is beneath the overlay takes no touch, no key and no focus, and accessibility services
	/// do not see it. Back goes to the element in the overlay that was given a back listener last,
	/// if one in the topmost modal overlay has one.
	#[must_use]
	pub fn modal(mut self) -> Self {
		self.modal = true;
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
	#[must_use]
	pub fn anchor(mut self, side: AnchorSide, align: AnchorAlign) -> Self {
		self.anchor = Some(Anchor { side, align });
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

	/// Bind the given callback to a touch outside the overlay. On a [`modal`](Self::modal)
	/// overlay, that is a touch that starts and ends on none of its children, and the callback is
	/// called as it ends. On one that is not modal, it is a touch that goes down on none of its
	/// children, or where an overlay above takes it, and the callback is called as it goes down,
	/// while the touch goes on to what it is on.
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
