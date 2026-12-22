mod element_states;
mod handle;
mod prompts;
mod rem_size;

use std::cell::RefCell;
use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub(crate) use element_states::ElementStates;
use element_states::RenderingView;
use futures_channel::oneshot;
use gpui_android_wire::{self as wire, BatchWriter, DisplayListBuf, Header, NodeId};
use gpui_util::collections::FxHashSet;
pub use handle::{AnyWindowHandle, WindowHandle};
pub(crate) use prompts::PromptBuilder;
use prompts::Prompts;
pub use prompts::{
	FallbackPromptRenderer, Prompt, PromptHandle, PromptResponse, RenderablePromptHandle,
	fallback_prompt_renderer,
};
use rem_size::RemSize;

use crate::android::{
	ActivityCommands, ActivityState, AppExt, Base, Brush, Environment, NotifySource, ShowPrompt,
	SystemBars, TextLayouts, TraceSection, Transform, TransformedDrawing,
};
use crate::app::{RenderState, WindowId};
use crate::elements::{AnimationState, RenderAnimation};
use crate::event_targets::EventTargets;
use crate::focus::{ActivationObserver, FocusEvent, FocusMove, Focused, WindowFocus};
use crate::image_location::{EmbeddedImages, ImageLocation};
use crate::node_props::{rgba, solid};
use crate::subscription::SubscriberSet;
use crate::tree::{ListScrolled, Tree};
use crate::{
	Action, AnyElement, AnyView, App, AsyncWindowContext, Background, BorderStyle, Bounds,
	BoxShadow, Context, Corners, Edges, ElementId, Entity, EntityId, FocusHandle, FocusOutEvent,
	Hsla, ImageSource, Path, Pixels, Point, PromptButton, PromptLevel, SharedString, Size,
	Subscription, Task, TextSystem, WeakFocusHandle, transparent_black,
};

/// The variables that can be configured when creating a new window.
///
/// GPUI's options describe a desktop window: its bounds, titlebar, decorations and display. On
/// Android the window is a view in the host's Activity and those have no effect, so the one option
/// is which view that is.
#[derive(Debug, Default, Clone)]
pub struct WindowOptions {
	/// The name by which the host's view asks for the window, or `None` for the window that a view
	/// shows that asks for none by name.
	pub name: Option<SharedString>,
}

/// The appearance of the window, as defined by the operating system.
///
/// On Android the window is light, or dark while the system is in dark mode. It is never vibrant.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum WindowAppearance {
	/// A light appearance.
	#[default]
	Light,
	/// A light appearance with vibrant colors.
	VibrantLight,
	/// A dark appearance.
	Dark,
	/// A dark appearance with vibrant colors.
	VibrantDark,
}

pub(crate) type AppearanceObserver = Box<dyn FnMut(&mut Window, &mut App) -> bool>;

/// Holds the state for a specific window.
pub struct Window {
	handle: AnyWindowHandle,
	root: Option<AnyView>,
	focus: WindowFocus,
	text_system: Arc<TextSystem>,
	environment: Environment,
	appearance_observers: SubscriberSet<(), AppearanceObserver>,
	/// Where the Activity that shows the window is in its lifecycle.
	pub(crate) activity: ActivityState,
	pub(crate) resumption_observers: SubscriberSet<(), ActivationObserver>,
	pub(crate) start_observers: SubscriberSet<(), ActivationObserver>,
	pub(crate) locale_observers: SubscriberSet<(), ActivationObserver>,
	pub(crate) activity_commands: ActivityCommands,
	/// Whether the app removed the window, which closes once the code that has it returns.
	pub(crate) removed: bool,
	pub(crate) system_bars: SystemBars,
	/// Whether the app has the system bars hidden.
	fullscreen: bool,
	/// Whether the app toggled `fullscreen` since the host was last told of it.
	pub(crate) fullscreen_toggled: bool,
	/// What the canvas whose closures are running has drawn so far.
	drawing: Option<DisplayListBuf>,
	/// Where the host loads the images from that the canvas being drawn draws, until the tree
	/// holds them with the canvas.
	canvas_images: Vec<ImageLocation>,
	embedded_images: Rc<EmbeddedImages>,
	frames: AnimationFrames,
	rem_size: RemSize,
	prompts: Prompts,
	/// The views being rendered, the innermost last.
	rendering: Vec<RenderingView>,
	/// The ids of the elements whose nodes are being placed and those that `with_id` gives, the
	/// innermost last, and `None` for each element that has no id.
	element_ids: Vec<Option<ElementId>>,
}

type FrameCallback = Box<dyn FnOnce(&mut Window, &mut App)>;

// In a `RefCell` because GPUI's `Window::on_next_frame` is given the window by shared reference.
#[derive(Default)]
struct FrameCallbacks(RefCell<Vec<FrameCallback>>);

impl Debug for FrameCallbacks {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_tuple("FrameCallbacks")
			.field(&self.0.borrow().len())
			.finish()
	}
}

#[derive(Debug, Default)]
struct AnimationFrames {
	drawn: Option<DrawnFrame>,
	/// The views to render again for the next frame the host draws.
	asked: FxHashSet<EntityId>,
	/// Whether the host was asked for a frame that it has not told of yet.
	awaited: bool,
	/// What the app runs once the host has drawn the next batch.
	callbacks: FrameCallbacks,
	/// What the app runs once the host has drawn a batch that it was sent, which it was asked to tell.
	drawing: FrameCallbacks,
}

/// The last frame that the host drew, which a render is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DrawnFrame {
	/// When the host drew the frame, as Android's `Choreographer` tells: since an arbitrary point
	/// that stays the same while the app's process runs.
	told: Duration,
	/// How much time had passed for animations when the host drew the frame: since the first
	/// frame the window was told of, each frame adds the time since the frame before it divided by
	/// the animator duration scale it was drawn at, and none while the scale is 0.
	pub(crate) time: Duration,
	/// Whether the window has made no batch since the host drew the frame.
	pub(crate) new: bool,
}

impl AnimationFrames {
	/// Records that the host drew a frame at `told`, while animations took `scale` times as long as
	/// their own.
	fn drawn(&mut self, told: Duration, scale: f32) {
		let time = match self.drawn {
			Some(before) if scale > 0. => {
				// A host's frame times never go back.
				let since = told.saturating_sub(before.told).as_secs_f64() / f64::from(scale);
				// A scale near 0 moves the clock past the end of any animation.
				let since = Duration::try_from_secs_f64(since).unwrap_or(Duration::MAX);
				before.time.saturating_add(since)
			}
			Some(before) => before.time,
			None => told,
		};
		self.drawn = Some(DrawnFrame {
			told,
			time,
			new: true,
		});
	}

	/// Records that a host attached, which has been asked for no frame, and whose first batch is
	/// for no new frame.
	fn attached(&mut self) {
		self.awaited = false;
		self.callbacks
			.0
			.get_mut()
			.splice(..0, self.drawing.0.take());
		self.batched();
	}

	fn batched(&mut self) {
		if let Some(drawn) = &mut self.drawn {
			drawn.new = false;
		}
	}

	/// Whether the next batch asks the host for a frame: a view waits for one, and the host has told
	/// of every frame it was asked for.
	fn asks_frame(&self) -> bool {
		!self.asked.is_empty() && !self.awaited
	}

	/// Whether the next batch asks the host to tell once it has drawn it: a callback waits for that,
	/// and the host has told of every batch it was asked to.
	fn asks_drawn(&self) -> bool {
		!self.callbacks.0.borrow().is_empty() && self.drawing.0.borrow().is_empty()
	}

	/// Asks the host for what is waited for, where `root` is the root of the tree.
	fn write(&mut self, writer: &mut BatchWriter, root: NodeId) {
		if self.asks_frame() {
			writer.request_frame(root);
			self.awaited = true;
		}
		if self.asks_drawn() {
			writer.request_drawn(root);
			self.drawing = mem::take(&mut self.callbacks);
		}
	}
}

/// Indicates which region of the window is visible. Content falling outside of this mask will
/// not be rendered. Currently, only rectangular content masks are supported, but we give the
/// mask its own type to leave room to support more complex shapes in the future.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContentMask<P: Clone + Debug + Default + PartialEq> {
	/// The bounds.
	pub bounds: Bounds<P>,
}

impl Debug for Window {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Window")
			.field("handle", &self.handle)
			.field("root", &self.root)
			.field("focus", &self.focus)
			.field("environment", &self.environment)
			.field("activity", &self.activity)
			.field("activity_commands", &self.activity_commands)
			.field("removed", &self.removed)
			.field("system_bars", &self.system_bars)
			.field("fullscreen", &self.fullscreen)
			.field("fullscreen_toggled", &self.fullscreen_toggled)
			.field("drawing", &self.drawing)
			.field("canvas_images", &self.canvas_images)
			.field("frames", &self.frames)
			.field("rem_size", &self.rem_size)
			.field("rendering", &self.rendering)
			.field("element_ids", &self.element_ids)
			.finish_non_exhaustive()
	}
}

impl Window {
	/// The window that `handle` is of, which has input focus if `active`, in `environment`, whose
	/// texts `text_system` lays out.
	pub(crate) fn new(
		handle: AnyWindowHandle, active: bool, environment: Environment,
		text_system: Arc<TextSystem>, embedded_images: Rc<EmbeddedImages>,
	) -> Self {
		Self {
			handle,
			root: None,
			focus: WindowFocus::new(active),
			text_system,
			environment,
			appearance_observers: SubscriberSet::new(),
			activity: ActivityState::Stopped,
			resumption_observers: SubscriberSet::new(),
			start_observers: SubscriberSet::new(),
			locale_observers: SubscriberSet::new(),
			drawing: None,
			canvas_images: Vec::new(),
			embedded_images,
			activity_commands: ActivityCommands::default(),
			removed: false,
			system_bars: SystemBars::default(),
			fullscreen: false,
			fullscreen_toggled: false,
			frames: AnimationFrames::default(),
			rem_size: RemSize::default(),
			prompts: Prompts::default(),
			rendering: Vec::new(),
			element_ids: Vec::new(),
		}
	}

	pub(crate) fn id(&self) -> WindowId {
		self.handle.window_id()
	}

	/// The handle of this window.
	#[must_use]
	pub fn window_handle(&self) -> AnyWindowHandle {
		self.handle
	}

	pub(crate) fn set_root(&mut self, root: AnyView) {
		self.root = Some(root);
	}

	pub(crate) fn root(&self) -> AnyView {
		self.root
			.clone()
			.expect("`open_window` sets the root view before the window can be reached")
	}

	/// Closes the window once the code that has it returns, such as the listener that calls this.
	///
	/// The app drops the window's root view, and its handles reach it no more. The `GpuiView` that
	/// shows the window is left empty until the app opens a window of the same name, which the view
	/// then shows from the start.
	pub fn remove_window(&mut self) {
		self.removed = true;
	}

	/// Schedules the given function to be run at the end of the current effect cycle, allowing
	/// entities that are currently on the stack to be returned to the app.
	///
	/// It is not run if the app has removed the window by then.
	pub fn defer(&self, cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
		let window = self.handle;
		cx.defer(move |cx| {
			_ = window.update(cx, |_, window, cx| f(window, cx));
		});
	}

	/// Creates an [`AsyncWindowContext`], which has a static lifetime and can be held across
	/// await points in async code.
	#[must_use]
	pub fn to_async(&self, cx: &App) -> AsyncWindowContext {
		AsyncWindowContext::new_context(cx.to_async(), self.handle)
	}

	/// Spawn the future returned by the given closure on the app's thread.
	/// The closure is provided an [`AsyncWindowContext`] for use within your future.
	///
	/// The returned task must be held or detached. It runs on once the app has removed the window.
	pub fn spawn<AsyncFn, R>(&self, cx: &App, f: AsyncFn) -> Task<R>
	where
		R: 'static,
		AsyncFn: AsyncFnOnce(&mut AsyncWindowContext) -> R + 'static,
	{
		let window = self.handle;
		cx.spawn(async move |cx| f(&mut AsyncWindowContext::new_context(cx.clone(), window)).await)
	}

	/// Schedule the given closure to be run directly after the current frame is rendered.
	///
	/// It is run once the host has laid out and drawn what the app has changed so far, whose layout
	/// listeners have run by then, and before the views that are out of date then are rendered. A
	/// closure that it schedules in turn is run after the next frame. The host draws nothing while
	/// nothing shows the window, so the closure then waits until something does.
	pub fn on_next_frame(&self, callback: impl FnOnce(&mut Window, &mut App) + 'static) {
		self.frames
			.callbacks
			.0
			.borrow_mut()
			.push(Box::new(callback));
	}

	/// Present a platform dialog.
	/// The provided message will be presented, along with buttons for each answer.
	/// When a button is clicked, the returned Receiver will receive the index of the clicked button.
	///
	/// The dialog is an `AlertDialog` over the Activity that shows the window, with an alert icon if
	/// `level` is not [`PromptLevel::Info`]. It waits for an Activity that shows the window if none
	/// does, and is shown again in the one that Android makes in place of another. Android's back
	/// and a touch outside the dialog select the first cancel button, and do nothing if there is
	/// none. The dialog goes with the window if the app removes that, and the receiver is then
	/// cancelled.
	///
	/// An app shows views of its own instead with [`App::set_prompt_builder`].
	pub fn prompt<T>(
		&mut self, level: PromptLevel, message: &str, detail: Option<&str>, answers: &[T],
		cx: &mut App,
	) -> oneshot::Receiver<usize>
	where
		T: Clone + Into<PromptButton>,
	{
		let answers: Vec<PromptButton> = answers.iter().cloned().map(Into::into).collect();
		let (sender, receiver) = oneshot::channel();
		if let Some(build) = cx.prompt_builder.clone() {
			let handle = PromptHandle::new(sender);
			let prompt = build(level, message, detail, &answers, handle, self, cx);
			self.prompts.show(Some(prompt));
			return receiver;
		}
		let answer = cx.call_host(&ShowPrompt {
			window: cx.windows[self.id()].name.as_deref(),
			warns: level != PromptLevel::Info,
			message,
			detail,
			answers: answers.iter().map(|answer| &**answer.label()).collect(),
			cancel: answers.iter().position(PromptButton::is_cancel),
		});
		self.prompts
			.wait_for(cx.spawn(async move |_| match answer.await {
				// The app can have dropped the receiver.
				Ok(Some(answer)) => _ = sender.send(answer),
				Ok(None) => {}
				Err(error) => log::error!("a prompt was not shown: {error}"),
			}));
		receiver
	}

	/// Returns whether a prompt rendered by GPUI is currently active in this window.
	///
	/// This is only true for prompts rendered in the window (see
	/// [`App::set_prompt_builder`]), not for platform-native prompt dialogs.
	#[must_use]
	pub fn has_active_prompt(&self) -> bool {
		self.prompts.is_rendered()
	}

	pub(crate) fn prompts(&self) -> &Prompts {
		&self.prompts
	}

	/// Schedule a frame to be drawn on the next animation frame.
	///
	/// The view that is being rendered, or the window's root view if none is, is rendered again
	/// for the next frame that the host draws. The host is asked for that frame in the next batch
	/// unless it was asked already, and tells of it once it has applied that batch, so each frame
	/// waits for the app's thread.
	///
	/// # Panics
	///
	/// Panics if it is called before the window has its root view.
	pub fn request_animation_frame(&mut self) {
		let rendering = self.rendering.last().map(|rendering| rendering.view);
		let view = rendering.or_else(|| self.root.as_ref().map(AnyView::entity_id));
		let view = view.expect("a frame is asked for once the window has its root view");
		self.frames.asked.insert(view);
	}

	/// Use a piece of state that exists as long as each render of this element's view uses it.
	///
	/// The state is kept for the view that is being rendered, by `key`, the ids of the elements
	/// that it is in within the view and those that [`with_id`](Self::with_id) gives around it, and
	/// its type. It is kept while each render of the view uses it and while the view is not
	/// rendered, and is dropped once a render of the view does not use it or the view is no longer
	/// shown. When the state notifies, the view that was being rendered
	/// when `init` made it is rendered again.
	///
	/// # Panics
	///
	/// Panics if no view is being rendered.
	pub fn use_keyed_state<S: 'static>(
		&mut self, key: impl Into<ElementId>, cx: &mut App,
		init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
	) -> Entity<S> {
		use crate::AppContext as _;

		let rendering = self.rendering.last_mut();
		let rendering = rendering.expect("state is used while a view is being rendered");
		let key = rendering.key::<Entity<S>>(&self.element_ids, key.into());
		if let Some(state) = rendering.get::<Entity<S>>(&key) {
			return state.clone();
		}
		let view = rendering.view;
		let state = cx.new(|cx| init(self, cx));
		cx.observe(&state, move |_, cx| cx.notify(view)).detach();
		let rendering = self.rendering.last_mut();
		let rendering = rendering.expect("the render that uses the state goes on while it is made");
		rendering.insert(key, state.clone());
		state
	}

	/// Use a piece of state that exists as long as each render of this element's view uses it,
	/// without needing to specify a key.
	///
	/// NOTE: This method uses the location of the caller to generate an ID for this state.
	///       If this is not sufficient to identify your state (e.g. you're rendering a list item),
	///       you can provide a custom `ElementId` using the `use_keyed_state` method.
	///
	/// # Panics
	///
	/// Panics if no view is being rendered.
	#[track_caller]
	pub fn use_state<S: 'static>(
		&mut self, cx: &mut App, init: impl FnOnce(&mut Self, &mut Context<S>) -> S,
	) -> Entity<S> {
		self.use_keyed_state(ElementId::CodeLocation(*Location::caller()), cx, init)
	}

	/// Runs `f` as if inside an element with the id `id`, so that the states that `f` uses are kept
	/// apart from those with the same keys outside it.
	///
	/// Only what `f` does itself is inside `id`. The elements that it returns are rendered where
	/// they are placed, so a component or an animation among them keeps its state under the ids of
	/// the elements around it there.
	pub fn with_id<R>(&mut self, id: impl Into<ElementId>, f: impl FnOnce(&mut Self) -> R) -> R {
		self.start_element(Some(id.into()));
		let result = f(self);
		self.end_element();
		result
	}

	/// Makes `view` the view that is being rendered, inside those that already are, until
	/// [`end_render`](Self::end_render). Its elements take their states from `states`, those that
	/// its last render kept.
	pub(crate) fn start_render(&mut self, view: &AnyView, states: ElementStates) {
		let depth = self.element_ids.len();
		let rendering = RenderingView::new(view.entity_id(), view.type_name, states, depth);
		self.rendering.push(rendering);
	}

	/// The name of the type of the innermost view that is being rendered, if one is.
	pub(crate) fn rendering_view_type(&self) -> Option<&'static str> {
		self.rendering.last().map(|rendering| rendering.view_type)
	}

	/// Returns the states that the elements of the view whose render ends kept.
	pub(crate) fn end_render(&mut self) -> ElementStates {
		let rendering = self.rendering.pop();
		rendering
			.expect("a render that ends is one that started")
			.finish()
	}

	/// Ends a delta render, merging newly used states back into the view's previous states.
	pub(crate) fn end_delta_render(&mut self) -> ElementStates {
		let rendering = self.rendering.pop();
		rendering
			.expect("a render that ends is one that started")
			.finish_delta()
	}

	/// Element ids active inside the innermost view currently being rendered.
	pub(crate) fn current_view_element_ids(&self) -> Vec<ElementId> {
		let depth = self
			.rendering
			.last()
			.expect("element ids are captured while a view is being rendered")
			.depth();
		self.element_ids[depth..]
			.iter()
			.flatten()
			.cloned()
			.collect()
	}

	pub(crate) fn push_element_ids(&mut self, ids: &[ElementId]) -> usize {
		let saved = self.element_ids.len();
		self.element_ids.extend(ids.iter().cloned().map(Some));
		saved
	}

	pub(crate) fn truncate_element_ids(&mut self, len: usize) {
		self.element_ids.truncate(len);
	}

	/// Makes the element with the id `id`, or with none, the innermost one whose node is being
	/// placed, until [`end_element`](Self::end_element).
	pub(crate) fn start_element(&mut self, id: Option<ElementId>) {
		self.element_ids.push(id);
	}

	pub(crate) fn end_element(&mut self) {
		let ended = self.element_ids.pop();
		assert!(ended.is_some(), "an element that ends is one that started");
	}

	/// Renders `animation` for the last frame that the host drew, with the state that the view
	/// being rendered keeps for it, and asks for the next frame for the view unless the animation
	/// stands still from now on. Animations with the same key share their state, as the first of
	/// them leaves it.
	pub(crate) fn render_animation(&mut self, animation: RenderAnimation) -> AnyElement {
		let rendering = self.rendering.last_mut();
		let rendering = rendering.expect("an element is rendered by a view");
		let key = rendering.key::<AnimationState>(&self.element_ids, animation.id.clone());
		let mut state = rendering.get(&key).copied().unwrap_or_default();
		let scale = self.environment.animator_duration_scale;
		let (element, done) = animation.render(&mut state, self.frames.drawn, scale);
		rendering.insert(key, state);
		if !done {
			self.request_animation_frame();
		}
		element
	}

	/// Records that the host drew a frame at `time`, and puts the views that asked to be rendered
	/// again for it out of date.
	pub(crate) fn frame_drawn(&mut self, time: Duration, cx: &mut App) {
		self.frames.awaited = false;
		self.frames
			.drawn(time, self.environment.animator_duration_scale);
		for view in mem::take(&mut self.frames.asked) {
			cx.notify_from(view, NotifySource::AnimationFrame);
		}
	}

	pub(crate) fn batch_drawn(&mut self, cx: &mut App) {
		for callback in self.frames.drawing.0.take() {
			callback(self, cx);
		}
	}

	/// Obtain the currently focused [`FocusHandle`]. If no elements are focused, returns `None`.
	///
	/// A handle that is released is not focused. A view that asks this while it renders is
	/// rendered again when focus moves.
	#[must_use]
	pub fn focused(&self, _cx: &App) -> Option<FocusHandle> {
		self.focus.focused()?.upgrade()
	}

	/// Move focus to the element associated with the given [`FocusHandle`].
	///
	/// The handle is focused at once, and the host is asked to focus the element's view at the end
	/// of the turn. If no element tracks the handle then, nothing is focused instead. Android can
	/// refuse to focus the view, and moves focus as the user acts, and the window then follows
	/// what the host says has focus.
	///
	/// In touch mode Android focuses only a view that a touch can focus, which only the views of a
	/// text input and of an overlay that tracks a handle are. With a keyboard in use it focuses any
	/// element that tracks a handle or is clickable.
	///
	/// When the element that has focus is removed, nothing has focus. When it is shown by a new
	/// view, such as after the Activity is created again, that view is focused.
	pub fn focus(&mut self, handle: &FocusHandle, _cx: &mut App) {
		self.focus.focus(handle);
	}

	/// Remove focus from all elements within this context's window.
	///
	/// The host takes focus from the view that has it at the end of the turn, whether or not
	/// that view's element tracks a handle.
	pub fn blur(&mut self, _cx: &mut App) {
		self.focus.blur();
	}

	/// Blur the window and don't allow anything in it to be focused again.
	///
	/// That is for the app: Android still focuses a view as the user acts, such as with a key or a
	/// tap on a text input, and the window follows what the host says has focus.
	pub fn disable_focus(&mut self, _cx: &mut App) {
		self.focus.disable();
	}

	/// While focus-lost listeners are being dispatched, returns the closest ancestor of the
	/// previously focused element that can still receive focus, making it a suitable target
	/// for focus restoration. Returns `None` at all other times, or when no such ancestor exists.
	#[must_use]
	pub fn focus_lost_restore_target(&self, _cx: &App) -> Option<FocusHandle> {
		self.focus.restore_target()
	}

	/// Register a listener to be called when the given focus handle or one of its descendants
	/// receives focus. This does not fire if the given focus handle - or one of its descendants -
	/// was previously focused.
	/// Returns a subscription and persists until the subscription is dropped.
	///
	/// It is called when [`Context::on_focus_in`](crate::Context::on_focus_in) says.
	pub fn on_focus_in(
		&mut self, handle: &FocusHandle, cx: &mut App,
		mut listener: impl FnMut(&mut Window, &mut App) + 'static,
	) -> Subscription {
		let handle = handle.downgrade();
		self.new_focus_listener(cx, move |event, window, cx| {
			if event.is_focus_in(&handle) {
				listener(window, cx);
			}
			true
		})
	}

	/// Register a listener to be called when the given focus handle or one of its descendants loses
	/// focus.
	/// Returns a subscription and persists until the subscription is dropped.
	///
	/// It is called when [`Context::on_focus_out`](crate::Context::on_focus_out) says.
	pub fn on_focus_out(
		&mut self, handle: &FocusHandle, cx: &mut App,
		mut listener: impl FnMut(FocusOutEvent, &mut Window, &mut App) + 'static,
	) -> Subscription {
		let handle = handle.downgrade();
		self.new_focus_listener(cx, move |event, window, cx| {
			if let Some(event) = event.focus_out(&handle) {
				listener(event, window, cx);
			}
			true
		})
	}

	/// Has `listener` told how focus moves from the end of the effects that are pending on, for as
	/// long as it returns `true`.
	pub(crate) fn new_focus_listener(
		&self, cx: &mut App,
		listener: impl FnMut(&FocusEvent, &mut Window, &mut App) -> bool + 'static,
	) -> Subscription {
		let listeners = self.focus.listeners();
		let (subscription, activate) = listeners.insert_pending((), Box::new(listener));
		cx.defer(|_| activate());
		subscription
	}

	/// Move focus to next tab stop.
	///
	/// The tab stops are the elements that [`tab_index`](crate::InteractiveElement::tab_index)
	/// makes one, and those that track a handle that
	/// [`FocusHandle::tab_stop`] makes one, as the window was last rendered. Those that are
	/// hidden or beneath an overlay that [traps focus](crate::android::OverlayBehavior::trap_focus)
	/// are left out. After the last comes the first, which is
	/// also the next where nothing is focused. Focus moves as [`focus`](Self::focus) moves it.
	///
	/// The Tab key needs no call to this: the host moves focus by itself, and to the elements that
	/// Android can focus and that are no tab stop too, unless `tab_stop(false)` keeps it from them.
	pub fn focus_next(&mut self, cx: &mut App) {
		if let Some(handle) = self.focus.next_tab_stop() {
			self.focus(&handle, cx);
		}
	}

	/// Move focus to previous tab stop.
	///
	/// The tab stops are those that [`focus_next`](Self::focus_next) moves through. Before the
	/// first comes the last, which is also the one before where nothing is focused.
	pub fn focus_prev(&mut self, cx: &mut App) {
		if let Some(handle) = self.focus.prev_tab_stop() {
			self.focus(&handle, cx);
		}
	}

	/// Dispatch the given action on the currently focused element.
	///
	/// It is dispatched once the code that runs now has returned, on the element that has focus now, as
	/// [`InteractiveElement::on_action`](crate::InteractiveElement::on_action) says, unless the app
	/// has removed the window by then.
	pub fn dispatch_action(&mut self, action: Box<dyn Action>, cx: &mut App) {
		let window = self.handle;
		let focus = self.focus.target().cloned();
		cx.defer(move |cx| {
			if cx.has_window(window) {
				cx.run_action(window.window_id(), &*action, focus.as_ref());
			}
		});
	}

	/// Returns whether this window is focused by the operating system (receiving key events).
	///
	/// A view that asks this while it renders is rendered again when it changes.
	#[must_use]
	pub fn is_window_active(&self) -> bool {
		self.focus.is_active()
	}

	/// Paint one quad in the canvas whose closures are running, over what they painted before it,
	/// as a div's box is painted: its background fills it to its corners, and its border is drawn
	/// over that, inside its edges. See [`fill`], [`outline`] and [`quad`] to construct it.
	///
	/// Its corners are no rounder than half its shorter side, as a div's are, where GPUI lets
	/// them reach past its bounds.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	#[expect(
		clippy::needless_pass_by_value,
		reason = "GPUI's signature, which takes the quad"
	)]
	pub fn paint_quad(&mut self, quad: PaintQuad) {
		let PaintQuad {
			bounds,
			corner_radii,
			background,
			border_widths,
			border_color,
			border_style,
		} = quad;
		let quad = wire::Quad {
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
			top_left_radius: corner_radii.top_left.into(),
			top_right_radius: corner_radii.top_right.into(),
			bottom_right_radius: corner_radii.bottom_right.into(),
			bottom_left_radius: corner_radii.bottom_left.into(),
			background: solid(&background),
			border_top_width: border_widths.top.into(),
			border_right_width: border_widths.right.into(),
			border_bottom_width: border_widths.bottom.into(),
			border_left_width: border_widths.left.into(),
			border_color: rgba(border_color),
		};
		let dashed = border_style == BorderStyle::Dashed;
		if background.as_solid().is_some() && !dashed {
			self.drawing().quad(&quad);
			return;
		}
		let within = Bounds::new(Point::default(), bounds.size);
		let brush = Brush::from(background);
		let brush = brush.to_wire("", Some(&within));
		let brush = brush.unwrap_or(wire::Brush::Solid(quad.background));
		self.drawing().styled_quad(brush, dashed, &quad);
	}

	/// Paint the drop (non-inset) shadows from `shadows` in the canvas whose closures are running, over
	/// what they painted before it. Inset shadows are skipped; paint those with
	/// [`paint_inset_shadows`](Self::paint_inset_shadows) after the background.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	pub fn paint_drop_shadows(
		&mut self, bounds: Bounds<Pixels>, corner_radii: Corners<Pixels>, shadows: &[BoxShadow],
	) {
		for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
			let shadow = quad_shadow(bounds, corner_radii, shadow);
			self.drawing().drop_shadow(&shadow);
		}
	}

	/// Paint the inset shadows from `shadows` in the canvas whose closures are running, over what they
	/// painted before it, such as the background that they are inside of. Drop shadows are skipped;
	/// paint those with [`paint_drop_shadows`](Self::paint_drop_shadows) before the background.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	pub fn paint_inset_shadows(
		&mut self, bounds: Bounds<Pixels>, corner_radii: Corners<Pixels>, shadows: &[BoxShadow],
	) {
		for shadow in shadows.iter().filter(|shadow| shadow.inset) {
			let shadow = quad_shadow(bounds, corner_radii, shadow);
			self.drawing().inset_shadow(&shadow);
		}
	}

	/// Toggle full screen status on the current window at the platform level.
	///
	/// A fullscreen window has the system bars hidden until the app toggles it back, in each
	/// Activity that shows it, whatever other windows are on screen with it. The user can still
	/// swipe from an edge to see them for a while. The
	/// [safe area](crate::android::WindowExt::safe_area_insets) is then what the display cutout alone
	/// covers, and stays that while the user sees the bars.
	pub fn toggle_fullscreen(&mut self) {
		self.fullscreen = !self.fullscreen;
		self.fullscreen_toggled = true;
	}

	/// Returns whether or not the window is currently fullscreen, as the app last toggled it.
	#[must_use]
	pub fn is_fullscreen(&self) -> bool {
		self.fullscreen
	}

	/// The size of the host's view, which is what the root view fills.
	///
	/// It is empty until the host has laid its view out. Every view is rendered again when it
	/// changes.
	#[must_use]
	pub fn viewport_size(&self) -> Size<Pixels> {
		self.environment.viewport_size
	}

	/// The number of device pixels to a pixel. A pixel is Android's density-independent pixel.
	///
	/// Every view is rendered again when it changes.
	#[must_use]
	pub fn scale_factor(&self) -> f32 {
		self.environment.scale_factor
	}

	/// The size of a rem, which is 16 pixels until [`set_rem_size`](Self::set_rem_size) gives it
	/// another.
	///
	/// It does not follow the system font scale, which scales every text beside it: a text a rem big
	/// is this many sp. Both scale a text in rems, and only this scales the other lengths in rems.
	#[must_use]
	pub fn rem_size(&self) -> Pixels {
		self.rem_size.get()
	}

	/// Sets the size of a rem. Adjusting this value allows the UI to scale, just like zooming a web
	/// page.
	///
	/// Every view is rendered again if it changes. It is of this window alone, and lasts until the
	/// app gives it another or removes the window.
	pub fn set_rem_size(&mut self, rem_size: impl Into<Pixels>) {
		self.rem_size.set(rem_size.into());
	}

	/// Executes the provided function with the specified rem size, or with the size that it has
	/// already for `None`.
	///
	/// It is for what `f` itself does with the size: what it [reads](Self::rem_size) and the text
	/// that it paints in a [`canvas`](crate::canvas). The elements that it returns take their lengths
	/// from the window's rem size, as the engine lays them out after `f` has returned.
	pub fn with_rem_size<F, R>(&mut self, rem_size: Option<impl Into<Pixels>>, f: F) -> R
	where
		F: FnOnce(&mut Self) -> R,
	{
		let Some(rem_size) = rem_size else {
			return f(self);
		};
		self.rem_size.overrides.push(rem_size.into());
		let result = f(self);
		self.rem_size.overrides.pop();
		result
	}

	/// The appearance the system gives the window: [`WindowAppearance::Dark`] while it is in dark
	/// mode, and [`WindowAppearance::Light`] otherwise.
	///
	/// Every view is rendered again when it changes.
	#[must_use]
	pub fn appearance(&self) -> WindowAppearance {
		self.environment.appearance
	}

	pub(crate) fn environment(&self) -> &Environment {
		&self.environment
	}

	pub(crate) fn text_layouts(&self) -> &Arc<dyn TextLayouts> {
		&self.text_system.layouts
	}

	pub(crate) fn appearance_observers(&self) -> &SubscriberSet<(), AppearanceObserver> {
		&self.appearance_observers
	}

	/// Records what the host told of its view and its screen. A change renders every view again,
	/// and a change of the appearance or the locales tells the observers of it.
	pub(crate) fn set_environment(&mut self, environment: Environment, cx: &mut App) {
		if environment == self.environment {
			return;
		}
		let appearance_changed = environment.appearance != self.environment.appearance;
		let locales_changed = environment.locales != self.environment.locales;
		self.environment = environment;
		cx.windows[self.id()].refresh();
		if appearance_changed {
			let observers = self.appearance_observers.clone();
			observers.retain((), |observer| observer(self, cx));
		}
		if locales_changed {
			let observers = self.locale_observers.clone();
			observers.retain((), |observer| observer(self, cx));
		}
	}

	/// Paint the given `Path` in the canvas whose closures are running, over what they painted
	/// before it.
	///
	/// A gradient spans the bounds of the path, as GPUI's does, and is mixed in sRGB
	/// whatever color space it was given, and a pattern starts at their top left.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	pub fn paint_path(&mut self, path: Path, color: impl Into<Background>) {
		path.paint(&Brush::from(color.into()), "", self.drawing());
	}

	/// Invoke the given function with what it paints cut to the given content mask, inside any
	/// mask around it. A mask of `None` cuts nothing.
	///
	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	#[expect(
		clippy::needless_pass_by_value,
		reason = "GPUI's signature, which takes the mask"
	)]
	pub fn with_content_mask<R>(
		&mut self, mask: Option<ContentMask<Pixels>>, f: impl FnOnce(&mut Self) -> R,
	) -> R {
		let drawing = self.drawing();
		let Some(ContentMask { bounds }) = mask else {
			return f(self);
		};
		drawing.clip(&wire::ClipRect {
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
		});
		let result = f(self);
		self.drawing().end();
		result
	}

	/// Runs `paint` on a canvas `size` big, and returns what it drew.
	pub(crate) fn record(
		&mut self, size: Size<Pixels>, paint: impl FnOnce(Bounds<Pixels>, &mut Self, &mut App),
		cx: &mut App,
	) -> DisplayListBuf {
		let width = size.width.into();
		let height = size.height.into();
		self.drawing = Some(DisplayListBuf::new(width, height));
		paint(Bounds::new(Point::default(), size), self, cx);
		self.drawing
			.take()
			.expect("what a canvas draws is taken only once it is done")
	}

	/// Where the host loads the image of `source` from, for a canvas that draws it.
	pub(crate) fn locate_image(&self, source: &ImageSource) -> ImageLocation {
		self.embedded_images.location(source)
	}

	/// Holds `location` for the canvas being drawn, which draws an image from it.
	pub(crate) fn hold_canvas_image(&mut self, location: ImageLocation) {
		self.canvas_images.push(location);
	}

	/// Where the host loads the images from that the canvas drawn since the last call draws.
	pub(crate) fn take_canvas_images(&mut self) -> Vec<ImageLocation> {
		mem::take(&mut self.canvas_images)
	}

	/// # Panics
	///
	/// Panics outside of a canvas's closures.
	pub(crate) fn drawing(&mut self) -> &mut DisplayListBuf {
		self.drawing
			.as_mut()
			.expect("a window draws only in a canvas's closures")
	}

	pub(crate) fn focus_state(&self) -> &WindowFocus {
		&self.focus
	}

	pub(crate) fn focus_state_mut(&mut self) -> &mut WindowFocus {
		&mut self.focus
	}

	/// Records whether the host's window has input focus, and tells the activation observers if
	/// that changed.
	pub(crate) fn set_active(&mut self, active: bool, cx: &mut App) {
		if self.focus.set_active(active) {
			let observers = self.focus.activation_observers().clone();
			observers.retain((), |observer| observer(self, cx));
		}
	}

	/// Records where the Activity that shows the window is in its lifecycle, and tells the start and
	/// the resumption observers if that started or stopped, resumed or paused it.
	pub(crate) fn set_activity(&mut self, activity: ActivityState, cx: &mut App) {
		let was = mem::replace(&mut self.activity, activity);
		let mut changed = [
			(was.is_started() != activity.is_started()).then(|| self.start_observers.clone()),
			(was.is_resumed() != activity.is_resumed()).then(|| self.resumption_observers.clone()),
		];
		// Observers hear of a pause before a stop, as Android tells of them.
		if activity < was {
			changed.reverse();
		}
		for observers in changed.into_iter().flatten() {
			observers.retain((), |observer| observer(self, cx));
		}
	}

	/// Tells the focus listeners how focus moved since they were last told, and returns whether
	/// it had moved.
	pub(crate) fn dispatch_focus_event(&mut self, cx: &mut App) -> bool {
		let Some(FocusMove { event, lost }) = self.focus.take_move() else {
			return false;
		};
		if lost {
			let listeners = self.focus.lost_listeners().clone();
			listeners.retain((), |listener| listener(self, cx));
			self.focus.told_of_loss();
		}
		let listeners = self.focus.listeners().clone();
		listeners.retain((), |listener| listener(&event, self, cx));
		true
	}
}

impl TransformedDrawing for Window {
	fn with_transform<R>(&mut self, transform: Transform, f: impl FnOnce(&mut Self) -> R) -> R {
		let Transform {
			translation,
			rotation,
			scale,
			origin,
		} = transform;
		self.drawing().transform(&wire::Transform {
			translate_x: translation.x.into(),
			translate_y: translation.y.into(),
			rotation,
			scale_x: scale.width,
			scale_y: scale.height,
			origin_x: origin.x.into(),
			origin_y: origin.y.into(),
		});
		let result = f(self);
		self.drawing().end();
		result
	}
}

/// A rectangle to be rendered in a canvas at the given position and size.
/// Passed as an argument to [`Window::paint_quad`].
#[derive(Clone, Debug)]
pub struct PaintQuad {
	/// The bounds of the quad in the canvas.
	pub bounds: Bounds<Pixels>,
	/// The radii of the quad's corners.
	pub corner_radii: Corners<Pixels>,
	/// The background color of the quad.
	pub background: Background,
	/// The widths of the quad's borders.
	pub border_widths: Edges<Pixels>,
	/// The color of the quad's borders.
	pub border_color: Hsla,
	/// The style of the quad's borders.
	pub border_style: BorderStyle,
}

impl PaintQuad {
	/// Sets the corner radii of the quad.
	#[must_use]
	pub fn corner_radii(self, corner_radii: impl Into<Corners<Pixels>>) -> Self {
		PaintQuad {
			corner_radii: corner_radii.into(),
			..self
		}
	}

	/// Sets the border widths of the quad.
	#[must_use]
	pub fn border_widths(self, border_widths: impl Into<Edges<Pixels>>) -> Self {
		PaintQuad {
			border_widths: border_widths.into(),
			..self
		}
	}

	/// Sets the border color of the quad.
	#[must_use]
	pub fn border_color(self, border_color: impl Into<Hsla>) -> Self {
		PaintQuad {
			border_color: border_color.into(),
			..self
		}
	}

	/// Sets the background color of the quad.
	#[must_use]
	pub fn background(self, background: impl Into<Background>) -> Self {
		PaintQuad {
			background: background.into(),
			..self
		}
	}
}

fn quad_shadow(
	bounds: Bounds<Pixels>, corner_radii: Corners<Pixels>, shadow: &BoxShadow,
) -> wire::QuadShadow {
	wire::QuadShadow {
		x: bounds.origin.x.into(),
		y: bounds.origin.y.into(),
		width: bounds.size.width.into(),
		height: bounds.size.height.into(),
		top_left_radius: corner_radii.top_left.into(),
		top_right_radius: corner_radii.top_right.into(),
		bottom_right_radius: corner_radii.bottom_right.into(),
		bottom_left_radius: corner_radii.bottom_left.into(),
		color: rgba(shadow.color),
		offset_x: shadow.offset.x.into(),
		offset_y: shadow.offset.y.into(),
		blur: shadow.blur_radius.into(),
		spread: shadow.spread_radius.into(),
	}
}

/// Creates a quad with the given parameters.
pub fn quad(
	bounds: Bounds<Pixels>, corner_radii: impl Into<Corners<Pixels>>,
	background: impl Into<Background>, border_widths: impl Into<Edges<Pixels>>,
	border_color: impl Into<Hsla>, border_style: BorderStyle,
) -> PaintQuad {
	PaintQuad {
		bounds,
		corner_radii: corner_radii.into(),
		background: background.into(),
		border_widths: border_widths.into(),
		border_color: border_color.into(),
		border_style,
	}
}

/// Creates a filled quad with the given bounds and background color.
pub fn fill(bounds: impl Into<Bounds<Pixels>>, background: impl Into<Background>) -> PaintQuad {
	PaintQuad {
		bounds: bounds.into(),
		corner_radii: (0.).into(),
		background: background.into(),
		border_widths: (0.).into(),
		border_color: transparent_black(),
		border_style: BorderStyle::default(),
	}
}

/// Creates a rectangle outline with the given bounds, border color, and a 1px border width.
pub fn outline(
	bounds: impl Into<Bounds<Pixels>>, border_color: impl Into<Hsla>, border_style: BorderStyle,
) -> PaintQuad {
	PaintQuad {
		bounds: bounds.into(),
		corner_radii: (0.).into(),
		background: transparent_black().into(),
		border_widths: (1.).into(),
		border_color: border_color.into(),
		border_style,
	}
}

/// Moves focus from inside the elements of the nodes in `within` to inside those of the nodes in
/// `now`, each from the innermost out, and runs the focus-within listeners of the elements that
/// focus left and then of those it entered, as `targets` has them.
fn move_focus_within(
	within: &mut Vec<NodeId>, now: Vec<NodeId>, targets: &EventTargets, window: &mut Window,
	cx: &mut App,
) {
	let before = mem::replace(within, now);
	let left = before.iter().filter(|id| !within.contains(id));
	let entered = within.iter().rev().filter(|id| !before.contains(id));
	let moves = left
		.map(|&id| (id, false))
		.chain(entered.map(|&id| (id, true)));
	for (id, inside) in moves {
		let listeners = targets.focused_within(id);
		for listener in listeners
			.into_iter()
			.flat_map(|listeners| &listeners.focus_within)
		{
			listener.call(&inside, window, cx);
		}
	}
}

/// A window together with the tree the host shows for it.
///
/// The tree is beside the window and not in it, because updating the tree renders components,
/// which are given the window.
#[derive(Debug)]
pub(crate) struct Presentation {
	window: Window,
	tree: Tree,
	/// The node whose view the host last said has input focus, whether or not its element tracks a
	/// handle.
	focused_node: Option<NodeId>,
	/// The nodes with focus-within listeners that were last told that focus is inside them, from
	/// the innermost out.
	focus_within: Vec<NodeId>,
}

/// Whether [`Presentation::batch`] should emit a batch solely to flush deferred row deletions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlushDeletes {
	Defer,
	Flush,
}

/// What takes a host to the window as it was last rendered.
#[derive(Debug)]
pub(crate) struct Rendered {
	pub(crate) batch: Vec<u8>,
	/// The event targets of what the host shows until it applies `batch`, or `None` if they are
	/// the window's: the batch changes no node.
	pub(crate) shown: Option<EventTargets>,
	/// Whether `batch` moves input focus, so that where the host has it until it applies the
	/// batch is not where the app has it.
	pub(crate) moves_focus: bool,
	/// Whether `batch` has the host drop its tree and attach again.
	pub(crate) attaches_again: bool,
}

impl Presentation {
	pub(crate) fn new(window: Window) -> Self {
		Self {
			window,
			tree: Tree::new(),
			focused_node: None,
			focus_within: Vec::new(),
		}
	}

	pub(crate) fn window_mut(&mut self) -> &mut Window {
		&mut self.window
	}

	pub(crate) fn is_removed(&self) -> bool {
		self.window.removed
	}

	/// The root of the tree that a host shows of the window, or `None` before its first render.
	pub(crate) fn tree_root(&self) -> Option<NodeId> {
		self.tree.root()
	}

	/// The window, and the event targets of it as it was last rendered.
	pub(crate) fn window_and_event_targets(&mut self) -> (&mut Window, &EventTargets) {
		(&mut self.window, self.tree.event_targets())
	}

	/// Whether the window is to be rendered again, as a view gave it another rem size or prompt as it
	/// was rendered.
	pub(crate) fn renders_again(&self) -> bool {
		self.window.rem_size.has_changed() || self.window.prompts.has_changed()
	}

	/// Whether focus, window activation, the rem size or the prompt that the app renders changed
	/// since the last render.
	pub(crate) fn window_changed(&self) -> bool {
		let Window {
			focus,
			rem_size,
			prompts,
			..
		} = &self.window;
		focus.has_changed() || rem_size.has_changed() || prompts.has_changed()
	}

	/// Whether an element of the window has focus, as far as the app knows.
	pub(crate) fn has_focus(&self) -> bool {
		self.focused_node.is_some() || self.window.focus.target().is_some()
	}

	/// The node that a key reaches first.
	pub(crate) fn focused_key_node(&self) -> Option<NodeId> {
		self.key_node(self.window.focus.target())
	}

	/// The node that a key reaches first while `focus` is the handle that has focus: that of the element
	/// that tracks it, or the one that the host has focused, or else the window's outermost. A node that
	/// no event reaches is passed over.
	pub(crate) fn key_node(&self, focus: Option<&WeakFocusHandle>) -> Option<NodeId> {
		let targets = self.tree.event_targets();
		let tracking = focus.and_then(|handle| targets.node_tracking(handle));
		let nodes = [tracking, self.focused_node, self.tree.root()];
		let mut nodes = nodes.into_iter().flatten();
		nodes.find(|node| targets.contains(*node))
	}

	/// The tree, for what a host tells of its views to be recorded in.
	pub(crate) fn tree_mut(&mut self) -> &mut Tree {
		&mut self.tree
	}

	/// Records that the host has input focus on the view of `node`, or on none of its views, as it is
	/// `elsewhere` or nothing has it, unless the app has moved focus since and has yet to tell the
	/// host, and runs the focus-within listeners of the elements that focus left and then of those it entered, as
	/// `shown` has them, the event targets of what the host shows, or the window's if `None`.
	///
	/// The handle that has focus is the one the element of `node` tracks as the window was last
	/// rendered, even if the host has yet to apply that render: once it does, the view of `node`
	/// shows that element, or is gone and has no focus.
	pub(crate) fn focus_moved_on_host(
		&mut self, node: Option<NodeId>, elsewhere: bool, shown: Option<&EventTargets>,
		cx: &mut App,
	) {
		let Self {
			window,
			tree,
			focused_node,
			focus_within,
		} = self;
		let rendered = tree.event_targets();
		let had_focus = mem::replace(focused_node, node).is_some_and(|had| rendered.contains(had));
		let focused = match node {
			Some(node) => {
				(rendered.focus_handle(node)).map_or(Focused::Untracked, Focused::Tracked)
			}
			None if had_focus && !elsewhere => Focused::Nothing,
			None => Focused::Untracked,
		};
		window.focus.moved_on_host(focused);
		let targets = shown.unwrap_or(tree.event_targets());
		move_focus_within(
			focus_within,
			targets.focus_within(node),
			targets,
			window,
			cx,
		);
	}

	/// Records that the host is gone, and with it the focus it had, which no host tells the
	/// elements it was inside of leaving them, so their focus-within listeners are run here.
	pub(crate) fn host_detached(&mut self, cx: &mut App) {
		let Self {
			window,
			tree,
			focused_node,
			focus_within,
		} = self;
		*focused_node = None;
		tree.values_mut().detached(cx);
		move_focus_within(focus_within, Vec::new(), tree.event_targets(), window, cx);
	}

	/// Records in the tree where the host has the list `node`, and tells the scroll handler of
	/// the state that the list shows.
	pub(crate) fn list_scrolled(&mut self, cx: &mut App, node: NodeId, scrolled: ListScrolled) {
		let Self { window, tree, .. } = self;
		if let Some((state, event)) = tree.list_scrolled(node, scrolled) {
			state.scrolled(&event, window, cx);
		}
	}

	/// Records in the tree which rows the host wants of the list `node`.
	pub(crate) fn list_range(&mut self, node: NodeId, version: u32, wanted: Range<u32>) {
		self.tree.list_range(node, version, wanted);
	}

	/// Records in the tree that the host released `row` of the list `node`.
	pub(crate) fn row_released(&mut self, cx: &mut App, node: NodeId, row: NodeId) {
		let Self { window, tree, .. } = self;
		tree.row_released(node, row, window, cx);
	}

	pub(crate) fn has_deferred_deletes(&self) -> bool {
		self.tree.has_deferred_deletes()
	}

	/// Renders the views that are out of date if the window was invalidated or focus changed, and
	/// returns the batch that takes a host from `base` to what was rendered, with the texts of the
	/// live texts its nodes show as they now are, scrolls what a handle was asked to, moves focus,
	/// gives the system bars the icons the app gave them, and finishes the Activity if the app
	/// asked to, unless the host has just attached: the Activity that the app asked to finish is
	/// then gone. Returns `None` if the host already shows all of it.
	///
	/// The batch focuses the view of the element that tracks the focused handle when the app
	/// moved focus, when that element has a view the host has not focused, and when the host has
	/// no views yet. When the app moved focus to a handle that no element tracks, or blurred the
	/// window, the batch takes focus from every view. A host with no views yet has none focused
	/// until a batch focuses one, so when no element tracks the focused handle, nothing has focus.
	pub(crate) fn batch(
		&mut self, cx: &mut App, header: Header, base: Base, flush_deletes: FlushDeletes,
	) -> Option<Rendered> {
		let Self { window, tree, .. } = self;
		let state = &mut cx.windows[window.id()];
		let rem_size_changed = window.rem_size.take_changed();
		if window.prompts.take_changed() || rem_size_changed {
			state.refresh();
		}
		for view in tree.views_to_render() {
			state
				.notified
				.entry(view)
				.or_insert(NotifySource::ListOrScroll);
			state.render_state = RenderState::Invalidated;
		}
		let focus_changed = window.focus.take_changed();
		if focus_changed {
			state.render_state = RenderState::Invalidated;
		}
		let render_state = state.render_state;
		if base == Base::Nothing {
			window.frames.attached();
		}
		let should_flush_deletes = tree.has_urgent_deletes()
			|| (flush_deletes == FlushDeletes::Flush && tree.has_deferred_deletes());
		if base == Base::LastBatch
			&& render_state == RenderState::UpToDate
			&& !tree.has_dirty_lists()
			&& !should_flush_deletes
			&& !tree.has_scroll_requests()
			&& !tree.has_refreshes_to_answer()
			&& !tree.values_mut().has_changes(cx)
			&& !tree.has_live_text_changes(cx)
			&& !window.focus.has_request()
			&& window.activity_commands.is_empty()
			&& !window.system_bars.changed(window.environment.appearance)
			&& !window.frames.asks_frame()
			&& !window.frames.asks_drawn()
		{
			window.frames.batched();
			return None;
		}
		let tracking = |window: &Window, tree: &Tree| {
			let handle = window.focus.target()?;
			tree.event_targets().node_tracking(handle)
		};
		let tracked_before = tracking(window, tree);
		let fresh = tree.root().is_none() && render_state.is_invalidated();
		let mut writer = BatchWriter::new(Vec::new(), header);
		let mut shown = render_tree(
			window,
			tree,
			cx,
			render_state,
			focus_changed,
			base,
			&mut writer,
		);
		tree.write_live_texts(&mut writer, cx);
		tree.write_pending_deletes(&mut writer);
		window.frames.batched();
		if base == Base::Nothing {
			if !fresh {
				// The ops so far change a tree this host does not have. The ops that build the tree
				// as it now is take their place, and this host has no view to touch until it applies
				// them.
				writer = BatchWriter::new(writer.finish(), header);
				tree.snapshot(&mut writer, cx);
			}
			shown = Some(EventTargets::default());
		}
		tree.take_scroll_requests(&mut writer);
		tree.answer_refreshes(&mut writer);
		tree.values_mut().write_changes(&mut writer, cx);
		let requested = window.focus.take_request();
		let tracked = tracking(window, tree);
		let moves_focus = match tracked {
			Some(node) if requested || base == Base::Nothing || tracked != tracked_before => {
				writer.focus(node);
				true
			}
			None if requested => {
				writer.blur(tree.root().expect("a window that was rendered has a root"));
				true
			}
			None if base == Base::Nothing => {
				window.focus.moved_on_host(Focused::Nothing);
				false
			}
			_ => false,
		};
		let root = tree.root().expect("a window that was rendered has a root");
		window.frames.write(&mut writer, root);
		window
			.system_bars
			.write(&mut writer, root, base, window.environment.appearance);
		window.activity_commands.write(&mut writer, root, base);
		(!writer.is_empty()).then(|| Rendered {
			batch: writer.finish(),
			shown,
			moves_focus,
			attaches_again: false,
		})
	}
}

fn render_tree(
	window: &mut Window, tree: &mut Tree, cx: &mut App, render_state: RenderState,
	focus_changed: bool, base: Base, writer: &mut BatchWriter,
) -> Option<EventTargets> {
	if render_state.is_invalidated() {
		let _section = TraceSection::begin(c"gpui:render");
		cx.windows[window.id()].render_state = RenderState::Rendering;
		cx.renders.clear();
		// The handle is the element's own, as a view's is that a render puts in its tree.
		let shown = tree.update(window.root(), window, cx, writer, focus_changed, base);
		window
			.focus
			.rendered(tree.event_targets().focusables(), tree.tab_order());
		cx.keys
			.rendered(window.id(), tree.event_targets().listen_to_keys());
		let state = &mut cx.windows[window.id()];
		state.notified.clear();
		state.render_state = RenderState::UpToDate;
		Some(shown)
	} else if tree.has_dirty_lists() {
		let _section = TraceSection::begin(c"gpui:render");
		cx.windows[window.id()].render_state = RenderState::Rendering;
		cx.renders.clear();
		let delta = tree.update_lists(window, cx, writer);
		if delta.focus_changed {
			window
				.focus
				.rendered(tree.event_targets().focusables(), tree.tab_order());
		}
		if delta.keys_changed {
			cx.keys
				.rendered(window.id(), tree.event_targets().listen_to_keys());
		}
		let state = &mut cx.windows[window.id()];
		state.notified.clear();
		state.render_state = RenderState::UpToDate;
		delta.shown
	} else {
		None
	}
}
