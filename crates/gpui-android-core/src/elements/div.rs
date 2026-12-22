// `Interactivity`, `InteractiveElement`, `StatefulInteractiveElement`, `Stateful` and `ScrollHandle`
// are adapted from gpui 0.3.0, `src/elements/div.rs`. The rest is written for this engine.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::fmt::Debug;
use std::mem;
use std::rc::Rc;

use gpui_android_wire::{self as wire, RevealAt, Sides, ValueId};

use crate::android::{
	Accessibility, Animated, Drag, DrawingAround, DrivenValue, ElementBinding, FrameHandle,
	HostView, NamedValues, Pinch, ScrollHandleExt, Timing, follow_length,
};
use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::listeners::{ElementListener, Listeners};
use crate::node_props::{Focus, GroupFeedback, Press};
use crate::tab_order::TabPlace;
use crate::{
	Action, AnyElement, App, Bounds, ClickEvent, Element, ElementId, Entity, FocusHandle,
	KeyContext, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
	MouseUpEvent, Overflow, ParentElement, Pixels, Point, SharedString, StyleRefinement, Styled,
	Window, point, px,
};

/// Construct a new [`Div`] element.
#[must_use]
pub fn div() -> Div {
	Div {
		interactivity: Interactivity::default(),
		children: Vec::new(),
	}
}

/// A [`Div`] element, the all-in-one element for building complex UIs in GPUI.
///
/// It becomes a container view on the host.
#[derive(Debug)]
pub struct Div {
	interactivity: Interactivity,
	children: Vec<AnyElement>,
}

/// The interactivity state of an element: what identifies it between renders, its style, the
/// group it names, how it is pressed and hovered over, its event listeners, the handle that
/// tracks how far it is scrolled, where it settles as it scrolls, the handle that tracks whether
/// it has focus, its place in the
/// tab order, its key context, what it tells accessibility services, whether it is padded by the
/// safe area or avoids the keyboard, whether it occludes what is under it, whether it is the drag
/// handle of a list row, the least size of the
/// box it takes touches in, the shape it is cut to, what it draws around its content, the
/// transitions of its props, the style its entrance starts from, the style its exit goes to, the
/// props that follow driven values, its drag, its pinch, the driven value that the system's back
/// gesture moves, the handle that names its frame, and the props that take their lengths from other
/// frames.
#[derive(Debug, Default)]
pub struct Interactivity {
	pub(crate) element_id: Option<ElementId>,
	pub(crate) base_style: Option<Box<StyleRefinement>>,
	pub(crate) extras: Option<Box<InteractivityExtras>>,
}

/// Cold interactivity state boxed out of [`Interactivity`] so non-interactive elements stay small.
#[derive(Debug, Default)]
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is set by an element method of its own, and none excludes another"
)]
pub(crate) struct InteractivityExtras {
	pub(crate) group: Option<SharedString>,
	pub(crate) press: Press,
	pub(crate) hover_style: Option<Box<StyleRefinement>>,
	pub(crate) focus: Focus,
	pub(crate) listeners: Listeners,
	pub(crate) tracked_scroll_handle: Option<ScrollHandle>,
	pub(crate) scroll_anchor: Option<ScrollAnchor>,
	pub(crate) snap_offsets: Box<[f32]>,
	pub(crate) tracked_focus_handle: Option<FocusHandle>,
	/// Whether the element can be focused though it tracks no handle.
	pub(crate) focusable: bool,
	pub(crate) tab_place: TabPlace,
	pub(crate) key_context: Option<KeyContext>,
	pub(crate) accessibility: Option<Box<Accessibility>>,
	pub(crate) safe_area_padding: Sides,
	pub(crate) transitions: Vec<(Animated, Timing)>,
	pub(crate) entrance_style: Option<Box<StyleRefinement>>,
	pub(crate) exit_style: Option<Box<StyleRefinement>>,
	pub(crate) avoids_keyboard: bool,
	pub(crate) occludes: bool,
	pub(crate) drag_handle: bool,
	pub(crate) touch_target: Option<Pixels>,
	pub(crate) hit_slop: Option<wire::HitSlop>,
	pub(crate) clip_shape: Option<wire::OutlineBuf>,
	pub(crate) drawings: Vec<DrawingAround>,
	pub(crate) host_view: HostView,
	pub(crate) bindings: Vec<ElementBinding>,
	pub(crate) drag: Option<Drag>,
	pub(crate) pinch: Option<Box<Pinch>>,
	pub(crate) back_value: Option<Entity<DrivenValue>>,
	pub(crate) tracked_frame: Option<FrameHandle>,
	pub(crate) frame_lengths: Vec<wire::FrameLength>,
}

impl Interactivity {
	pub(crate) fn style_mut(&mut self) -> &mut StyleRefinement {
		self.base_style.get_or_insert_default()
	}

	pub(crate) fn extras_mut(&mut self) -> &mut InteractivityExtras {
		self.extras.get_or_insert_default()
	}

	pub(crate) fn listeners_mut(&mut self) -> &mut Listeners {
		&mut self.extras_mut().listeners
	}

	/// Adds what `other` was given to what this was, as if the methods that gave it were called on
	/// this element after those that set it up: `other`'s listeners, transitions and pressed values
	/// join this one's, its style refines this one's, and each of the rest that `other` sets, its
	/// flags that it raises and the props it binds or takes from frames among them, replaces this
	/// one's. Of what it tells accessibility services, what it tells replaces what this tells of
	/// the same and the rest stays.
	///
	/// A component that the app gives listeners, focus, a test tag, accessibility or bindings
	/// merges them onto the element it is clicked and read by accessibility services through, so
	/// that both are one node.
	pub fn merge(&mut self, other: Self) {
		use refineable::Refineable;

		let Self {
			element_id,
			base_style,
			extras,
		} = other;
		self.element_id = element_id.or(self.element_id.take());
		if let Some(style) = base_style {
			self.style_mut().refine(&style);
		}
		if let Some(extras) = extras {
			self.extras_mut().merge(*extras);
		}
	}
}

impl InteractivityExtras {
	fn merge(&mut self, other: Self) {
		let Self {
			group,
			press,
			hover_style,
			focus,
			listeners,
			tracked_scroll_handle,
			scroll_anchor,
			snap_offsets,
			tracked_focus_handle,
			focusable,
			tab_place,
			key_context,
			accessibility,
			safe_area_padding,
			transitions,
			entrance_style,
			exit_style,
			avoids_keyboard,
			occludes,
			drag_handle,
			touch_target,
			hit_slop,
			clip_shape,
			drawings,
			host_view,
			bindings,
			drag,
			pinch,
			back_value,
			tracked_frame,
			frame_lengths,
		} = other;
		self.group = group.or(self.group.take());
		self.press.merge(press);
		self.hover_style = hover_style.or(self.hover_style.take());
		self.focus.merge(focus);
		self.listeners.merge(listeners);
		self.tracked_scroll_handle = tracked_scroll_handle.or(self.tracked_scroll_handle.take());
		self.scroll_anchor = scroll_anchor.or(self.scroll_anchor.take());
		if !snap_offsets.is_empty() {
			self.snap_offsets = snap_offsets;
		}
		self.tracked_focus_handle = tracked_focus_handle.or(self.tracked_focus_handle.take());
		self.focusable |= focusable;
		self.tab_place = tab_place.or(self.tab_place);
		self.key_context = key_context.or(self.key_context.take());
		if let Some(accessibility) = accessibility {
			self.accessibility
				.get_or_insert_default()
				.merge(*accessibility);
		}
		if safe_area_padding != Sides::NONE {
			self.safe_area_padding = safe_area_padding;
		}
		self.transitions.extend(transitions);
		self.entrance_style = entrance_style.or(self.entrance_style.take());
		self.exit_style = exit_style.or(self.exit_style.take());
		self.avoids_keyboard |= avoids_keyboard;
		self.occludes |= occludes;
		self.drag_handle |= drag_handle;
		self.touch_target = touch_target.or(self.touch_target);
		self.hit_slop = hit_slop.or(self.hit_slop);
		self.clip_shape = clip_shape.or(self.clip_shape.take());
		self.drawings.extend(drawings);
		self.host_view.merge(host_view);
		for binding in bindings {
			binding.add_to(&mut self.bindings);
		}
		self.drag = drag.or(self.drag.take());
		self.pinch = pinch.or(self.pinch.take());
		self.back_value = back_value.or(self.back_value.take());
		self.tracked_frame = tracked_frame.or(self.tracked_frame);
		for length in frame_lengths {
			follow_length(&mut self.frame_lengths, length);
		}
	}
}

/// A trait for elements that want to use the standard GPUI event handlers that don't
/// require any state.
///
/// The mouse is the first finger of a touch. It presses [`MouseButton::Left`] when it goes down,
/// moves only while it is down, and releases the button when it lifts. A listener for another
/// button never runs. A mouse and a stylus do the same when they go down, and move while they hover
/// too, with no button pressed.
///
/// A mouse event over an element runs the listeners of the innermost element under the finger
/// that has any for the mouse, then those of each element around it. Those of one element run
/// from the last added to the first. A listener that calls [`App::stop_propagation`] is the last
/// to run.
pub trait InteractiveElement: Sized {
	/// Retrieve the interactivity state associated with this element.
	fn interactivity(&mut self) -> &mut Interactivity;

	/// Assign this element an ID, which keeps its view when it moves among its siblings.
	fn id(mut self, id: impl Into<ElementId>) -> Stateful<Self> {
		self.interactivity().element_id = Some(id.into());
		Stateful { element: self }
	}

	/// Assign this element to a group of elements that can be styled together.
	///
	/// The elements inside it show the style and the ripple that
	/// [`group_active`](StatefulInteractiveElement::group_active) and
	/// [`group_ripple`](crate::android::RippleElement::group_ripple) give them for its name while
	/// it is pressed, and the style that
	/// [`group_focus`](crate::android::GroupFocusElement::group_focus) gives them while its focus
	/// is visible, as those say. Android presses it as
	/// [`active`](StatefulInteractiveElement::active) says, and only if it is clickable.
	#[must_use]
	fn group(mut self, group: impl Into<SharedString>) -> Self {
		self.interactivity().extras_mut().group = Some(group.into());
		self
	}

	/// Track the focus state of the given focus handle on this element.
	///
	/// The element's view can take input focus: [`Window::focus`] moves focus to it, and with a
	/// keyboard in use Tab and the arrow keys reach it. The handle is focused while the view has
	/// focus.
	#[must_use]
	fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
		self.interactivity().extras_mut().tracked_focus_handle = Some(focus_handle.clone());
		self
	}

	/// Set whether this element is a tab stop.
	///
	/// [`Window::focus_next`] and [`Window::focus_prev`] move focus to an element that is one, if
	/// it tracks a handle or can be focused otherwise. An element that is not keeps its place in
	/// the order, from which they go on if it is focused.
	///
	/// With `false`, Tab and the arrow keys do not move focus to the element either. They do to an
	/// element that does not say, if Android can focus it.
	///
	/// What the element's handle says with [`FocusHandle::tab_stop`] goes before this.
	#[must_use]
	fn tab_stop(mut self, tab_stop: bool) -> Self {
		self.interactivity().extras_mut().tab_place.stop = Some(tab_stop);
		self
	}

	/// Set index of the tab stop order, and set this node as a tab stop.
	///
	/// The element can be focused, with a handle of its own if it tracks none. Tab,
	/// [`Window::focus_next`] and [`Window::focus_prev`] move focus from a lower index to a higher
	/// one, and among elements with the same index, which is 0 for one that has none, in the order
	/// they are shown. The index places the element among those of the nearest
	/// [`tab_group`](Self::tab_group) around it. What is in an overlay comes after what is beneath
	/// it, and the rows of a list come together, where the list does.
	///
	/// What the element's handle says with [`FocusHandle::tab_index`] goes before this.
	#[must_use]
	fn tab_index(mut self, index: isize) -> Self {
		let extras = self.interactivity().extras_mut();
		extras.focusable = true;
		extras.tab_place.set_index(index);
		extras.tab_place.stop = Some(true);
		self
	}

	/// Designate this div as a "tab group".
	///
	/// A tab group has its own location in the tab-index order, which its
	/// [`tab_index`](Self::tab_index) gives it, and the tab stops in it come together there, in the
	/// order of their indexes. This can be useful for swapping the order of tab stops within the
	/// group, without having to renumber all the tab stops in the whole application.
	#[must_use]
	fn tab_group(mut self) -> Self {
		self.interactivity().extras_mut().tab_place.group = true;
		self
	}

	/// Set the keymap context for this element. This will be used to determine
	/// which action to dispatch from the keymap.
	///
	/// The bindings of a [`KeyBinding`](crate::KeyBinding) that names a context apply while an element
	/// with that context, or one in it, has focus.
	#[must_use]
	fn key_context<C, E>(mut self, key_context: C) -> Self
	where
		C: TryInto<KeyContext, Error = E>,
		E: Debug,
	{
		match key_context.try_into() {
			Ok(key_context) => self.interactivity().extras_mut().key_context = Some(key_context),
			Err(error) => log::error!("{error:?}"),
		}
		self
	}

	/// Set the given styles to be applied when this element, specifically, is focused.
	/// Requires that the element is focusable. Elements can be made focusable using
	/// [`InteractiveElement::track_focus`].
	///
	/// They refine the element's own styles, those of [`in_focus`](Self::in_focus) included, while
	/// its handle [is focused](FocusHandle::is_focused), and the view the element is in is rendered
	/// again when focus moves. Any style can be given, as it can to the element itself. While a
	/// keyboard is in use Android still draws its own focus highlight over the element, unless it
	/// has [`focus_visible`](Self::focus_visible) styles.
	#[must_use]
	fn focus(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().focus.style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Set the given styles to be applied when this element is inside another element that is
	/// focused.
	/// Requires that the element is focusable. Elements can be made focusable using
	/// [`InteractiveElement::track_focus`].
	///
	/// They are applied as those of [`focus`](Self::focus) are, while the element is focused itself
	/// or an element around it that tracks a handle is.
	#[must_use]
	fn in_focus(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().focus.in_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Set the given styles to be applied when this element is focused via keyboard navigation.
	///
	/// They are shown while the element's view has focus out of touch mode, as after a keyboard
	/// moves focus to it. Android focuses the view of an element that tracks a handle, is
	/// clickable or scrolls, and of a text input; another element is sent without these styles.
	/// Android does not draw its own focus highlight over an element that has these styles. While
	/// the element is pressed, its active style is shown over them.
	///
	/// Of the given styles, those that [`active`](StatefulInteractiveElement::active) shows are
	/// shown.
	#[must_use]
	fn focus_visible(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().focus.visible_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Apply the given style to this element when the mouse hovers over it.
	///
	/// A mouse or a stylus that hovers over an element hovers over those around it too, out to an
	/// overlay or one that [occludes](Self::occlude). A finger does not hover, and nothing is hovered
	/// over while a button of the mouse or the stylus is down. These styles are shown over those of
	/// [`focus_visible`](Self::focus_visible), and those of
	/// [`active`](StatefulInteractiveElement::active) over these. An element that moves under a
	/// pointer that stays where it is is hovered over once the pointer moves.
	///
	/// Of the given styles, those that [`active`](StatefulInteractiveElement::active) shows are
	/// shown.
	#[must_use]
	fn hover(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().hover_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Bind the given callback to the mouse down event for the given mouse button.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to the view state from
	/// this callback.
	#[must_use]
	fn on_mouse_down(
		mut self, button: MouseButton,
		listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(move |event: &MouseDownEvent, window, cx| {
			if event.button == button {
				listener(event, window, cx);
			}
		});
		self.interactivity()
			.listeners_mut()
			.mouse_down
			.push(listener);
		self
	}

	/// Bind the given callback to the mouse up event for the given button, when the mouse is
	/// over this element.
	///
	/// A finger whose touch Android gives to something else, such as a list that starts to
	/// scroll, never comes up over an element: see [`on_mouse_up_out`](Self::on_mouse_up_out).
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_mouse_up(
		mut self, button: MouseButton,
		listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(move |event: &MouseUpEvent, window, cx| {
			if event.button == button {
				listener(event, window, cx);
			}
		});
		self.interactivity().listeners_mut().mouse_up.push(listener);
		self
	}

	/// Bind the given callback to the mouse down event, on any button, during the capture phase,
	/// when the mouse is outside of the bounds of this element.
	///
	/// The mouse is the first finger of a touch, so the callback runs as a finger comes down
	/// outside the element, whatever the touch turns out to be. What is drawn over the element does
	/// not make the mouse outside of it. Nothing runs while the window
	/// [has a prompt](Window::has_active_prompt).
	///
	/// The callbacks for a mouse down outside run before those for a mouse down over an element, in
	/// the order their elements are painted: those of an element before those of the elements in
	/// it and after it. One that stops the propagation is the last to run.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_mouse_down_out(
		mut self, listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.mouse_down_out
			.push(ElementListener::new(listener));
		self
	}

	/// Bind the given callback to the mouse up event, for the given button, when the mouse is
	/// outside of the bounds of this element.
	///
	/// This is also how an element learns that a touch was cancelled: when Android gives the
	/// touch to something else, the finger comes up outside of every element, where it last
	/// was.
	///
	/// The callbacks for a mouse up outside run before those for a mouse up over an element, in
	/// the order their elements are painted: those of an element before those of the elements in
	/// it and after it.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_mouse_up_out(
		mut self, button: MouseButton,
		listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(move |event: &MouseUpEvent, window, cx| {
			if event.button == button {
				listener(event, window, cx);
			}
		});
		self.interactivity()
			.listeners_mut()
			.mouse_up_out
			.push(listener);
		self
	}

	/// Bind the given callback to the mouse move event, while the mouse is over this element.
	///
	/// A move that the app is too busy to be told of in time is skipped for the latest one.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_mouse_move(
		mut self, listener: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(listener);
		self.interactivity()
			.listeners_mut()
			.mouse_move
			.push(listener);
		self
	}

	/// Capture the given action, before normal action dispatch can fire.
	///
	/// The listeners that capture run first, from the outermost element in to the one that has focus.
	/// The action goes on after each unless it calls [`App::stop_propagation`].
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn capture_action<A: Action>(
		mut self, listener: impl Fn(&A, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = (TypeId::of::<A>(), ElementListener::of_action(listener));
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.capture_action
			.push(listener);
		self
	}

	/// Bind the given callback to an action dispatch during the bubble phase.
	///
	/// An action is dispatched by a key that is bound to it, or by [`Window::dispatch_action`]. It
	/// reaches the element that has focus and then those around it, and goes no further than the
	/// first that listens to it, unless the callback calls [`App::propagate`]. With nothing focused it
	/// reaches only the window's outermost element.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_action<A: Action>(
		mut self, listener: impl Fn(&A, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = (TypeId::of::<A>(), ElementListener::of_action(listener));
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.action
			.push(listener);
		self
	}

	/// Bind the given callback to an action dispatch, based on a dynamic action parameter
	/// instead of a type parameter. Useful for component libraries that want to expose
	/// action bindings to their users.
	///
	/// The callback is given `action`, whichever action of its type is dispatched.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_boxed_action(
		mut self, action: &dyn Action,
		listener: impl Fn(&dyn Action, &mut Window, &mut App) + 'static,
	) -> Self {
		let of = action.as_any().type_id();
		let action = action.boxed_clone();
		let listener = ElementListener::new(move |_: &dyn Any, window, cx| {
			listener(&*action, window, cx);
		});
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.action
			.push((of, listener));
		self
	}

	/// Bind the given callback to key down events during the bubble phase.
	///
	/// A key of a hardware keyboard that no key binding takes reaches the element that has focus and
	/// then those around it, or only the window's outermost element if nothing has. Android does
	/// what it does with the key, such as type it, click or move focus, once every callback has run,
	/// unless one calls [`App::stop_propagation`]. While an element in the window has such a
	/// callback, every key waits for the app's thread.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_key_down(
		mut self, listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(listener);
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.down
			.push(listener);
		self
	}

	/// Bind the given callback to key down events during the capture phase, which goes from the
	/// window's outermost element in to the one that has focus, before that of
	/// [`on_key_down`](Self::on_key_down).
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn capture_key_down(
		mut self, listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(listener);
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.capture_down
			.push(listener);
		self
	}

	/// Bind the given callback to key up events during the bubble phase.
	///
	/// Stopping the event's propagation keeps it from the elements around this one. Android is told
	/// that a key came up if it was told that the key went down.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_key_up(
		mut self, listener: impl Fn(&KeyUpEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(listener);
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.up
			.push(listener);
		self
	}

	/// Bind the given callback to key up events during the capture phase, as
	/// [`capture_key_down`](Self::capture_key_down) does to key down events.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn capture_key_up(
		mut self, listener: impl Fn(&KeyUpEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		let listener = ElementListener::new(listener);
		self.interactivity()
			.listeners_mut()
			.keys_mut()
			.capture_up
			.push(listener);
		self
	}

	/// Block the mouse from the elements behind this one: those drawn under it and those around
	/// it.
	///
	/// The mouse over the element is over none of the elements around it, so their mouse
	/// listeners are not run for it, and a click in the element does not go out of it to theirs.
	/// The element takes every touch that starts on it, once what is in it has passed on the
	/// touch: no element drawn under it is pressed or clicked, and a drag that starts on it
	/// scrolls none of them. An element around it that scrolls still scrolls when a finger drags
	/// on it, as it does from any element in it. A hover over it, and a turn of the scroll wheel,
	/// reach neither the elements under it nor those around it.
	#[must_use]
	fn occlude(mut self) -> Self {
		self.interactivity().extras_mut().occludes = true;
		self
	}
}

/// A trait for elements that want to use the standard GPUI interactivity features
/// that require state.
pub trait StatefulInteractiveElement: InteractiveElement {
	/// Set this element to focusable.
	///
	/// It is focused by a handle of its own if it tracks none, as
	/// [`track_focus`](InteractiveElement::track_focus) says.
	#[must_use]
	fn focusable(mut self) -> Self {
		self.interactivity().extras_mut().focusable = true;
		self
	}

	/// Set the given styles to be applied when this element is active.
	///
	/// The element is active while Android has its view pressed: from when a finger goes down
	/// on it, a little later inside something that scrolls, until the finger lifts or leaves. A
	/// finger on an element inside this one that is itself clickable or has an active style
	/// presses that element and not this one.
	///
	/// Of the given styles only these are shown: the opacity, the translation, the scale, the
	/// rotation, the background, the border color, the corner radii, the width and the height, the
	/// padding, the margin and the gaps.
	#[must_use]
	fn active(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().press.active_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Set the given styles to be applied when this element's group is active.
	///
	/// The group is the nearest element around this one that [`group`](InteractiveElement::group)
	/// names `group_name`. It is active while Android has it pressed, as
	/// [`active`](Self::active) says, and Android shows that press on this element if the group is
	/// the nearest clickable element around it, inside the overlay it is in if it is in one. Where
	/// it is not, the element is sent without these styles, and a warning names the group if
	/// another click target presses the element.
	///
	/// An element given an active style, a ripple, a pressed value or click listeners of its own
	/// shows its own press and not its group's.
	///
	/// Of the given styles, those that [`active`](Self::active) shows are shown.
	#[must_use]
	fn group_active(
		mut self, group_name: impl Into<SharedString>,
		f: impl FnOnce(StyleRefinement) -> StyleRefinement,
	) -> Self {
		self.interactivity().extras_mut().press.group_active = Some(GroupFeedback {
			group: group_name.into(),
			shown: Box::new(f(StyleRefinement::default())),
		});
		self
	}

	/// Bind the given callback to click events of this element.
	///
	/// A click on an element inside this one runs that element's listeners first and then
	/// these, unless one of them calls [`App::stop_propagation`].
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_click(mut self, listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
		self.interactivity()
			.listeners_mut()
			.click
			.push(ElementListener::new(listener));
		self
	}

	/// Bind the given callback on the hover start and end events of this element. Note that the boolean
	/// passed to the callback is true when the hover starts and false when it ends.
	///
	/// The mouse hovers over the element as [`hover`](InteractiveElement::hover) says. The callback is
	/// not told of the end of a hover over an element that is removed.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_hover(mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
		self.interactivity()
			.listeners_mut()
			.hover
			.push(ElementListener::new(listener));
		self
	}

	/// Set the overflow x and y to scroll.
	///
	/// An element that scrolls both ways scrolls up and down only: see
	/// [`overflow_y_scroll`](Self::overflow_y_scroll).
	#[must_use]
	fn overflow_scroll(mut self) -> Self {
		let style = self.interactivity().style_mut();
		style.overflow.x = Some(Overflow::Scroll);
		style.overflow.y = Some(Overflow::Scroll);
		self
	}

	/// Set the overflow x to scroll.
	///
	/// The element becomes an Android view that scrolls sideways. Its children do not make it
	/// wider, and are scrolled by what they and its padding are wider than it.
	#[must_use]
	fn overflow_x_scroll(mut self) -> Self {
		self.interactivity().style_mut().overflow.x = Some(Overflow::Scroll);
		self
	}

	/// Set the overflow y to scroll.
	///
	/// The element becomes an Android view that scrolls up and down. Its children do not make it
	/// taller, and are scrolled by what they and its padding are taller than it. Android scrolls
	/// it, flings it and shows it stretched at its ends without the app taking part. An element
	/// that turns scrolling on or off gets a new view, and its children new views with it.
	#[must_use]
	fn overflow_y_scroll(mut self) -> Self {
		self.interactivity().style_mut().overflow.y = Some(Overflow::Scroll);
		self
	}

	/// Track the scroll state of this element with the given handle.
	///
	/// The window is rendered again when the host scrolls an element that a handle tracks.
	#[must_use]
	fn track_scroll(mut self, scroll_handle: &ScrollHandle) -> Self {
		self.interactivity().extras_mut().tracked_scroll_handle = Some(scroll_handle.clone());
		self
	}

	/// Track the scroll state of this element with the given scroll anchor.
	///
	/// [`ScrollAnchor::scroll_to`] then scrolls the element that the anchor's handle tracks to
	/// this one, which can be at any depth in it, though not in a list or an overlay in it.
	#[must_use]
	fn anchor_scroll(mut self, scroll_anchor: Option<ScrollAnchor>) -> Self {
		self.interactivity().extras_mut().scroll_anchor = scroll_anchor;
		self
	}
}

impl Styled for Div {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
	}
}

impl InteractiveElement for Div {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl ParentElement for Div {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.children.extend(elements);
	}
}

impl Div {
	/// This div as a box that the host draws in the place of the inline image of the text of its
	/// parent's first child whose run starts at `at`, in UTF-16 code units of the text.
	pub(crate) fn placed_inline(self, at: u32) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Div {
			interactivity: self.interactivity,
			children: self.children,
			inline_at: Some(at),
		}))
	}
}

impl Sealed for Div {}

impl Element for Div {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Div {
			interactivity: self.interactivity,
			children: self.children,
			inline_at: None,
		}))
	}
}

/// A wrapper around an element, produced after assigning an `ElementId`.
#[derive(Debug)]
pub struct Stateful<E> {
	pub(crate) element: E,
}

impl<E: Styled> Styled for Stateful<E> {
	fn style(&mut self) -> &mut StyleRefinement {
		self.element.style()
	}
}

impl<E: InteractiveElement> InteractiveElement for Stateful<E> {
	fn interactivity(&mut self) -> &mut Interactivity {
		self.element.interactivity()
	}
}

impl<E> StatefulInteractiveElement for Stateful<E>
where
	E: Element,
	Self: InteractiveElement,
{
}

impl<E: ParentElement> ParentElement for Stateful<E> {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.element.extend(elements);
	}
}

impl<E> Sealed for Stateful<E> {}

impl<E: Element> Element for Stateful<E> {
	fn into_any(self) -> AnyElement {
		self.element.into_any()
	}
}

/// Represents an element that can be scrolled *to* in its parent element.
/// Contrary to [`ScrollHandle::scroll_to_item`], an anchored element does not have to be an
/// immediate child of the parent.
#[derive(Clone, Debug)]
pub struct ScrollAnchor {
	handle: ScrollHandle,
	id: Rc<()>,
}

impl ScrollAnchor {
	/// Creates a [`ScrollAnchor`] associated with a given [`ScrollHandle`].
	#[must_use]
	pub fn for_handle(handle: ScrollHandle) -> Self {
		Self {
			handle,
			id: Rc::new(()),
		}
	}

	/// Request scroll to this item on the next frame.
	///
	/// The top left of the item ends up at the top left of the element that the handle tracks, or
	/// as near there as that element scrolls. If the item is not in that element then, nothing is
	/// scrolled.
	pub fn scroll_to(&self, _window: &mut Window, _cx: &mut App) {
		self.handle.0.borrow_mut().item = Some(ItemRequest {
			item: ScrollItem::Anchored(Rc::clone(&self.id)),
			x: RevealAt::Start,
			y: RevealAt::Start,
		});
	}

	/// Whether the anchor is the one that `id` stands for.
	pub(crate) fn is(&self, id: &Rc<()>) -> bool {
		Rc::ptr_eq(&self.id, id)
	}
}

#[derive(Debug, Default)]
struct ScrollHandleState {
	/// Where the element is scrolled to as far as the app knows: where the host last reported
	/// it, or where the app has set it since.
	offset: Point<Pixels>,
	/// The offset the app asked for that the host has not been sent.
	requested: Option<OffsetRequest>,
	/// What the app asked to scroll to, once the element is at the offset asked for, that the host
	/// has not been sent.
	item: Option<ItemRequest>,
	/// Where the host last laid out the element.
	layout: Rc<ScrollLayout>,
	/// Whether the app has asked the handle for something of `layout`.
	layout_read: bool,
	link: NamedValues,
}

/// How far apart two bounds can be that are at the same pixel of the screen, as each is rounded to
/// an `f32` on its own.
const ROUNDING: Pixels = px(0.01);

/// Where the host laid out an element that scrolls.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct ScrollLayout {
	/// The element's bounds in the window.
	pub(crate) bounds: Bounds<Pixels>,
	/// How far left and up of where they start the element's children go.
	pub(crate) max_offset: Point<Pixels>,
	/// The bounds in the window of each child while the element is at its start, or `None` for an
	/// overlay.
	pub(crate) children: Vec<Option<Bounds<Pixels>>>,
}

impl ScrollLayout {
	/// The first child whose bottom `is_reached`, or the last one if none is.
	fn child(&self, is_reached: impl Fn(Pixels) -> bool) -> usize {
		let reached = |child: &Option<Bounds<Pixels>>| {
			child.is_some_and(|bounds| is_reached(bounds.bottom()))
		};
		let found = self.children.iter().position(reached);
		found.unwrap_or_else(|| self.children.len().saturating_sub(1))
	}

	fn child_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
		self.children.get(ix).copied().flatten()
	}

	fn top_item(&self, offset: Point<Pixels>) -> usize {
		let top = self.bounds.top() - offset.y + ROUNDING;
		self.child(|bottom| bottom > top)
	}

	fn bottom_item(&self, offset: Point<Pixels>) -> usize {
		let end = self.bounds.bottom() - offset.y - ROUNDING;
		self.child(|bottom| bottom >= end)
	}
}

/// An offset that the app asked a [`ScrollHandle`] for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OffsetRequest {
	pub(crate) offset: Point<Pixels>,
	/// How the element scrolls there, or `None` for at once.
	pub(crate) timing: Option<Timing>,
}

impl ItemRequest {
	/// Whether an element with `children` children has what is asked for, or never will.
	fn is_in(&self, children: usize) -> bool {
		match self.item {
			ScrollItem::Child(ix) => ix < children,
			ScrollItem::Anchored(_) => true,
		}
	}
}

impl OffsetRequest {
	fn at_once(offset: Point<Pixels>) -> Self {
		Self {
			offset,
			timing: None,
		}
	}
}

/// Something in an element that the app asked a [`ScrollHandle`] to scroll the element to.
#[derive(Clone, Debug)]
pub(crate) struct ItemRequest {
	pub(crate) item: ScrollItem,
	/// Where it is to be from the left of the element to its right.
	pub(crate) x: RevealAt,
	/// Where it is to be from the top of the element to its bottom.
	pub(crate) y: RevealAt,
}

#[derive(Clone, Debug)]
pub(crate) enum ScrollItem {
	/// The child of the element at the index.
	Child(usize),
	/// The element in it that is given the anchor of the id.
	Anchored(Rc<()>),
}

/// A handle to the scrollable aspects of an element.
/// Used for accessing scroll state, like the current scroll offset,
/// and for mutating the scroll state, like scrolling to a specific child.
///
/// Android scrolls the element's view, and the handle follows it. What the handle asks for
/// reaches the view of the element that tracks it at the end of the turn, whether or not the
/// window is rendered, or when that element is first shown. What it is asked for while no
/// element tracks it waits for the next element that does, wherever that element's view was
/// scrolled to meanwhile.
///
/// A handle holds the offset of one element. An element that starts to track the handle,
/// whether another element tracked it before or this one did, is scrolled where the handle was
/// last asked to scroll, if that is still to be carried out, and otherwise to the handle's
/// offset. The app decides that from the scrolls of the view that it has heard of when it
/// renders: a view that is where the handle is, as far as the app has heard, is not moved, and
/// a scroll of it that the app hears of after that stands, as the handle follows it.
#[derive(Clone, Debug, Default)]
pub struct ScrollHandle(Rc<RefCell<ScrollHandleState>>);

impl ScrollHandle {
	/// Construct a new scroll handle.
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// Get the current scroll offset.
	///
	/// This is the offset the host last reported, or the one given to
	/// [`set_offset`](Self::set_offset) since, which the host may not reach: it stops at the ends
	/// of what the element scrolls, and then reports where it stopped.
	#[must_use]
	pub fn offset(&self) -> Point<Pixels> {
		self.0.borrow().offset
	}

	/// Get the maximum scroll offset.
	///
	/// [`offset`](Self::offset) goes from zero to this far below it, on each axis that the element
	/// scrolls along. On the other it is zero.
	///
	/// This and the rest of what the handle says of the layout is what the host last told. The host
	/// tells once it has laid out an element that tracks the handle, and again as it lays the
	/// element or its children out in another place or at another size, but not as the element moves
	/// with one that it is in that is scrolled. While an animation lays them out in every frame, it
	/// tells as that starts and once they are at rest. The view of the element is rendered again
	/// when that changes, if the handle has been asked for any of it. Until then all bounds are
	/// empty and the element has no children.
	#[must_use]
	pub fn max_offset(&self) -> Point<Pixels> {
		self.layout(|layout, _| layout.max_offset)
	}

	/// Get the top child that's scrolled into view.
	///
	/// This is the first child whose bottom is below the element's top, or the last child if none
	/// is.
	#[must_use]
	pub fn top_item(&self) -> usize {
		self.layout(ScrollLayout::top_item)
	}

	/// Get the bottom child that's scrolled into view.
	///
	/// This is the first child whose bottom is at the element's bottom or below it, or the last
	/// child if none is.
	#[must_use]
	pub fn bottom_item(&self) -> usize {
		self.layout(ScrollLayout::bottom_item)
	}

	/// Return the bounds into which this child is painted.
	///
	/// These are the element's bounds in the window. Their left is from the left of the window, or
	/// from its right in a right-to-left layout. They are where the element is laid out, without
	/// what a transform moves or scales. In an overlay with an
	/// [anchor](crate::android::Overlay::anchor), they are where the element is before the host
	/// moves the overlay to the anchor.
	#[must_use]
	pub fn bounds(&self) -> Bounds<Pixels> {
		self.layout(|layout, _| layout.bounds)
	}

	/// Get the bounds for a specific child.
	///
	/// These are in the window, as [`bounds`](Self::bounds) are, and where the child is while the
	/// element is at its start: add [`offset`](Self::offset) for where it is now. `None` for an
	/// overlay, and for a child that the element does not have or the host has yet to lay out.
	#[must_use]
	pub fn bounds_for_item(&self, ix: usize) -> Option<Bounds<Pixels>> {
		self.layout(|layout, _| layout.child_bounds(ix))
	}

	/// Get the logical scroll top, based on a child index and a pixel offset.
	///
	/// This is the [`top_item`](Self::top_item) and how far its top is below the element's, which
	/// is negative for a child that is cut off.
	#[must_use]
	pub fn logical_scroll_top(&self) -> (usize, Pixels) {
		self.layout(|layout, offset| {
			let ix = layout.top_item(offset);
			let child = layout.child_bounds(ix);
			let below = child.map_or(Pixels::ZERO, |child| {
				child.top() + offset.y - layout.bounds.top()
			});
			(ix, below)
		})
	}

	/// Get the logical scroll bottom, based on a child index and a pixel offset.
	///
	/// This is the [`bottom_item`](Self::bottom_item) and how far its bottom is below the
	/// element's.
	#[must_use]
	pub fn logical_scroll_bottom(&self) -> (usize, Pixels) {
		self.layout(|layout, offset| {
			let ix = layout.bottom_item(offset);
			let child = layout.child_bounds(ix);
			let below = child.map_or(Pixels::ZERO, |child| {
				child.bottom() + offset.y - layout.bounds.bottom()
			});
			(ix, below)
		})
	}

	/// Get the count of children for scrollable item.
	#[must_use]
	pub fn children_count(&self) -> usize {
		self.layout(|layout, _| layout.children.len())
	}

	fn layout<T>(&self, read: impl FnOnce(&ScrollLayout, Point<Pixels>) -> T) -> T {
		let mut state = self.0.borrow_mut();
		state.layout_read = true;
		read(&state.layout, state.offset)
	}

	/// Update the element's active item for scrolling to once it is laid out.
	///
	/// The element is scrolled by the least that brings the child `ix` all into sight, or its
	/// start if it is larger than the element. [`offset`](Self::offset) changes when the host
	/// reports that it has. A child that the element does not have yet is scrolled to once it has
	/// it, and one that this turn adds is scrolled to as it is first shown. Of this and
	/// [`scroll_to_bottom`](Self::scroll_to_bottom), the one called last counts. A new Activity
	/// that takes the place of one that has yet to scroll there starts the element where it was.
	pub fn scroll_to_item(&self, ix: usize) {
		self.scroll_to_child(ix, RevealAt::Nearest);
	}

	/// Update the element's active item for scrolling to once it is laid out.
	/// This scrolls the minimal amount to ensure that the child is the first visible element.
	///
	/// It is as [`scroll_to_item`](Self::scroll_to_item), but with the top of the child at the top
	/// of the element, or as near there as the element scrolls.
	pub fn scroll_to_top_of_item(&self, ix: usize) {
		self.scroll_to_child(ix, RevealAt::Start);
	}

	fn scroll_to_child(&self, ix: usize, y: RevealAt) {
		self.0.borrow_mut().item = Some(ItemRequest {
			item: ScrollItem::Child(ix),
			x: RevealAt::Nearest,
			y,
		});
	}

	/// Scrolls to the bottom.
	///
	/// [`offset`](Self::offset) changes when the host reports that it has.
	pub fn scroll_to_bottom(&self) {
		let mut state = self.0.borrow_mut();
		state.item = None;
		state.requested = Some(OffsetRequest::at_once(point(
			state.offset.x,
			px(f32::NEG_INFINITY),
		)));
	}

	/// Set the offset explicitly. The offset is the distance from the top left of the
	/// parent container to the top left of the first child.
	/// As you scroll further down the offset becomes more negative.
	pub fn set_offset(&self, position: Point<Pixels>) {
		let mut state = self.0.borrow_mut();
		state.offset = position;
		state.requested = Some(OffsetRequest::at_once(position));
	}

	/// Whether the two handles are of the same element.
	pub(crate) fn is(&self, other: &Self) -> bool {
		Rc::ptr_eq(&self.0, &other.0)
	}

	/// Asks for the handle's offset if a view that is scrolled to `shown` is not there, which is
	/// how a view that the handle starts to track is brought to where the handle is.
	pub(crate) fn track(&self, shown: Point<Pixels>) {
		let ScrollHandleState {
			offset, requested, ..
		} = &mut *self.0.borrow_mut();
		if *offset != shown {
			requested.get_or_insert(OffsetRequest::at_once(*offset));
		}
	}

	/// Whether the handle was asked for a scroll that the host has not been sent, of an element
	/// with `children` children.
	pub(crate) fn has_request(&self, children: usize) -> bool {
		let state = self.0.borrow();
		let item = state.item.as_ref();
		state.requested.is_some() || item.is_some_and(|request| request.is_in(children))
	}

	/// Takes the offset the app asked for, to send it to the host.
	pub(crate) fn take_request(&self) -> Option<OffsetRequest> {
		self.0.borrow_mut().requested.take()
	}

	/// Takes what the app asked to scroll to in an element with `children` children, to send it to
	/// the host. A child that the element does not have yet stays asked for.
	pub(crate) fn take_item_request(&self, children: usize) -> Option<ItemRequest> {
		let mut state = self.0.borrow_mut();
		state.item.take_if(|request| request.is_in(children))
	}

	/// Records where the host says the element is scrolled to, and returns whether that is
	/// another offset than the handle had.
	pub(crate) fn observe(&self, offset: Point<Pixels>) -> bool {
		mem::replace(&mut self.0.borrow_mut().offset, offset) != offset
	}

	/// Records where the host says the element and its children are laid out, and returns whether
	/// that changes something that the app has asked for.
	pub(crate) fn lay_out(&self, layout: Rc<ScrollLayout>) -> bool {
		let mut state = self.0.borrow_mut();
		let changed = state.layout != layout;
		state.layout = layout;
		changed && state.layout_read
	}

	/// Has the scrolls of an element that tracks the handle move `value`, whose id is `id`.
	pub(crate) fn link(&self, value: Entity<DrivenValue>, id: ValueId) {
		self.0.borrow_mut().link.push(value, id);
	}

	/// The values that the scrolls of an element that tracks the handle move.
	pub(crate) fn scroll_link(&self) -> NamedValues {
		self.0.borrow().link.clone()
	}

	/// Whether the handle has a value to move that `named`, the link of a node that tracks the
	/// handle, does not name.
	pub(crate) fn has_unnamed_values(&self, named: Option<&NamedValues>) -> bool {
		let state = self.0.borrow();
		named.map_or(!state.link.values().is_empty(), |named| {
			state.link != *named
		})
	}
}

impl Sealed for ScrollHandle {}

impl ScrollHandleExt for ScrollHandle {
	fn animate_to(&self, offset: Point<Pixels>, timing: Timing) {
		let mut state = self.0.borrow_mut();
		state.item = None;
		state.requested = Some(OffsetRequest {
			offset,
			timing: Some(timing),
		});
	}
}
