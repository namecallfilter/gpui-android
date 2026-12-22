// `FocusHandle`, `WeakFocusHandle` and their methods are adapted from gpui 0.3.0, `src/window.rs`.
// How a window keeps its focus and moves the host's is written for this engine.

use std::cell::Cell;
use std::fmt::{self, Debug, Formatter};
use std::rc::{Rc, Weak};
use std::{mem, ptr};

use crate::subscription::SubscriberSet;
use crate::tab_order::{TabOrder, TabPlace};
use crate::{App, Entity, Window};

/// A handle which can be used to track and manipulate the focused element in a window.
///
/// An element tracks it with [`InteractiveElement::track_focus`](crate::InteractiveElement::track_focus).
/// The handle is focused while Android has input focus on that element's view, or the app has
/// moved focus to it and the host has yet to answer. See [`Window::focus`] for what Android
/// lets the app focus.
pub struct FocusHandle {
	/// The handle's place in the tab order. It is shared by the handle and its clones and by no
	/// other handle, so it is also what tells them apart.
	id: Rc<Cell<TabPlace>>,
}

/// A weak reference to a focus handle.
#[derive(Clone)]
pub struct WeakFocusHandle {
	id: Weak<Cell<TabPlace>>,
}

/// Focusable allows users of your view to easily
/// focus it (using `cx.focus_view(view, window)`).
pub trait Focusable: 'static {
	/// Returns the focus handle associated with this view.
	fn focus_handle(&self, cx: &App) -> FocusHandle;
}

impl<V: Focusable> Focusable for Entity<V> {
	fn focus_handle(&self, cx: &App) -> FocusHandle {
		self.read(cx).focus_handle(cx)
	}
}

/// One element that tracked a handle when the window was last rendered.
#[derive(Debug)]
pub(crate) struct TrackedFocus {
	pub(crate) handle: WeakFocusHandle,
	/// The nearest element around this one that tracked a handle, as an index into the same list.
	pub(crate) parent: Option<usize>,
}

pub(crate) type FocusListener = Box<dyn FnMut(&FocusEvent, &mut Window, &mut App) -> bool>;
pub(crate) type ActivationObserver = Box<dyn FnMut(&mut Window, &mut App) -> bool>;

/// How focus moved since the focus listeners were last told. A window that is not active has
/// nothing focused here, as in GPUI.
pub(crate) struct FocusEvent {
	pub(crate) previous: Option<WeakFocusHandle>,
	pub(crate) current: Option<WeakFocusHandle>,
}

/// What a window knows of input focus: which handle has it, whether the host has yet to be told,
/// and whether the window itself has it.
pub(crate) struct WindowFocus {
	/// The handle that has focus as far as the app knows: the one the app last focused, or the
	/// one the host last said has it.
	focused: Option<WeakFocusHandle>,
	/// Whether the app moved focus since the last batch was written. The next one moves it on the
	/// host, and until then what the host says of its focus is older than the app's.
	requested: bool,
	/// The handle that had focus when the app first moved it since the last batch was written,
	/// which is the one the host has focused until it is told.
	before_request: Option<WeakFocusHandle>,
	/// Whether the host's window has input focus.
	active: bool,
	/// Whether what a render can ask of focus may have another answer since the window was last
	/// rendered.
	changed: bool,
	/// Whether the view being rendered asked about focus. A `Cell` because the queries are given
	/// the window by shared reference, as in GPUI.
	read: Cell<bool>,
	/// The elements that tracked a handle when the window was last rendered, each before those
	/// inside it.
	rendered: Vec<TrackedFocus>,
	tab_order: TabOrder,
	/// What the focus listeners were last told has focus.
	told: Option<WeakFocusHandle>,
	listeners: SubscriberSet<(), FocusListener>,
	activation_observers: SubscriberSet<(), ActivationObserver>,
}

impl FocusHandle {
	pub(crate) fn new() -> Self {
		Self { id: Rc::default() }
	}

	/// Sets the tab index of the element associated with this handle, which
	/// [`InteractiveElement::tab_index`](crate::InteractiveElement::tab_index) says the meaning
	/// of. A handle that is given one is a tab stop only once [`tab_stop`](Self::tab_stop) makes
	/// it one.
	///
	/// It is the index of the handle's clones too, and counts from the next render of the element.
	#[must_use]
	pub fn tab_index(self, index: isize) -> Self {
		let mut place = self.id.get();
		place.set_index(index);
		self.id.set(place);
		self
	}

	/// Sets whether the element associated with this handle is a tab stop, which
	/// [`InteractiveElement::tab_stop`](crate::InteractiveElement::tab_stop) says the meaning of.
	///
	/// It is so for the handle's clones too, and counts from the next render of the element.
	#[must_use]
	pub fn tab_stop(self, tab_stop: bool) -> Self {
		let mut place = self.id.get();
		place.stop = Some(tab_stop);
		self.id.set(place);
		self
	}

	pub(crate) fn tab_place(&self) -> TabPlace {
		self.id.get()
	}

	/// Converts this focus handle into a weak variant, which does not prevent it from being
	/// released.
	#[must_use]
	pub fn downgrade(&self) -> WeakFocusHandle {
		WeakFocusHandle {
			id: Rc::downgrade(&self.id),
		}
	}

	/// Moves the focus to the element associated with this handle.
	///
	/// See [`Window::focus`].
	pub fn focus(&self, window: &mut Window, cx: &mut App) {
		window.focus(self, cx);
	}

	/// Obtains whether the element associated with this handle is currently focused.
	///
	/// A view that asks this while it renders is rendered again when focus moves.
	#[must_use]
	pub fn is_focused(&self, window: &Window) -> bool {
		window.focus_state().is_focused(&self.downgrade())
	}

	/// Obtains whether the element associated with this handle contains the focused element or
	/// is itself focused.
	///
	/// Which element contains which is as the window was last rendered. A view that asks this
	/// while it renders is rendered again when focus moves.
	#[must_use]
	pub fn contains_focused(&self, window: &Window, _cx: &App) -> bool {
		let focus = window.focus_state();
		focus
			.focused()
			.is_some_and(|focused| focus.contains(&self.downgrade(), focused))
	}

	/// Obtains whether the element associated with this handle is contained within the focused
	/// element or is itself focused.
	///
	/// Which element contains which is as the window was last rendered. A view that asks this
	/// while it renders is rendered again when focus moves.
	#[must_use]
	pub fn within_focused(&self, window: &Window, _cx: &mut App) -> bool {
		let focus = window.focus_state();
		focus
			.focused()
			.is_some_and(|focused| focus.contains(focused, &self.downgrade()))
	}

	/// Obtains whether this handle contains the given handle in the most recently rendered frame.
	#[must_use]
	pub fn contains(&self, other: &Self, window: &Window) -> bool {
		window
			.focus_state()
			.contains(&self.downgrade(), &other.downgrade())
	}

	/// Obtains whether the element associated with this handle is part of the most recently
	/// rendered frame.
	#[must_use]
	pub fn is_rendered(&self, window: &Window) -> bool {
		window.focus_state().is_rendered(&self.downgrade())
	}
}

impl Clone for FocusHandle {
	fn clone(&self) -> Self {
		Self {
			id: Rc::clone(&self.id),
		}
	}
}

impl PartialEq for FocusHandle {
	fn eq(&self, other: &Self) -> bool {
		Rc::ptr_eq(&self.id, &other.id)
	}
}

impl Eq for FocusHandle {}

impl PartialEq<WeakFocusHandle> for FocusHandle {
	fn eq(&self, other: &WeakFocusHandle) -> bool {
		ptr::eq(Rc::as_ptr(&self.id), other.id.as_ptr())
	}
}

impl Debug for FocusHandle {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_tuple("FocusHandle")
			.field(&Rc::as_ptr(&self.id))
			.finish()
	}
}

impl WeakFocusHandle {
	/// Attempts to upgrade the [`WeakFocusHandle`] to a [`FocusHandle`].
	#[must_use]
	pub fn upgrade(&self) -> Option<FocusHandle> {
		let id = self.id.upgrade()?;
		Some(FocusHandle { id })
	}
}

impl PartialEq for WeakFocusHandle {
	fn eq(&self, other: &Self) -> bool {
		Weak::ptr_eq(&self.id, &other.id)
	}
}

impl Eq for WeakFocusHandle {}

impl PartialEq<FocusHandle> for WeakFocusHandle {
	fn eq(&self, other: &FocusHandle) -> bool {
		other == self
	}
}

impl Debug for WeakFocusHandle {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_tuple("WeakFocusHandle")
			.field(&self.id.as_ptr())
			.finish()
	}
}

impl WindowFocus {
	pub(crate) fn new(active: bool) -> Self {
		Self {
			focused: None,
			requested: false,
			before_request: None,
			active,
			changed: false,
			read: Cell::new(false),
			rendered: Vec::new(),
			tab_order: TabOrder::default(),
			told: None,
			listeners: SubscriberSet::new(),
			activation_observers: SubscriberSet::new(),
		}
	}

	pub(crate) fn is_focused(&self, handle: &WeakFocusHandle) -> bool {
		self.read.set(true);
		self.focused.as_ref() == Some(handle)
	}

	pub(crate) fn focused(&self) -> Option<&WeakFocusHandle> {
		self.read.set(true);
		self.focused.as_ref()
	}

	/// Whether `ancestor` is `descendant`, or was tracked by an element around the one that
	/// tracked `descendant` when the window was last rendered.
	pub(crate) fn contains(
		&self, ancestor: &WeakFocusHandle, descendant: &WeakFocusHandle,
	) -> bool {
		self.read.set(true);
		if ancestor == descendant {
			return true;
		}
		let rendered = &self.rendered;
		let mut next = rendered
			.iter()
			.rposition(|focusable| focusable.handle == *descendant);
		while let Some(at) = next {
			if rendered[at].handle == *ancestor {
				return true;
			}
			next = rendered[at].parent;
		}
		false
	}

	/// Whether an element tracked the handle when the window was last rendered.
	pub(crate) fn is_rendered(&self, handle: &WeakFocusHandle) -> bool {
		self.rendered
			.iter()
			.any(|focusable| focusable.handle == *handle)
	}

	pub(crate) fn is_active(&self) -> bool {
		self.read.set(true);
		self.active
	}

	/// Moves focus to `handle`, unless it has it already.
	pub(crate) fn focus(&mut self, handle: &FocusHandle) {
		if self
			.focused
			.as_ref()
			.is_some_and(|focused| handle == focused)
		{
			return;
		}
		self.start_request();
		self.focused = Some(handle.downgrade());
		self.changed = true;
	}

	/// Takes focus from whatever has it.
	pub(crate) fn blur(&mut self) {
		self.start_request();
		self.changed |= self.focused.take().is_some();
	}

	/// Records that the app moves focus, and what had it before if the app has not moved it since
	/// the last batch was written.
	fn start_request(&mut self) {
		if !self.requested {
			self.before_request.clone_from(&self.focused);
		}
		self.requested = true;
	}

	/// Records that the host has input focus on the element that tracks `handle`, or on none that
	/// tracks one, unless the app has moved focus since and has yet to tell the host.
	pub(crate) fn moved_on_host(&mut self, handle: Option<WeakFocusHandle>) {
		if self.requested || self.focused == handle {
			return;
		}
		self.focused = handle;
		self.changed = true;
	}

	/// Records whether the host's window has input focus, and returns whether that is a change.
	pub(crate) fn set_active(&mut self, active: bool) -> bool {
		let changed = self.active != active;
		self.active = active;
		self.changed |= changed;
		changed
	}

	/// The handle that is focused, without recording a read.
	pub(crate) fn target(&self) -> Option<&WeakFocusHandle> {
		self.focused.as_ref()
	}

	/// The handle that the host has focused as far as the app knows, without recording a read:
	/// the focused one, or while the app has moved focus and the host has yet to be told, the one
	/// that had it before.
	pub(crate) fn shown(&self) -> Option<&WeakFocusHandle> {
		if self.requested {
			self.before_request.as_ref()
		} else {
			self.focused.as_ref()
		}
	}

	/// Whether the app moved focus since the last batch was written.
	pub(crate) fn has_request(&self) -> bool {
		self.requested
	}

	/// Whether the app moved focus since the last call, and the host has yet to be told.
	pub(crate) fn take_request(&mut self) -> bool {
		mem::take(&mut self.requested)
	}

	/// Whether focus or the window's activation changed since the last render.
	pub(crate) fn has_changed(&self) -> bool {
		self.changed
	}

	/// Whether focus or the window's activation changed since the last call, so that a view that
	/// asked about them can render something else.
	pub(crate) fn take_changed(&mut self) -> bool {
		mem::take(&mut self.changed)
	}

	/// Starts recording whether the view about to be rendered asks about focus. Returns what was
	/// recorded for the view around it so far, which [`end_reads`](Self::end_reads) is given back.
	pub(crate) fn start_reads(&self) -> bool {
		self.read.replace(false)
	}

	/// Ends the record [`start_reads`](Self::start_reads) started, and returns whether the view
	/// asked about focus.
	pub(crate) fn end_reads(&self, outer: bool) -> bool {
		self.read.replace(outer)
	}

	/// Records which elements tracked a handle in the render that just ended, and the order that
	/// the app moves focus through them in.
	pub(crate) fn rendered(&mut self, focusables: Vec<TrackedFocus>, tab_order: TabOrder) {
		self.rendered = focusables;
		self.tab_order = tab_order;
	}

	pub(crate) fn next_tab_stop(&self) -> Option<FocusHandle> {
		self.tab_order.next(self.focused.as_ref())
	}

	pub(crate) fn prev_tab_stop(&self) -> Option<FocusHandle> {
		self.tab_order.prev(self.focused.as_ref())
	}

	/// How focus moved since the listeners were last told, if it did. They are told of it now.
	pub(crate) fn take_event(&mut self) -> Option<FocusEvent> {
		let current = self.focused.as_ref().filter(|_| self.active);
		if current == self.told.as_ref() {
			return None;
		}
		let current = current.cloned();
		let previous = mem::replace(&mut self.told, current.clone());
		Some(FocusEvent { previous, current })
	}

	pub(crate) fn listeners(&self) -> &SubscriberSet<(), FocusListener> {
		&self.listeners
	}

	pub(crate) fn activation_observers(&self) -> &SubscriberSet<(), ActivationObserver> {
		&self.activation_observers
	}
}

impl Debug for WindowFocus {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WindowFocus")
			.field("focused", &self.focused)
			.field("requested", &self.requested)
			.field("active", &self.active)
			.finish_non_exhaustive()
	}
}
