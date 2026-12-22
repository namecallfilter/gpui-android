use std::any::{Any, TypeId};
use std::fmt::{self, Debug, Formatter};

use gpui_android_wire::{PointerEvents, RawPointer};

use crate::android::{
	BackEvent, ChosenAction, CustomAction, DismissAction, DoubleTapEvent, ImageLoadEvent,
	ListScrollState, LongPressEvent, PointerClaim, PointerEvent, PointerOptions, RangeAction,
	ReceivedContent, RefreshEvent, ReorderEvent, ReportedMetrics, SelectionLayout,
};
use crate::{
	Action, App, Bounds, ClickEvent, KeyDownEvent, KeyUpEvent, MouseDownEvent, MouseMoveEvent,
	MouseUpEvent, Pixels, Window,
};

/// A callback that an element was given for its events of type `E`.
pub(crate) struct ElementListener<E: ?Sized>(Box<ListenerFn<E>>);

pub(crate) type ListenerFn<E> = dyn Fn(&E, &mut Window, &mut App);

impl<E: ?Sized> ElementListener<E> {
	pub(crate) fn new(listener: impl Fn(&E, &mut Window, &mut App) + 'static) -> Self {
		Self(Box::new(listener))
	}

	pub(crate) fn call(&self, event: &E, window: &mut Window, cx: &mut App) {
		(self.0)(event, window, cx);
	}
}

impl ElementListener<dyn Any> {
	/// A callback for the actions of type `A`, which is called with no other.
	pub(crate) fn of_action<A: Action>(
		listener: impl Fn(&A, &mut Window, &mut App) + 'static,
	) -> Self {
		Self::new(move |action: &dyn Any, window, cx| {
			let action = action
				.downcast_ref()
				.expect("a listener is kept with the type of its action");
			listener(action, window, cx);
		})
	}
}

impl<E: ?Sized> Debug for ElementListener<E> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("ElementListener").finish_non_exhaustive()
	}
}

/// The listeners of one element for the keys and the actions that reach it while it, or an element in
/// it, has focus. Those that capture run before those of the elements in it.
#[derive(Debug, Default)]
pub(crate) struct KeyListeners {
	pub(crate) down: Vec<ElementListener<KeyDownEvent>>,
	pub(crate) capture_down: Vec<ElementListener<KeyDownEvent>>,
	pub(crate) up: Vec<ElementListener<KeyUpEvent>>,
	pub(crate) capture_up: Vec<ElementListener<KeyUpEvent>>,
	/// Each with the type of the action it is for.
	pub(crate) action: Vec<(TypeId, ElementListener<dyn Any>)>,
	pub(crate) capture_action: Vec<(TypeId, ElementListener<dyn Any>)>,
}

impl KeyListeners {
	/// Adds the listeners of `other` after these.
	fn merge(&mut self, other: Self) {
		let Self {
			down,
			capture_down,
			up,
			capture_up,
			action,
			capture_action,
		} = other;
		self.down.extend(down);
		self.capture_down.extend(capture_down);
		self.up.extend(up);
		self.capture_up.extend(capture_up);
		self.action.extend(action);
		self.capture_action.extend(capture_action);
	}

	/// Whether any is for the keys themselves, and not for an action.
	pub(crate) fn listen_to_keys(&self) -> bool {
		!(self.down.is_empty()
			&& self.capture_down.is_empty()
			&& self.up.is_empty()
			&& self.capture_up.is_empty())
	}
}

/// The listeners of one list.
#[derive(Debug, Default)]
pub(crate) struct ListListeners {
	/// The one for a pull that refreshes the list.
	pub(crate) refresh: Option<ElementListener<RefreshEvent>>,
	/// The one for an item that the user dragged to reorder the list.
	pub(crate) reorder: Option<ElementListener<ReorderEvent>>,
	/// The one for each time the list starts or stops scrolling.
	pub(crate) scroll_state: Option<ElementListener<ListScrollState>>,
}

/// What a frame that the host reports of a node is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutSpace {
	/// The top left of the node it is in, before that node scrolls it.
	Parent,
	/// The top left of the window, after every node it is in is scrolled and translated.
	Window,
}

/// The listeners of one element.
#[derive(Debug, Default)]
pub(crate) struct Listeners {
	pub(crate) click: Vec<ElementListener<ClickEvent>>,
	pub(crate) long_press: Vec<ElementListener<LongPressEvent>>,
	pub(crate) double_tap: Vec<ElementListener<DoubleTapEvent>>,
	/// The one of an `InteractiveText` for a tap on one of its ranges, told the index of the range.
	pub(crate) text_click: Option<ElementListener<usize>>,
	/// The one of an `InteractiveText` for a long press on one of its ranges, told the index of the
	/// range.
	pub(crate) text_long_press: Option<ElementListener<usize>>,
	/// The one of a selectable text for the actions of its selection menu.
	pub(crate) selection_action: Option<ElementListener<ChosenAction>>,
	/// The one of a text for how it is laid out.
	pub(crate) text_layout: Option<ElementListener<ReportedMetrics>>,
	/// The one of an image for the end of each load of its image.
	pub(crate) image_load: Option<ElementListener<ImageLoadEvent>>,
	/// The one of a text input for an item of content that the user gives it.
	pub(crate) receive_content: Option<ElementListener<ReceivedContent>>,
	/// The one of a text input for where its cursor and its selection are drawn.
	pub(crate) selection_layout: Option<ElementListener<SelectionLayout>>,
	/// Those of a list, boxed as only a list has them.
	pub(crate) list: Option<Box<ListListeners>>,
	pub(crate) mouse_down: Vec<ElementListener<MouseDownEvent>>,
	pub(crate) mouse_move: Vec<ElementListener<MouseMoveEvent>>,
	pub(crate) mouse_up: Vec<ElementListener<MouseUpEvent>>,
	/// Those for a mouse that comes up when it is not over the element.
	pub(crate) mouse_down_out: Vec<ElementListener<MouseDownEvent>>,
	pub(crate) mouse_up_out: Vec<ElementListener<MouseUpEvent>>,
	/// Those for every pointer over the element, each with how it takes them.
	pub(crate) pointer: Vec<(PointerOptions, ElementListener<PointerEvent>)>,
	/// Those for a mouse that starts or stops hovering over the element, told which.
	pub(crate) hover: Vec<ElementListener<bool>>,
	/// Those for input focus that moves into the element or out of it, told which.
	pub(crate) focus_within: Vec<ElementListener<bool>>,
	pub(crate) range_action: Vec<ElementListener<RangeAction>>,
	pub(crate) dismiss_action: Vec<ElementListener<DismissAction>>,
	pub(crate) custom_action: Vec<ElementListener<CustomAction>>,
	pub(crate) layout: Vec<ElementListener<Bounds<Pixels>>>,
	/// Those for where the element is in its window.
	pub(crate) layout_in_window: Vec<ElementListener<Bounds<Pixels>>>,
	pub(crate) back: Vec<ElementListener<BackEvent>>,
	/// Those of an overlay for a touch outside it.
	pub(crate) click_outside: Vec<ElementListener<ClickEvent>>,
	/// Boxed, as few elements have any and every element is moved about with room for them.
	pub(crate) keys: Option<Box<KeyListeners>>,
}

impl Listeners {
	/// Whether the element has no listener of any event.
	pub(crate) fn is_empty(&self) -> bool {
		let Self {
			click,
			long_press,
			double_tap,
			text_click,
			text_long_press,
			selection_action,
			text_layout,
			image_load,
			receive_content,
			selection_layout,
			list,
			mouse_down,
			mouse_move,
			mouse_up,
			mouse_down_out,
			mouse_up_out,
			pointer,
			hover,
			focus_within,
			range_action,
			dismiss_action,
			custom_action,
			layout,
			layout_in_window,
			back,
			click_outside,
			keys,
		} = self;
		click.is_empty()
			&& long_press.is_empty()
			&& double_tap.is_empty()
			&& text_click.is_none()
			&& text_long_press.is_none()
			&& selection_action.is_none()
			&& text_layout.is_none()
			&& image_load.is_none()
			&& receive_content.is_none()
			&& selection_layout.is_none()
			&& list.is_none()
			&& mouse_down.is_empty()
			&& mouse_move.is_empty()
			&& mouse_up.is_empty()
			&& mouse_down_out.is_empty()
			&& mouse_up_out.is_empty()
			&& pointer.is_empty()
			&& hover.is_empty()
			&& focus_within.is_empty()
			&& range_action.is_empty()
			&& dismiss_action.is_empty()
			&& custom_action.is_empty()
			&& layout.is_empty()
			&& layout_in_window.is_empty()
			&& back.is_empty()
			&& click_outside.is_empty()
			&& keys.is_none()
	}

	/// Adds the listeners of `other` after these, with the listeners that an element has one of
	/// in place of these.
	pub(crate) fn merge(&mut self, other: Self) {
		let Self {
			click,
			long_press,
			double_tap,
			text_click,
			text_long_press,
			selection_action,
			text_layout,
			image_load,
			receive_content,
			selection_layout,
			list,
			mouse_down,
			mouse_move,
			mouse_up,
			mouse_down_out,
			mouse_up_out,
			pointer,
			hover,
			focus_within,
			range_action,
			dismiss_action,
			custom_action,
			layout,
			layout_in_window,
			back,
			click_outside,
			keys,
		} = other;
		self.click.extend(click);
		self.long_press.extend(long_press);
		self.double_tap.extend(double_tap);
		self.text_click = text_click.or(self.text_click.take());
		self.text_long_press = text_long_press.or(self.text_long_press.take());
		self.selection_action = selection_action.or(self.selection_action.take());
		self.text_layout = text_layout.or(self.text_layout.take());
		self.image_load = image_load.or(self.image_load.take());
		self.receive_content = receive_content.or(self.receive_content.take());
		self.selection_layout = selection_layout.or(self.selection_layout.take());
		if let Some(list) = list {
			let ListListeners {
				refresh,
				reorder,
				scroll_state,
			} = *list;
			let own = self.list_mut();
			own.refresh = refresh.or(own.refresh.take());
			own.reorder = reorder.or(own.reorder.take());
			own.scroll_state = scroll_state.or(own.scroll_state.take());
		}
		self.mouse_down.extend(mouse_down);
		self.mouse_move.extend(mouse_move);
		self.mouse_up.extend(mouse_up);
		self.mouse_down_out.extend(mouse_down_out);
		self.mouse_up_out.extend(mouse_up_out);
		self.pointer.extend(pointer);
		self.hover.extend(hover);
		self.focus_within.extend(focus_within);
		self.range_action.extend(range_action);
		self.dismiss_action.extend(dismiss_action);
		self.custom_action.extend(custom_action);
		self.layout.extend(layout);
		self.layout_in_window.extend(layout_in_window);
		self.back.extend(back);
		self.click_outside.extend(click_outside);
		if let Some(keys) = keys {
			self.keys_mut().merge(*keys);
		}
	}

	/// The listeners for the element's frame in `space`.
	pub(crate) fn layout(&self, space: LayoutSpace) -> &[ElementListener<Bounds<Pixels>>] {
		match space {
			LayoutSpace::Parent => &self.layout,
			LayoutSpace::Window => &self.layout_in_window,
		}
	}

	/// The listeners for keys and actions, which the element has from when one is added.
	pub(crate) fn keys_mut(&mut self) -> &mut KeyListeners {
		self.keys.get_or_insert_default()
	}

	/// The listeners of a list, which the element has from when one is added.
	pub(crate) fn list_mut(&mut self) -> &mut ListListeners {
		self.list.get_or_insert_default()
	}

	/// Whether the element is a click target for these listeners. Android makes a long press and a
	/// double tap only on a view that it presses, as it does a click.
	pub(crate) fn make_click_target(&self) -> bool {
		!(self.click.is_empty() && self.long_press.is_empty() && self.double_tap.is_empty())
	}

	/// How the host reports every pointer over the element's view to these listeners.
	pub(crate) fn raw_pointer(&self) -> RawPointer {
		let claims = |claim| {
			self.pointer
				.iter()
				.any(|(options, _)| options.claim == claim)
		};
		if claims(PointerClaim::OnDown) {
			RawPointer::Claim
		} else if claims(PointerClaim::AfterLongPress) {
			RawPointer::ClaimAfterLongPress
		} else if self.pointer.is_empty() {
			RawPointer::Off
		} else {
			RawPointer::Observe
		}
	}

	/// Whether any of these listeners is for a mouse down or up outside the element.
	pub(crate) fn listen_outside(&self) -> bool {
		!(self.mouse_down_out.is_empty() && self.mouse_up_out.is_empty())
	}

	/// The events of a pointer over the element's view that these listeners are for.
	pub(crate) fn pointer_events(&self) -> PointerEvents {
		if !self.mouse_move.is_empty() {
			PointerEvents::All
		} else if self.mouse_down.is_empty() && self.mouse_up.is_empty() && !self.listen_outside() {
			PointerEvents::None
		} else {
			PointerEvents::Edges
		}
	}
}
