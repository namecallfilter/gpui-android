// Adapted from gpui 0.3.0, `src/gpui.rs` and `src/app.rs`: `AppContext`, `BorrowAppContext`,
// `EventEmitter`, `Effect` and how each one is applied, the callback aliases,
// `App::observe`, `subscribe`, `observe_release`, `observe_release_in`, `with_window`,
// `ensure_window`, `defer`, `notify`, the globals,
// `release_dropped_entities`, `foreground_executor`, `background_executor`, `asset_source`,
// `to_async`, `spawn`, `stop_propagation`, `propagate` and `focus_handle`, and the signatures of
// `App::open_window`, `write_to_clipboard`, `read_from_clipboard`, `open_url`, `bind_keys`,
// `clear_key_bindings`, `on_action`, `build_action` and `dispatch_action`. The window, the
// dispatch of a click and the number of effects a turn runs are written for this engine.

mod async_context;
mod context;
mod entity_map;
mod visual_context;
mod windows;

use std::any::{Any, TypeId, type_name};
use std::borrow::BorrowMut;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::ops::Range;
use std::panic::Location;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail};
pub use async_context::{AsyncApp, AsyncWindowContext};
pub use context::Context;
use entity_map::{Accessed, EntityMap};
pub use entity_map::{AnyEntity, AnyWeakEntity, Entity, EntityId, WeakEntity};
use gpui_android_wire::{BatchSeq, BatchWriter, Header, ImageLoad, NodeId, PointerPhase, ValueId};
use gpui_util::collections::{FxHashMap, FxHashSet};
use slotmap::SecondaryMap;
pub use visual_context::VisualContext;
pub(crate) use windows::RenderState;
pub use windows::WindowId;
use windows::{AppWindow, WindowSlot, Windows};

use crate::android::{
	ActivityState, AppExt, AppMethods, BackEvent, Base, ChosenAction, Clipboard, ContentFiles,
	CustomAction, DismissAction, DoubleTapEvent, DragEnded, DragReleased, Environment, FrameIds,
	HostMethod, HostRequests, ImageLoadEvent, ListScrollState, LongPressEvent, Notifier,
	NotifySource, OpenUrl, PointerEvent, RangeAction, ReceivedContent, RefreshEvent, ReorderEvent,
	ReportedMetrics, SelectionLayout, SetFullscreen, Settled, TextReport, ValueIds, ViewRender,
};
use crate::element::index;
use crate::event_targets::EventTargets;
use crate::image_location::EmbeddedImages;
use crate::key_dispatch::{self, KeyDispatch, OfferedKey};
use crate::listeners::{ElementListener, LayoutSpace};
use crate::subscription::SubscriberSet;
use crate::svg_renderer::SvgRenderer;
use crate::tree::{ListScrolled, Tree};
use crate::window::{FlushDeletes, Presentation, PromptBuilder, Rendered};
use crate::{
	Action, ActionBuildError, AnyView, AnyWindowHandle, AssetSource, BackgroundExecutor, Bounds,
	ClickEvent, ClipboardItem, FocusHandle, ForegroundExecutor, Global, KeyBinding, KeyUpEvent,
	Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, OperatingSystem, Pixels,
	PlatformInfo, PlatformTarget, Point, PromptButton, PromptHandle, PromptLevel, Render,
	RenderablePromptHandle, Result, SharedString, Subscription, Task, TaskExt as _, TextSystem,
	WeakFocusHandle, Window, WindowHandle, WindowOptions, action,
};

/// The effects one turn flushes before it leaves the rest to the next turn, so that effects that
/// keep causing effects cannot keep the app from the host's events.
const EFFECTS_PER_TURN: usize = 100_000;

type Handler = Box<dyn FnMut(&mut App) -> bool + 'static>;
type Listener = Box<dyn FnMut(&dyn Any, &mut App) -> bool + 'static>;
type ReleaseListener = Box<dyn FnOnce(&mut dyn Any, &mut App) + 'static>;

/// The context trait, allows the different contexts in GPUI to be used
/// interchangeably for certain operations.
pub trait AppContext {
	/// Create a new entity in the app context.
	#[expect(
		clippy::new_ret_no_self,
		clippy::wrong_self_convention,
		reason = "`App::new` is an ubiquitous function for creating entities"
	)]
	fn new<T: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T>;

	/// Update a entity in the app context.
	#[track_caller]
	fn update_entity<T, R>(
		&mut self, handle: &Entity<T>, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> R
	where
		T: 'static;

	/// Read a entity from the app context.
	fn read_entity<T, R>(&self, handle: &Entity<T>, read: impl FnOnce(&T, &App) -> R) -> R
	where
		T: 'static;

	/// Spawn a future on a background thread.
	fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
	where
		R: Send + 'static;

	/// Updates the window that `window` is a handle of, given its root view.
	///
	/// # Errors
	///
	/// Fails if the app has removed the window, or the window is being updated: this is called
	/// from inside its own listener, render or update.
	fn update_window<R>(
		&mut self, window: AnyWindowHandle,
		update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
	) -> Result<R>;

	/// Run `f` against the entity's *current* window. Returns `None` if the entity has no current
	/// window or that window is unavailable. See [`App::with_window`] for which window that is.
	fn with_window<R>(
		&mut self, entity_id: EntityId, f: impl FnOnce(&mut Window, &mut App) -> R,
	) -> Option<R>;
}

/// A trait for tying together the types of a GPUI entity and the events it can
/// emit.
pub trait EventEmitter<E: Any>: 'static {}

/// A helper trait for auto-implementing certain methods on contexts that
/// can be used interchangeably.
pub trait BorrowAppContext {
	/// Set a global value on the context.
	fn set_global<T: Global>(&mut self, global: T);

	/// Updates the global state of the given type.
	///
	/// The global is out of the app while `f` runs, so `f` finds no global of that type there.
	///
	/// # Panics
	///
	/// Panics if a global for that type has not been assigned, or is already being updated.
	fn update_global<G, R>(&mut self, f: impl FnOnce(&mut G, &mut Self) -> R) -> R
	where
		G: Global;

	/// Updates the global state of the given type, creating a default if it didn't exist before.
	fn update_default_global<G, R>(&mut self, f: impl FnOnce(&mut G, &mut Self) -> R) -> R
	where
		G: Global + Default;
}

impl<C> BorrowAppContext for C
where
	C: BorrowMut<App>,
{
	fn set_global<G: Global>(&mut self, global: G) {
		self.borrow_mut().set_global(global);
	}

	#[track_caller]
	fn update_global<G, R>(&mut self, f: impl FnOnce(&mut G, &mut Self) -> R) -> R
	where
		G: Global,
	{
		// `f` needs `&mut G` and `&mut Self` at once, so the global leaves the app while it runs.
		// Meanwhile the app has no global of that type: `global`, `global_mut`, `remove_global`
		// and `update_global` panic with a message that names it, `try_global` returns `None`,
		// and a value that `f` assigns is replaced by the one it was given.
		let mut global: Box<G> = self.borrow_mut().lease_global();
		let result = f(&mut global, self);
		self.borrow_mut().end_global_lease(global);
		result
	}

	fn update_default_global<G, R>(&mut self, f: impl FnOnce(&mut G, &mut Self) -> R) -> R
	where
		G: Global + Default,
	{
		self.borrow_mut().default_global::<G>();
		self.update_global(f)
	}
}

/// Contains the state of the full application, and passed as a reference to a variety of
/// callbacks.
///
/// It lives on the app's thread and cannot be sent to another:
///
/// ```compile_fail,E0277
/// fn assert_send<T: Send>() {}
/// assert_send::<gpui::App>();
/// ```
pub struct App {
	/// The cell the engine keeps this app in, for the futures that reach it through an
	/// [`AsyncApp`].
	this: Weak<RefCell<App>>,
	background_executor: BackgroundExecutor,
	foreground_executor: ForegroundExecutor,
	asset_source: Arc<dyn AssetSource>,
	text_system: Arc<TextSystem>,
	pub(crate) clipboard: Box<dyn Clipboard>,
	pub(crate) content_files: Arc<dyn ContentFiles>,
	svg_renderer: SvgRenderer,
	pub(crate) embedded_images: Rc<EmbeddedImages>,
	entities: EntityMap,
	pub(crate) windows: Windows,
	/// The window that each entity was last rendered in, or was created in. The app can have removed
	/// it since.
	window_by_entity: SecondaryMap<EntityId, AnyWindowHandle>,
	/// The window that the code that runs now was given, the innermost if it was given several.
	updating_window: Option<AnyWindowHandle>,
	/// What builds the prompts of the app, or `None` while Android shows them.
	pub(crate) prompt_builder: Option<PromptBuilder>,
	/// Whether the host was last told to hide the system bars.
	told_fullscreen: bool,
	/// The effect whose handlers are running.
	notifier: Notifier,
	/// The views that the last render of a window rendered, in the order it rendered them.
	pub(crate) renders: Vec<ViewRender>,
	pub(crate) debugging: Debugging,
	/// Whether the event being dispatched goes on to the listeners of the next element out.
	pub(crate) propagate_event: bool,
	pub(crate) keys: KeyDispatch,
	pending_effects: VecDeque<Effect>,
	/// The entities that have a `Notify` effect pending.
	pending_notifications: FxHashSet<EntityId>,
	observers: SubscriberSet<EntityId, Handler>,
	event_listeners: SubscriberSet<EntityId, (TypeId, Listener)>,
	release_listeners: SubscriberSet<EntityId, ReleaseListener>,
	globals_by_type: FxHashMap<TypeId, Box<dyn Any>>,
	/// The types of the globals that have a `NotifyGlobalObservers` effect pending.
	pending_global_notifications: FxHashSet<TypeId>,
	global_observers: SubscriberSet<TypeId, Handler>,
	pub(crate) value_ids: ValueIds,
	pub(crate) frame_ids: FrameIds,
	pub(crate) host_requests: HostRequests,
	pub(crate) methods: AppMethods,
}

/// What a turn does once its handlers have returned and no entity is being updated.
enum Effect {
	Notify {
		emitter: EntityId,
	},
	Emit {
		emitter: EntityId,
		event_type: TypeId,
		event: Box<dyn Any>,
	},
	NotifyGlobalObservers {
		global_type: TypeId,
		global_name: &'static str,
	},
	Defer {
		callback: Box<dyn FnOnce(&mut App) + 'static>,
	},
}

/// What the app tells a developer of what it does.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Debugging {
	/// Whether each view is logged as it is rendered.
	pub(crate) log_renders: bool,
	/// Whether each node tells the host what a developer knows it by.
	pub(crate) name_nodes: bool,
}

impl App {
	/// `this` is the cell that the caller puts the app in.
	pub(crate) fn new_app(
		this: Weak<RefCell<App>>, foreground_executor: ForegroundExecutor,
		asset_source: Arc<dyn AssetSource>, text_system: Arc<TextSystem>,
		clipboard: Box<dyn Clipboard>, content_files: Arc<dyn ContentFiles>,
	) -> Self {
		Self {
			this,
			background_executor: BackgroundExecutor::new(),
			foreground_executor,
			svg_renderer: SvgRenderer::new(Arc::clone(&asset_source)),
			embedded_images: Rc::new(EmbeddedImages::new(Arc::clone(&asset_source))),
			asset_source,
			text_system,
			clipboard,
			content_files,
			entities: EntityMap::new(),
			windows: Windows::default(),
			window_by_entity: SecondaryMap::new(),
			updating_window: None,
			prompt_builder: None,
			told_fullscreen: false,
			notifier: Notifier::default(),
			renders: Vec::new(),
			debugging: Debugging {
				log_renders: false,
				name_nodes: cfg!(debug_assertions),
			},
			propagate_event: true,
			keys: KeyDispatch::default(),
			pending_effects: VecDeque::new(),
			pending_notifications: FxHashSet::default(),
			observers: SubscriberSet::new(),
			event_listeners: SubscriberSet::new(),
			release_listeners: SubscriberSet::new(),
			globals_by_type: FxHashMap::default(),
			pending_global_notifications: FxHashSet::default(),
			global_observers: SubscriberSet::new(),
			value_ids: ValueIds::default(),
			frame_ids: FrameIds::default(),
			host_requests: HostRequests::default(),
			methods: AppMethods::default(),
		}
	}

	/// Opens a new window with the root view returned by the given function.
	/// The function is invoked with a `Window`, which can be used to interact with window-specific
	/// functionality.
	///
	/// The window is shown by the host's view that asks for the one called
	/// [`WindowOptions::name`], and is rendered once there is one. An app can have several windows
	/// open at once, each in a view of its own, and each stays open until the app
	/// [removes](Window::remove_window) it.
	///
	/// # Errors
	///
	/// Fails if a window with that name is already open.
	pub fn open_window<V: Render>(
		&mut self, options: WindowOptions,
		build_root_view: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
	) -> anyhow::Result<WindowHandle<V>> {
		let WindowOptions { name } = options;
		let id = self.windows.named(name.as_ref());
		let state = &mut self.windows[id];
		if !matches!(state.slot, WindowSlot::Closed) {
			match name {
				Some(name) => bail!("the app already has a window called {name:?}"),
				None => bail!("the app already has a window with no name"),
			}
		}
		// The slot is `Leased` while `build_root_view` runs, so an `open_window` call for the same
		// name inside it gets the error above.
		state.slot = WindowSlot::Leased;
		state.opened = state.opened.wrapping_add(1);
		let handle = AnyWindowHandle::new(id, state.opened, TypeId::of::<V>());
		let mut window = Window::new(
			handle,
			state.active,
			state.environment.clone(),
			Arc::clone(&self.text_system),
			Rc::clone(&self.embedded_images),
		);
		window.activity = state.activity;
		let root_view = self.with_updating_window(handle, |cx| build_root_view(&mut window, cx));
		self.entities.assert_valid_context(&root_view);
		self.window_by_entity.insert(root_view.entity_id(), handle);
		window.set_root(AnyView::from(root_view));
		let state = &mut self.windows[id];
		state.handle = Some(handle);
		state.render_state = RenderState::Invalidated;
		self.put_back(id, Box::new(Presentation::new(window)));
		Ok(WindowHandle::new(handle))
	}

	/// The windows that the app has open.
	#[must_use]
	pub fn windows(&self) -> Vec<AnyWindowHandle> {
		self.windows
			.iter()
			.filter_map(|window| window.handle)
			.collect()
	}

	/// The open window that has input focus: the one with a focused element in an Android window
	/// that has it, or else the first that is in such a window, or else the first. Returns `None`
	/// if the app has no window open.
	#[must_use]
	pub fn active_window(&self) -> Option<AnyWindowHandle> {
		self.windows.active().and_then(|id| self.windows[id].handle)
	}

	/// Whether the window that `handle` is of is open: the app has not removed it.
	pub(crate) fn has_window(&self, handle: AnyWindowHandle) -> bool {
		self.windows[handle.window_id()].handle == Some(handle)
	}

	/// Run `f` against the entity's *current* window: the one that last rendered a view that
	/// accessed the entity, or its creation window if it has yet to be rendered. Once that window is
	/// closed it is another that has rendered such a view. Returns `None` if there is none, or if it
	/// is being updated already.
	pub fn with_window<R>(
		&mut self, entity_id: EntityId, f: impl FnOnce(&mut Window, &mut App) -> R,
	) -> Option<R> {
		let last = *self.window_by_entity.get(entity_id)?;
		let window = if self.has_window(last) {
			last
		} else {
			self.windows.tracking(entity_id)?
		};
		self.update_window(window, |_, window, cx| f(window, cx))
			.ok()
	}

	/// Makes `window` the entity's current window, unless it has one that is open.
	fn ensure_window(&mut self, entity_id: EntityId, window: AnyWindowHandle) {
		let current = self.window_by_entity.get(entity_id);
		if !current.is_some_and(|current| self.has_window(*current)) {
			self.window_by_entity.insert(entity_id, window);
		}
	}

	/// Runs `f`, which is given `window` beside the app, so that the entities it creates are of it.
	fn with_updating_window<R>(
		&mut self, window: AnyWindowHandle, f: impl FnOnce(&mut Self) -> R,
	) -> R {
		let outer = self.updating_window.replace(window);
		let result = f(self);
		self.updating_window = outer;
		result
	}

	/// Arrange a callback to be invoked when the given entity calls `notify` on its respective
	/// context.
	pub fn observe<W>(
		&mut self, entity: &Entity<W>, mut on_notify: impl FnMut(Entity<W>, &mut App) + 'static,
	) -> Subscription
	where
		W: 'static,
	{
		self.observe_internal(entity, move |e, cx| {
			on_notify(e, cx);
			true
		})
	}

	fn observe_internal<W>(
		&mut self, entity: &Entity<W>,
		mut on_notify: impl FnMut(Entity<W>, &mut App) -> bool + 'static,
	) -> Subscription
	where
		W: 'static,
	{
		let handle = entity.downgrade();
		let (subscription, activate) = self.observers.insert_pending(
			entity.entity_id(),
			Box::new(move |cx| handle.upgrade().is_some_and(|entity| on_notify(entity, cx))),
		);
		self.defer(move |_| activate());
		subscription
	}

	/// Arrange for the given callback to be invoked whenever the given entity emits an event of a
	/// given type. The callback is provided a handle to the emitting entity and a reference to the
	/// emitted event.
	pub fn subscribe<T, Event>(
		&mut self, entity: &Entity<T>,
		mut on_event: impl FnMut(Entity<T>, &Event, &mut App) + 'static,
	) -> Subscription
	where
		T: 'static + EventEmitter<Event>,
		Event: 'static,
	{
		self.subscribe_internal(entity, move |entity, event, cx| {
			on_event(entity, event, cx);
			true
		})
	}

	fn subscribe_internal<T, Evt>(
		&mut self, entity: &Entity<T>,
		mut on_event: impl FnMut(Entity<T>, &Evt, &mut App) -> bool + 'static,
	) -> Subscription
	where
		T: 'static + EventEmitter<Evt>,
		Evt: 'static,
	{
		let handle = entity.downgrade();
		let (subscription, activate) = self.event_listeners.insert_pending(
			entity.entity_id(),
			(
				TypeId::of::<Evt>(),
				Box::new(move |event, cx| {
					let event: &Evt = event.downcast_ref().expect(
						"a listener is called only with events of the type it is stored under",
					);
					handle
						.upgrade()
						.is_some_and(|entity| on_event(entity, event, cx))
				}),
			),
		);
		self.defer(move |_| activate());
		subscription
	}

	/// Observe the release of a entity. The callback is invoked after the entity
	/// has no more strong references but before it has been dropped.
	pub fn observe_release<T>(
		&self, handle: &Entity<T>, on_release: impl FnOnce(&mut T, &mut App) + 'static,
	) -> Subscription
	where
		T: 'static,
	{
		self.new_release_listener(handle.entity_id(), on_release)
	}

	/// Observe the release of a entity. The callback is invoked after the entity
	/// has no more strong references but before it has been dropped.
	///
	/// It is not invoked if the app has removed the window by then.
	pub fn observe_release_in<T: 'static>(
		&self, handle: &Entity<T>, window: &Window,
		on_release: impl FnOnce(&mut T, &mut Window, &mut App) + 'static,
	) -> Subscription {
		let window = window.window_handle();
		self.observe_release(handle, move |entity, cx| {
			_ = window.update(cx, |_, window, cx| on_release(entity, window, cx));
		})
	}

	fn new_release_listener<T: 'static>(
		&self, entity_id: EntityId, on_release: impl FnOnce(&mut T, &mut App) + 'static,
	) -> Subscription {
		self.release_listeners.insert(
			entity_id,
			Box::new(move |entity, cx| {
				let entity = entity
					.downcast_mut()
					.expect("a release listener is called only with the entity it is stored under");
				on_release(entity, cx);
			}),
		)
	}

	/// Schedules the given function to be run at the end of the current effect cycle, allowing
	/// entities that are currently on the stack to be returned to the app.
	pub fn defer(&mut self, f: impl FnOnce(&mut App) + 'static) {
		self.pending_effects.push_back(Effect::Defer {
			callback: Box::new(f),
		});
	}

	/// Accessor for the application's asset source, which is the one given to
	/// [`Application::with_assets`](crate::Application::with_assets), or `()`, which has no
	/// assets.
	#[must_use]
	pub fn asset_source(&self) -> &Arc<dyn AssetSource> {
		&self.asset_source
	}

	/// Returns the text system, which adds the fonts that text can be drawn in.
	#[must_use]
	pub fn text_system(&self) -> &Arc<TextSystem> {
		&self.text_system
	}

	/// Returns the host OS and application target reported by the backend.
	///
	/// The OS is Android in the headless tests too, which run the app as its host would.
	#[must_use]
	pub const fn platform_info(&self) -> PlatformInfo {
		PlatformInfo {
			os: OperatingSystem::Android,
			target: PlatformTarget::Native,
		}
	}

	/// Writes data to the platform clipboard.
	///
	/// Text that Android does not take, as it takes none of about a megabyte or more, is logged and
	/// leaves the clipboard as it was.
	pub fn write_to_clipboard(&self, item: ClipboardItem) {
		self.clipboard.write(item);
	}

	/// Reads data from the platform clipboard.
	///
	/// Returns `None` if there is no text on it, and while the app's window has no input focus, as
	/// Android lets no app read the clipboard then.
	#[must_use]
	pub fn read_from_clipboard(&self) -> Option<ClipboardItem> {
		self.clipboard.read()
	}

	/// Set the prompt renderer for GPUI. This will replace the default or platform specific
	/// prompts with this custom implementation.
	///
	/// The view that `renderer` returns is shown as large as the window and over everything else in
	/// it, which takes no input meanwhile.
	pub fn set_prompt_builder(
		&mut self,
		renderer: impl Fn(
			PromptLevel,
			&str,
			Option<&str>,
			&[PromptButton],
			PromptHandle,
			&mut Window,
			&mut Self,
		) -> RenderablePromptHandle
		+ 'static,
	) {
		self.prompt_builder = Some(Rc::new(renderer));
	}

	/// Reset the prompt builder to the default implementation, which shows a dialog of Android's.
	pub fn reset_prompt_builder(&mut self) {
		self.prompt_builder = None;
	}

	/// Directs the platform's default browser to open the given URL.
	///
	/// It opens once the turn that this is called in ends, in the app that Android has for it, which
	/// for a `mailto:` one is an app for mail. One that does not open is logged.
	#[track_caller]
	pub fn open_url(&self, url: &str) {
		self.tell_host(&OpenUrl { url });
	}

	/// Calls `method` and logs why it failed if it does.
	#[track_caller]
	pub(crate) fn tell_host(&self, method: &impl HostMethod<Output = ()>) {
		self.foreground_executor
			.spawn(self.call_host(method))
			.detach_and_log_err(self);
	}

	/// Has the host hide the system bars if a window on screen is fullscreen and show them if none is,
	/// if that changed. While no window's Activity is resumed they stay as they are until the app
	/// toggles one: the windows of an Activity that comes or goes start and stop one by one, but all
	/// of them before it is resumed and after it is paused.
	pub(crate) fn tell_fullscreen(&mut self) {
		let is_resumed = |window: &AppWindow| window.activity.is_resumed();
		let is_on_screen = |window: &AppWindow| window.activity.is_started();
		let any_resumed = self.windows.iter().any(is_resumed);
		let any_on_screen = self.windows.iter().any(is_on_screen);
		let mut toggled = false;
		let mut fullscreen = false;
		for state in self.windows.iter_mut() {
			let counts = !any_on_screen || is_on_screen(state);
			if let WindowSlot::Open(presentation) = &mut state.slot {
				let window = presentation.window_mut();
				toggled |= mem::take(&mut window.fullscreen_toggled);
				fullscreen |= counts && window.is_fullscreen();
			}
		}
		if fullscreen != self.told_fullscreen && (toggled || any_resumed) {
			self.told_fullscreen = fullscreen;
			self.tell_host(&SetFullscreen { fullscreen });
		}
	}

	/// Returns the text of the SVG asset at `path`, as [`SvgRenderer::document`] says.
	pub(crate) fn svg_document(&mut self, path: SharedString) -> Option<SharedString> {
		self.svg_renderer.document(path)
	}

	/// Tell GPUI that an entity has changed and observers of it should be notified.
	///
	/// At the end of the turn each window renders again the views that read or updated the entity
	/// when they were last rendered, a view's own entity being one it updates. The other views
	/// keep what they show.
	///
	/// A call made while a window is rendering tells no observer and is followed by no other
	/// render of that window. There it reaches only the views that this render has yet to come to,
	/// so a view that updates a view inside it while rendering shows that view as the update left
	/// it.
	#[track_caller]
	pub fn notify(&mut self, entity_id: EntityId) {
		self.notify_from(entity_id, self.notifier.source(Location::caller()));
	}

	/// Does what [`notify`](Self::notify) does, with `source` as what notified the entity.
	pub(crate) fn notify_from(&mut self, entity_id: EntityId, source: NotifySource) {
		for window in self.windows.iter_mut() {
			window.notify(entity_id, source);
		}
		let mut windows = self.windows.iter();
		if windows.any(|window| window.render_state == RenderState::Rendering) {
			return;
		}
		if self.pending_notifications.insert(entity_id) {
			self.pending_effects
				.push_back(Effect::Notify { emitter: entity_id });
		}
	}

	/// Puts every view that the windows show out of date, so that the end of the turn renders
	/// them all again. No observer is told.
	pub fn refresh_windows(&mut self) {
		for window in self.windows.iter_mut() {
			window.refresh();
		}
	}

	/// Check whether a global of the given type has been assigned.
	#[must_use]
	pub fn has_global<G: Global>(&self) -> bool {
		self.globals_by_type.contains_key(&TypeId::of::<G>())
	}

	/// Access the global of the given type.
	///
	/// # Panics
	///
	/// Panics if a global for that type has not been assigned.
	#[must_use]
	#[track_caller]
	pub fn global<G: Global>(&self) -> &G {
		let Some(global) = self.try_global() else {
			panic!("no state of type {} exists", type_name::<G>())
		};
		global
	}

	/// Access the global of the given type if a value has been assigned.
	#[must_use]
	pub fn try_global<G: Global>(&self) -> Option<&G> {
		self.globals_by_type.get(&TypeId::of::<G>())?.downcast_ref()
	}

	/// Access the global of the given type mutably. Its observers are told, whether or not the
	/// caller changes it.
	///
	/// # Panics
	///
	/// Panics if a global for that type has not been assigned.
	#[track_caller]
	pub fn global_mut<G: Global>(&mut self) -> &mut G {
		let global_type = TypeId::of::<G>();
		self.notify_global_observers::<G>();
		let global = self.globals_by_type.get_mut(&global_type);
		let Some(global) = global.and_then(|global| global.downcast_mut()) else {
			panic!("no state of type {} exists", type_name::<G>())
		};
		global
	}

	/// Access the global of the given type mutably. A default value is assigned if a global of
	/// this type has not yet been assigned. Its observers are told, whether or not the caller
	/// changes it.
	pub fn default_global<G: Global + Default>(&mut self) -> &mut G {
		if !self.has_global::<G>() {
			self.set_global(G::default());
		}
		self.global_mut()
	}

	/// Sets the value of the global of the given type.
	pub fn set_global<G: Global>(&mut self, global: G) {
		self.notify_global_observers::<G>();
		self.globals_by_type
			.insert(TypeId::of::<G>(), Box::new(global));
	}

	/// Remove the global of the given type from the app context. Its observers are told.
	///
	/// # Panics
	///
	/// Panics if a global for that type has not been assigned.
	#[track_caller]
	pub fn remove_global<G: Global>(&mut self) -> G {
		self.notify_global_observers::<G>();
		let Some(global) = self.take_global() else {
			panic!("no global added for {}", type_name::<G>())
		};
		*global
	}

	/// Register a callback to be invoked when a global of the given type is updated.
	pub fn observe_global<G: Global>(
		&mut self, mut f: impl FnMut(&mut Self) + 'static,
	) -> Subscription {
		self.observe_global_internal::<G>(move |cx| {
			f(cx);
			true
		})
	}

	fn observe_global_internal<G: 'static>(
		&mut self, on_update: impl FnMut(&mut Self) -> bool + 'static,
	) -> Subscription {
		let (subscription, activate) = self
			.global_observers
			.insert_pending(TypeId::of::<G>(), Box::new(on_update));
		self.defer(move |_| activate());
		subscription
	}

	#[track_caller]
	fn lease_global<G: Global>(&mut self) -> Box<G> {
		let Some(global) = self.take_global() else {
			panic!("no global registered of type {}", type_name::<G>())
		};
		global
	}

	fn end_global_lease<G: Global>(&mut self, global: Box<G>) {
		self.notify_global_observers::<G>();
		self.globals_by_type.insert(TypeId::of::<G>(), global);
	}

	fn take_global<G: Global>(&mut self) -> Option<Box<G>> {
		let global = self.globals_by_type.remove(&TypeId::of::<G>())?;
		Some(
			global
				.downcast()
				.expect("a global is stored under the id of its own type"),
		)
	}

	fn notify_global_observers<G: Global>(&mut self) {
		let global_type = TypeId::of::<G>();
		if self.pending_global_notifications.insert(global_type) {
			self.pending_effects
				.push_back(Effect::NotifyGlobalObservers {
					global_type,
					global_name: type_name::<G>(),
				});
		}
	}

	/// Obtains a reference to the executor, which can be used to spawn futures.
	///
	/// Each time a future it spawned can make progress, it is polled in a turn of its own.
	#[must_use]
	pub fn foreground_executor(&self) -> &ForegroundExecutor {
		&self.foreground_executor
	}

	/// Obtains a reference to the executor, which can be used to spawn futures.
	#[must_use]
	pub fn background_executor(&self) -> &BackgroundExecutor {
		&self.background_executor
	}

	/// Creates an `AsyncApp`, which can be cloned and has a static lifetime
	/// so it can be held across `await` points.
	#[must_use]
	pub fn to_async(&self) -> AsyncApp {
		AsyncApp {
			app: Weak::clone(&self.this),
			background_executor: self.background_executor.clone(),
			foreground_executor: self.foreground_executor.clone(),
		}
	}

	/// Spawns the future returned by the given function on the app thread. The closure will be
	/// invoked with [`AsyncApp`], which allows the application state to be accessed across await
	/// points.
	///
	/// Each time the future can make progress, it is polled in a turn of its own. What it changes
	/// through its `AsyncApp` is rendered when that turn ends, which is when the future next
	/// waits or returns.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::{App, AppContext, Entity};
	///
	/// fn load(count: Entity<u32>, cx: &App) {
	/// 	cx.spawn(async move |cx| {
	/// 		let loaded = cx.background_spawn(async { 7 }).await;
	/// 		count.update(cx, |count, cx| {
	/// 			*count = loaded;
	/// 			cx.notify();
	/// 		});
	/// 	})
	/// 	.detach();
	/// }
	/// ```
	pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
	where
		AsyncFn: AsyncFnOnce(&mut AsyncApp) -> R + 'static,
		R: 'static,
	{
		let mut cx = self.to_async();
		self.foreground_executor
			.spawn(async move { f(&mut cx).await })
	}

	/// Obtain a new [`FocusHandle`], which allows you to track and manipulate the keyboard focus
	/// for elements rendered within this window.
	#[must_use]
	pub fn focus_handle(&self) -> FocusHandle {
		FocusHandle::new()
	}

	/// Register key bindings.
	///
	/// A binding that is added later goes before one that is added earlier, and one whose context is
	/// that of an element nearer to the one that has focus before both.
	pub fn bind_keys(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
		self.keys.bind(bindings);
	}

	/// Clear all key bindings in the app.
	pub fn clear_key_bindings(&mut self) {
		self.keys.clear_bindings();
	}

	/// Register a global handler for actions invoked via the keyboard. These handlers are run at
	/// the end of the bubble phase for actions, and so will only be invoked if there are no other
	/// handlers or if they called `cx.propagate()`.
	pub fn on_action<A: Action>(
		&mut self, listener: impl Fn(&A, &mut Self) + 'static,
	) -> &mut Self {
		self.keys.on_action(listener);
		self
	}

	/// Build an action from some arbitrary data, typically a keymap entry.
	///
	/// # Errors
	///
	/// Returns an error if no action is registered as `name`, or `data` is not what it is built from.
	pub fn build_action(
		&self, name: &str, data: Option<serde_json::Value>,
	) -> Result<Box<dyn Action>, ActionBuildError> {
		action::build_action(name, data)
	}

	/// Dispatch an action to the currently active window or global action handler.
	/// See [`crate::Action`] for more information on how actions work.
	///
	/// It is dispatched once the code that runs now has returned, on the element that has focus then.
	/// Of several windows, the active one is the one with that element, or the first whose Android
	/// window has input focus if no element has focus.
	pub fn dispatch_action(&mut self, action: &dyn Action) {
		let action = action.boxed_clone();
		self.defer(move |cx| {
			let Some(window) = cx.windows.active() else {
				key_dispatch::dispatch_global_action(action.as_any(), cx);
				return;
			};
			let focus = cx.with_presentation(window, |presentation, _| {
				presentation.window_mut().focus_state().target().cloned()
			});
			cx.run_action(window, &*action, focus.flatten().as_ref());
		});
	}

	/// Event handlers propagate events by default. Call this method to stop dispatching to
	/// event handlers higher in the tree. This is the opposite of [`Self::propagate`].
	///
	/// The other listeners of the element whose listener calls this still run.
	pub fn stop_propagation(&mut self) {
		self.propagate_event = false;
	}

	/// Lets the event being dispatched go on to event handlers higher in the tree, which is the
	/// default. This is the opposite of [`Self::stop_propagation`], and cancels a call to it made
	/// for the same event.
	pub fn propagate(&mut self) {
		self.propagate_event = true;
	}

	/// Runs the listeners of `action` in `window` with focus on the element that tracks `focus`.
	pub(crate) fn run_action(
		&mut self, window: WindowId, action: &dyn Action, focus: Option<&WeakFocusHandle>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let node = presentation.key_node(focus);
			key_dispatch::dispatch_action(action, node, presentation, cx);
		})
		.expect("an action is dispatched in an open window, once no other code has it");
	}

	/// Gives the key that went down to the app's bindings and its key listeners, and answers the host
	/// once it is known whether one used it. A window that is not open yet uses none: its host knows
	/// only which keys the windows that are could use.
	pub(crate) fn key_down(&mut self, window: WindowId, key: OfferedKey) {
		let id = key.id;
		let offered = self.with_presentation(window, |presentation, cx| {
			key_dispatch::key_down(key, presentation, cx);
		});
		if offered.is_none() {
			self.keys.unused(id);
		}
	}

	pub(crate) fn key_up(&mut self, window: WindowId, event: &KeyUpEvent) {
		self.with_presentation(window, |presentation, cx| {
			key_dispatch::key_up(event, presentation, cx);
		});
	}

	/// Has the keys that wait for the rest of a binding wait no longer.
	pub(crate) fn flush_pending_keys(&mut self, window: WindowId) {
		self.with_presentation(window, key_dispatch::flush_pending)
			.expect("a key waits only in an app that has its window");
	}

	/// Runs the listeners that `event`, a click on `node`, reaches: the node's own, then those of
	/// each element around it that has any, from the nearest out, until one of them stops the
	/// click's propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` is not clickable there, which is a bug in the host: it reports
	/// clicks only on the nodes it was told are clickable.
	pub(crate) fn click(
		&mut self, window: WindowId, node: NodeId, event: &ClickEvent, shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			for listeners in shown.unwrap_or(rendered).click_path(node) {
				for listener in &listeners.click {
					listener.call(event, window, cx);
				}
				if !cx.propagate_event {
					break;
				}
			}
		})
		.expect("a host has views to click only once the app has opened its window");
	}

	/// Runs the long press listeners of `node` for `event`, from the first added to the last, until
	/// one of them stops the propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports long
	/// presses only on the nodes it was told are long pressable.
	pub(crate) fn long_press(
		&mut self, window: WindowId, node: NodeId, event: LongPressEvent,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).long_pressed(node);
			dispatch(listeners.long_press.iter(), &event, window, cx);
		})
		.expect("a host has views to press only once the app has opened its window");
	}

	/// Runs the double tap listeners of `node` for `event`, from the first added to the last, until
	/// one of them stops the propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports double
	/// taps only on the nodes it was told are double tappable.
	pub(crate) fn double_tap(
		&mut self, window: WindowId, node: NodeId, event: DoubleTapEvent,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).double_tapped(node);
			dispatch(listeners.double_tap.iter(), &event, window, cx);
		})
		.expect("a host has views to tap only once the app has opened its window");
	}

	/// Runs the listener of the text `node` for a tap on its range `range`, the index of the range
	/// among those the text was given.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports taps
	/// on the ranges only of the texts it was given ranges of.
	pub(crate) fn text_click(
		&mut self, window: WindowId, node: NodeId, range: usize, shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).text_clicked(node);
			listener.call(&range, window, cx);
		})
		.expect("a host has views to tap only once the app has opened its window");
	}

	/// Runs the long press listener of the text `node` for a long press on its range `range`, the
	/// index of the range among those the text was given.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports long
	/// presses on the ranges only of the texts it was given ranges of.
	pub(crate) fn text_long_press(
		&mut self, window: WindowId, node: NodeId, range: usize, shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).text_long_pressed(node);
			listener.call(&range, window, cx);
		})
		.expect("a host has views to press only once the app has opened its window");
	}

	/// Calls the listener of the text input `node` for the item of `content` that the user gave
	/// it, if it still has one.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	pub(crate) fn content_received(
		&mut self, window: WindowId, node: NodeId, content: &ReceivedContent,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			if let Some(listener) = shown.unwrap_or(rendered).content_received(node) {
				listener.call(content, window, cx);
			}
		})
		.expect("a host has views to give content only once the app has opened its window");
	}

	/// Runs the listener of the selectable text `node` for the action `chosen` of its selection menu.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it shows the
	/// actions only of the texts it was given the labels of.
	pub(crate) fn selection_action(
		&mut self, window: WindowId, node: NodeId, chosen: &ChosenAction,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).selection_acted(node);
			listener.call(chosen, window, cx);
		})
		.expect("a host has views to select in only once the app has opened its window");
	}

	/// Runs the layout listener of the text `node`, which the host laid out as `metrics` says.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports the
	/// layout only of the texts it was told to.
	pub(crate) fn text_laid_out(
		&mut self, window: WindowId, node: NodeId, metrics: &ReportedMetrics,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).text_laid_out(node);
			listener.call(metrics, window, cx);
		})
		.expect("a host lays texts out only once the app has opened its window");
	}

	/// Runs the listener of the text input `node` for where its cursor and its selection are drawn,
	/// which the host reported to be `layout`.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports them only
	/// of the inputs it was told to.
	pub(crate) fn selection_laid_out(
		&mut self, window: WindowId, node: NodeId, layout: &SelectionLayout,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).selection_laid_out(node);
			listener.call(layout, window, cx);
		})
		.expect("a host draws text inputs only once the app has opened its window");
	}

	/// Runs the refresh listener of the list `node`, which the user pulled to refresh it, and records
	/// that the app handled the pull, which the next batch answers.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no refresh listener there, which is a bug in the host: it reports pulls
	/// only of the lists it was told the user can pull.
	pub(crate) fn list_refresh(
		&mut self, window: WindowId, node: NodeId, shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).pulled_to_refresh(node);
			listener.call(&RefreshEvent, window, cx);
			presentation.tree_mut().list_refreshed(node);
		})
		.expect("a host has lists to pull only once the app has opened its window");
	}

	/// Runs the scroll state listener of the list `node`, which started to scroll as `state` says,
	/// or stopped.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no scroll state listener there, which is a bug in the host: it reports
	/// the scroll states only of the lists it was told to.
	pub(crate) fn list_scroll_state(
		&mut self, window: WindowId, node: NodeId, state: ListScrollState,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).scroll_state_changed(node);
			listener.call(&state, window, cx);
		})
		.expect("a host has lists to scroll only once the app has opened its window");
	}

	/// Moves the item `from` of the list `node` to `to`, as the user dragged it on a host whose list
	/// was as of `version`, and runs the list's reorder listener, unless the list cannot take the
	/// move: see [`Tree::reorder_list`].
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no reorder listener there, which is a bug in the host: it reports drags
	/// only of the lists it was told the user can reorder.
	pub(crate) fn list_reorder(
		&mut self, window: WindowId, node: NodeId, version: u32, from: u32, to: u32,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			if !presentation
				.tree_mut()
				.reorder_list(node, version, from, to)
			{
				return;
			}
			let (window, rendered) = presentation.window_and_event_targets();
			let listener = shown.unwrap_or(rendered).reordered(node);
			let event = ReorderEvent {
				from: index(from),
				to: index(to),
			};
			listener.call(&event, window, cx);
		})
		.expect("a host has lists to drag only once the app has opened its window");
	}

	/// Runs the hover listeners of `node`, which a mouse starts to hover over if `hovered` and stops
	/// hovering over if not, from the first added to the last.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports the
	/// hover only of the nodes it was told to.
	pub(crate) fn hover(
		&mut self, window: WindowId, node: NodeId, hovered: bool, shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).hovered(node);
			dispatch(listeners.hover.iter(), &hovered, window, cx);
		})
		.expect("a host has views to hover over only once the app has opened its window");
	}

	/// Runs the listeners of `node` for a raw pointer over it, from the first added to the last,
	/// until one of them stops the propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	pub(crate) fn pointer_event(
		&mut self, window: WindowId, node: NodeId, event: &PointerEvent,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).pointed(node);
			let reached = listeners.pointer.iter().map(|(_, listener)| listener);
			dispatch(reached, event, window, cx);
		})
		.expect("a host has views to point at only once the app has opened its window");
	}

	/// Runs the listeners of the overlay `node` for `event`, a touch outside it, from the first added to
	/// the last, until one of them stops the propagation. An overlay with none has nothing run.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	pub(crate) fn outside_click(
		&mut self, window: WindowId, node: NodeId, event: &ClickEvent, shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			if let Some(listeners) = shown.unwrap_or(rendered).clicked_outside(node) {
				dispatch(listeners.click_outside.iter(), event, window, cx);
			}
		})
		.expect("a host has views to touch only once the app has opened its window");
	}

	/// Runs the listeners of `node` for `action`, which an accessibility service asked of its
	/// range, from the first added to the last, until one of them stops its propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports
	/// range actions only on the nodes it was told are adjustable.
	pub(crate) fn range_action(
		&mut self, window: WindowId, node: NodeId, action: RangeAction,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).adjusted(node);
			dispatch(listeners.range_action.iter(), &action, window, cx);
		})
		.expect("a host has views to adjust only once the app has opened its window");
	}

	/// Runs the dismiss listeners of `node`, which an accessibility service asked to dismiss, from
	/// the first added to the last, until one of them stops its propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it reports
	/// dismisses only on the nodes it was told are dismissable.
	pub(crate) fn dismiss_action(
		&mut self, window: WindowId, node: NodeId, shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).dismissed(node);
			dispatch(listeners.dismiss_action.iter(), &DismissAction, window, cx);
		})
		.expect("a host has views to dismiss only once the app has opened its window");
	}

	/// Runs the custom action listeners of `node` for `action`, which an accessibility service
	/// asked for, from the first added to the last, until one of them stops its propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for it there, which is a bug in the host: it offers custom
	/// actions only on the nodes it was told have them.
	pub(crate) fn custom_action(
		&mut self, window: WindowId, node: NodeId, action: &CustomAction,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).custom_acted(node);
			dispatch(listeners.custom_action.iter(), action, window, cx);
		})
		.expect("a host has views to act on only once the app has opened its window");
	}

	/// Runs the layout listeners of `node` for `space`, which the host laid out in `bounds` there,
	/// from the first added to the last, until one of them stops the propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for its frame in `space` there, which is a bug in the
	/// host: it reports the frames only of the nodes it was told to.
	pub(crate) fn laid_out(
		&mut self, window: WindowId, node: NodeId, space: LayoutSpace, bounds: Bounds<Pixels>,
		shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).laid_out(node, space);
			dispatch(listeners.layout(space).iter(), &bounds, window, cx);
		})
		.expect("a host lays views out only once the app has opened its window");
	}

	/// Runs the back listeners of `node`, which the host took back for as `event` says, from the
	/// first added to the last, until one of them stops the propagation.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for back there, which is a bug in the host: it reports
	/// back only on the nodes it was told have back listeners.
	pub(crate) fn back(
		&mut self, window: WindowId, node: NodeId, event: BackEvent, shown: Option<&EventTargets>,
	) {
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let listeners = shown.unwrap_or(rendered).backed(node);
			dispatch(listeners.back.iter(), &event, window, cx);
		})
		.expect("a host takes back only once the app has opened its window");
	}

	/// Runs the mouse listeners that the pointer reaches as it goes through `phase` at
	/// `position`: it is the mouse, with the left button down unless it hovers.
	///
	/// `node` is the innermost node under the pointer that the host reports that phase on, if
	/// there is one. Going down and moving reach its listeners and then those of each element
	/// around it that has any, from the nearest out, and those of one element from the last added
	/// to the first. Going down first reaches the listeners for a mouse down outside of every
	/// element that none of the nodes `under` is of or in, in the order the elements are painted,
	/// unless a prompt is shown. Coming up reaches the listeners for a mouse up outside of every
	/// element the pointer is not over, in that order too, and then those of the elements it is
	/// over. A cancelled pointer comes up over no element, whatever `node` is. A listener that stops
	/// the propagation is the last to run.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	///
	/// # Panics
	///
	/// Panics if `node` has no listener for the mouse there, which is a bug in the host: it
	/// reports a pointer only on the nodes it was told to.
	pub(crate) fn pointer(
		&mut self, window: WindowId, node: Option<NodeId>, phase: PointerPhase, under: &[NodeId],
		position: Point<Pixels>, shown: Option<&EventTargets>,
	) {
		let button = MouseButton::Left;
		let modifiers = Modifiers::none();
		self.propagate_event = true;
		self.with_presentation(window, |presentation, cx| {
			let (window, rendered) = presentation.window_and_event_targets();
			let targets = shown.unwrap_or(rendered);
			match phase {
				PointerPhase::Down => {
					let event = MouseDownEvent {
						button,
						position,
						modifiers,
						click_count: 1,
						first_mouse: false,
					};
					let outside = (!window.has_active_prompt())
						.then(|| targets.outside(under.iter().copied()));
					let reached = outside
						.into_iter()
						.flatten()
						.flat_map(|listeners| &listeners.mouse_down_out)
						.chain(
							targets
								.pointer_path(node)
								.flat_map(|listeners| listeners.mouse_down.iter().rev()),
						);
					dispatch(reached, &event, window, cx);
				}
				PointerPhase::Move | PointerPhase::Hover => {
					let event = MouseMoveEvent {
						position,
						pressed_button: (phase == PointerPhase::Move).then_some(button),
						modifiers,
					};
					let reached = targets
						.pointer_path(node)
						.flat_map(|listeners| listeners.mouse_move.iter().rev());
					dispatch(reached, &event, window, cx);
				}
				PointerPhase::Up | PointerPhase::Cancel => {
					let event = MouseUpEvent {
						button,
						position,
						modifiers,
						click_count: 1,
					};
					let over = node.filter(|_| phase == PointerPhase::Up);
					let under = targets.pointer_path(over);
					let outside = targets.outside(over);
					let reached = outside
						.flat_map(|listeners| &listeners.mouse_up_out)
						.chain(under.flat_map(|listeners| listeners.mouse_up.iter().rev()));
					dispatch(reached, &event, window, cx);
				}
			}
		})
		.expect("a host has views to touch only once the app has opened its window");
	}

	/// Has `record` record in the tree what the host told of its views, and notifies the view
	/// that it returns: one that gave a node its element, and that renders something else for
	/// what the host told.
	pub(crate) fn host_told(
		&mut self, window: WindowId, record: impl FnOnce(&mut Tree) -> Option<EntityId>,
	) {
		let view = self
			.with_presentation(window, |presentation, _| record(presentation.tree_mut()))
			.expect("a host has views to tell of only once the app has opened its window");
		if let Some(view) = view {
			self.notify_from(view, NotifySource::Host);
		}
	}

	/// Records that the host's load of the image at `source` for the image `node` stands as
	/// `load`, as [`Tree::image_load`] does, and runs the node's listener for the end of the load
	/// with `ended`, if the load ended and the node still shows that image.
	pub(crate) fn image_load(
		&mut self, window: WindowId, node: NodeId, source: &str, load: ImageLoad,
		ended: Option<&ImageLoadEvent>,
	) {
		let view = self
			.with_presentation(window, |presentation, cx| {
				let tree = presentation.tree_mut();
				let shows_image = tree.shows_image(node, source);
				let view = tree.image_load(node, source, load);
				if let Some(ended) = ended.filter(|_| shows_image) {
					let (window, rendered) = presentation.window_and_event_targets();
					if let Some(listener) = rendered.image_loaded(node) {
						listener.call(ended, window, cx);
					}
				}
				view
			})
			.expect("a host loads images only once the app has opened its window");
		if let Some(view) = view {
			self.notify_from(view, NotifySource::Host);
		}
	}

	/// Records that the host has input focus on the view of `node`, or on none of its views, as it is
	/// `elsewhere` or nothing has it, and runs the focus-within listeners of the elements that focus moved into or out of.
	///
	/// `shown` is the event targets of what the host shows, or `None` if it shows the window as it
	/// was last rendered.
	pub(crate) fn focus_moved_on_host(
		&mut self, window: WindowId, node: Option<NodeId>, elsewhere: bool,
		shown: Option<&EventTargets>,
	) {
		self.with_presentation(window, |presentation, cx| {
			presentation.focus_moved_on_host(node, elsewhere, shown, cx);
		})
		.expect("a host has views to focus only once the app has opened its window");
	}

	/// Records whether the host's window has input focus, and tells the window's activation
	/// observers if that changed.
	pub(crate) fn window_activated(&mut self, window: WindowId, active: bool) {
		self.windows[window].active = active;
		self.with_presentation(window, |presentation, cx| {
			presentation.window_mut().set_active(active, cx);
		});
	}

	/// Records what the host told of its view and its screen, and renders every view again if it
	/// changed.
	pub(crate) fn environment_changed(&mut self, window: WindowId, environment: Environment) {
		self.windows[window].environment = environment.clone();
		self.with_presentation(window, |presentation, cx| {
			presentation.window_mut().set_environment(environment, cx);
		});
	}

	/// Records where the Activity that shows the window is in its lifecycle, and tells the window's
	/// observers of what that changed.
	pub(crate) fn activity_changed(&mut self, window: WindowId, activity: ActivityState) {
		self.windows[window].activity = activity;
		self.with_presentation(window, |presentation, cx| {
			presentation.window_mut().set_activity(activity, cx);
		});
	}

	/// Records that the host drew a frame at `time`, and renders again for it the views that asked.
	pub(crate) fn frame_drawn(&mut self, window: WindowId, time: Duration) {
		self.with_presentation(window, |presentation, cx| {
			presentation.window_mut().frame_drawn(time, cx);
		})
		.expect("a host draws frames for the app only once it has opened its window");
	}

	/// Runs what waits until the host has laid out and drawn the last batch that asked it to tell.
	pub(crate) fn batch_drawn(&mut self, window: WindowId) {
		self.with_presentation(window, |presentation, cx| {
			presentation.window_mut().batch_drawn(cx);
		})
		.expect("a host draws frames for the app only once it has opened its window");
	}

	/// Records where the host has the list `node`, and tells the scroll handler of the state that
	/// the list shows.
	pub(crate) fn list_scrolled(&mut self, window: WindowId, node: NodeId, scrolled: ListScrolled) {
		self.with_presentation(window, |presentation, cx| {
			presentation.list_scrolled(cx, node, scrolled);
		})
		.expect("a host has views to tell of only once the app has opened its window");
	}

	/// Records which rows of the list `node` the host wants.
	pub(crate) fn list_range(
		&mut self, window: WindowId, node: NodeId, version: u32, wanted: Range<u32>,
	) {
		self.with_presentation(window, |presentation, _| {
			presentation.list_range(node, version, wanted);
		})
		.expect("a host has views to tell of only once the app has opened its window");
	}

	/// Records that the host let go of `row` of the list `node`.
	pub(crate) fn row_released(&mut self, window: WindowId, node: NodeId, row: NodeId) {
		self.with_presentation(window, |presentation, cx| {
			presentation.row_released(cx, node, row);
		})
		.expect("a host has views to tell of only once the app has opened its window");
	}

	pub(crate) fn has_deferred_deletes(&self, window: WindowId) -> bool {
		match &self.windows[window].slot {
			WindowSlot::Open(presentation) => presentation.has_deferred_deletes(),
			WindowSlot::Closed | WindowSlot::Leased => false,
		}
	}

	/// Records what the host told of the text of the text input `node`, and tells the input's
	/// state.
	pub(crate) fn text_reported(&mut self, window: WindowId, node: NodeId, report: TextReport) {
		self.with_presentation(window, |presentation, cx| {
			if let Some(input) = presentation.tree_mut().text_input(node) {
				input.reported(report, cx);
			}
		})
		.expect("a host has views to tell of only once the app has opened its window");
	}

	/// Records that the host moved the driven value `value` to `number` when `seq` was the last
	/// batch it had applied, and tells the value, unless the app has set it since.
	pub(crate) fn value_changed(
		&mut self, window: WindowId, value: ValueId, number: f32, seq: BatchSeq,
	) {
		self.with_presentation(window, |presentation, cx| {
			let values = presentation.tree_mut().values_mut();
			values.changed(value, number, seq, cx);
		})
		.expect("a host has values to tell of only once the app has opened its window");
	}

	/// Records that the animation `token` of the driven value `value` ended as `settled` says.
	pub(crate) fn value_settled(
		&mut self, window: WindowId, value: ValueId, token: u32, settled: Settled,
	) {
		self.with_presentation(window, |presentation, cx| {
			let values = presentation.tree_mut().values_mut();
			values.settled(value, token, settled, cx);
		})
		.expect("a host has values to tell of only once the app has opened its window");
	}

	/// Records that a finger took the driven value `value` to move it.
	pub(crate) fn drag_started(&mut self, window: WindowId, value: ValueId) {
		self.with_presentation(window, |presentation, cx| {
			presentation.tree_mut().values_mut().drag_started(value, cx);
		})
		.expect("a host has values to tell of only once the app has opened its window");
	}

	/// Records that the finger let go of the driven value `value` as `released` says.
	pub(crate) fn drag_released(
		&mut self, window: WindowId, value: ValueId, released: DragReleased,
	) {
		self.with_presentation(window, |presentation, cx| {
			presentation
				.tree_mut()
				.values_mut()
				.drag_released(value, released, cx);
		})
		.expect("a host has values to tell of only once the app has opened its window");
	}

	/// Records that a drag of the driven value `value` ended as `ended` says, when `seq` was the
	/// last batch the host applied.
	pub(crate) fn drag_ended(
		&mut self, window: WindowId, value: ValueId, ended: DragEnded, seq: BatchSeq,
	) {
		self.with_presentation(window, |presentation, cx| {
			presentation
				.tree_mut()
				.values_mut()
				.drag_ended(value, ended, seq, cx);
		})
		.expect("a host has values to tell of only once the app has opened its window");
	}

	/// Records that the host detached, which tells the window's driven values and the elements
	/// that its focus was inside.
	pub(crate) fn host_detached(&mut self, window: WindowId) {
		self.with_presentation(window, Presentation::host_detached);
	}

	/// Whether the app removed `window` and its host has yet to be sent the batch that has it drop
	/// what it showed of it.
	pub(crate) fn removal_unsent(&self, window: WindowId) -> bool {
		self.windows[window].removed_root.is_some()
	}

	pub(crate) fn has_app_invalidation(&self, window: WindowId) -> bool {
		let state = &self.windows[window];
		let WindowSlot::Open(presentation) = &state.slot else {
			return false;
		};
		state.render_state == RenderState::Invalidated || presentation.window_changed()
	}

	/// Renders the views that are out of date if anything invalidated the window, and returns the
	/// batch that takes a host from `base` to what was rendered. Returns `None` if the host
	/// already shows it, or the app has not opened its window.
	pub(crate) fn render(
		&mut self, window: WindowId, header: Header, base: Base, flush_deletes: FlushDeletes,
	) -> Option<Rendered> {
		// A host that has just attached has no tree of a removed window to drop.
		if let Some(root) = self.windows[window].removed_root.take()
			&& base == Base::LastBatch
		{
			let mut writer = BatchWriter::new(Vec::new(), header);
			writer.attach_again(root);
			return Some(Rendered {
				batch: writer.finish(),
				shown: Some(EventTargets::default()),
				moves_focus: false,
				attaches_again: true,
			});
		}
		self.with_presentation(window, |presentation, cx| {
			let rendered = presentation.batch(cx, header, base, flush_deletes);
			// The elements that focus is inside are known once they are rendered.
			let told = presentation.window_mut().dispatch_focus_event(cx);
			if told || presentation.renders_again() {
				// Has the app take another turn.
				cx.defer(|_| {});
			}
			rendered
		})
		.flatten()
	}

	/// Runs the effects that are pending and the ones they cause, oldest first, up to
	/// [`EFFECTS_PER_TURN`] of them. Once none is left, tells the focus listeners how focus moved,
	/// and runs the effects that causes.
	pub(crate) fn flush_effects(&mut self) {
		for _ in 0..EFFECTS_PER_TURN {
			self.release_dropped_entities();
			let Some(effect) = self.pending_effects.pop_front() else {
				let mut moved = false;
				for window in self.windows.ids() {
					let told = self.with_presentation(window, |presentation, cx| {
						presentation.window_mut().dispatch_focus_event(cx)
					});
					moved |= told == Some(true);
				}
				if moved {
					continue;
				}
				return;
			};
			match effect {
				Effect::Notify { emitter } => {
					self.pending_notifications.remove(&emitter);
					self.notifier = Notifier::Observers(emitter);
					self.observers
						.clone()
						.retain(emitter, |handler| handler(self));
				}
				Effect::Emit {
					emitter,
					event_type,
					event,
				} => {
					self.notifier = Notifier::Subscribers(emitter);
					self.event_listeners
						.clone()
						.retain(emitter, |(stored_type, handler)| {
							if *stored_type == event_type {
								handler(event.as_ref(), self)
							} else {
								true
							}
						});
				}
				Effect::NotifyGlobalObservers {
					global_type,
					global_name,
				} => {
					self.pending_global_notifications.remove(&global_type);
					self.notifier = Notifier::GlobalObservers(global_name);
					self.global_observers
						.clone()
						.retain(global_type, |handler| handler(self));
				}
				Effect::Defer { callback } => callback(self),
			}
			self.notifier = Notifier::Code;
		}
		if self.has_pending_effects() {
			log::warn!("a turn ran {EFFECTS_PER_TURN} effects and left the rest to the next turn");
		}
	}

	pub(crate) fn has_pending_effects(&self) -> bool {
		!self.pending_effects.is_empty()
	}

	/// Releases the entities whose last handle was dropped, and the entities those release in
	/// turn. Each is passed to its release listeners before it is dropped.
	pub(crate) fn release_dropped_entities(&mut self) {
		loop {
			let dropped = self.entities.take_dropped();
			if dropped.is_empty() {
				break;
			}
			for (entity_id, mut entity) in dropped {
				for window in self.windows.iter_mut() {
					window.released(entity_id);
				}
				self.window_by_entity.remove(entity_id);
				drop(self.observers.remove(entity_id));
				drop(self.event_listeners.remove(entity_id));
				for release_callback in self.release_listeners.remove(entity_id) {
					release_callback(entity.as_mut(), self);
				}
			}
		}
	}

	/// Runs `f` with `window` and what its host shows for it, or returns `None` if the app has
	/// not opened the window or it is leased.
	fn with_presentation<R>(
		&mut self, window: WindowId, f: impl FnOnce(&mut Presentation, &mut App) -> R,
	) -> Option<R> {
		// `f` needs `&mut Window` and `&mut App` at once, so the window leaves the app while `f`
		// runs. Meanwhile the slot is `Leased`, and `open_window` returns its error.
		match mem::replace(&mut self.windows[window].slot, WindowSlot::Leased) {
			WindowSlot::Open(mut presentation) => {
				let handle = presentation.window_mut().window_handle();
				let result = self.with_updating_window(handle, |cx| f(&mut presentation, cx));
				self.put_back(window, presentation);
				Some(result)
			}
			slot @ (WindowSlot::Closed | WindowSlot::Leased) => {
				self.windows[window].slot = slot;
				None
			}
		}
	}

	/// Ends the lease of `window`: opens it again, or closes it if the app removed it meanwhile, with
	/// what its host showed of it gone as when the host detaches.
	fn put_back(&mut self, window: WindowId, mut presentation: Box<Presentation>) {
		if !presentation.is_removed() {
			self.windows[window].put_back(presentation);
			return;
		}
		presentation.host_detached(self);
		self.keys.removed(window);
		self.windows[window].removed(presentation.tree_root());
	}

	/// # Panics
	///
	/// Panics in a debug build if `entity` is a handle of another app.
	pub(crate) fn assert_valid_context(&self, entity: &AnyEntity) {
		self.entities.assert_valid_context(entity);
	}

	/// Reads an entity without the view being rendered counting it as read, for what the engine
	/// reads on its own behalf.
	pub(crate) fn read_untracked<T: 'static>(&self, entity: &Entity<T>) -> &T {
		self.entities.read_untracked(entity)
	}

	/// Whether the app observes the entity: it has an observer, or a view that a window shows
	/// read it in its last render. A view that only updated it does not observe it.
	pub(crate) fn is_observed(&self, entity: EntityId) -> bool {
		self.windows.iter().any(|window| window.reads(entity))
			|| self.observers.has_subscribers(entity)
	}

	/// Records that the render in progress renders a view, and logs it if the app asked.
	pub(crate) fn record_render(&mut self, render: ViewRender) {
		if self.debugging.log_renders {
			log::info!(target: "gpui::render", "{render}");
		}
		self.renders.push(render);
	}

	/// Starts a record of the entities that are read or updated from here on, for the view that
	/// is about to be rendered. An entity goes to the record that was started last and is not
	/// yet taken.
	pub(crate) fn record_accessed_entities(&mut self) {
		self.entities.record_accessed();
	}

	/// Ends the record that was started last, for a view of `window`, and returns it. From here on a
	/// `notify` of an entity in it invalidates the window, which is its current window.
	///
	/// # Panics
	///
	/// Panics if no record is being kept.
	pub(crate) fn take_accessed_entities(&mut self, window: AnyWindowHandle) -> Accessed {
		let accessed = self.entities.take_accessed();
		self.windows[window.window_id()].track(accessed.entities.iter().copied());
		for &entity in &accessed.entities {
			self.window_by_entity.insert(entity, window);
		}
		accessed
	}

	/// Runs `update` on the entity with `&mut App` available beside it.
	///
	/// # Panics
	///
	/// Panics if the entity is already being updated.
	#[track_caller]
	pub(crate) fn update_leased<T: 'static, R>(
		&mut self, entity_id: EntityId, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> R {
		// `update` needs `&mut T` and `&mut App` at once, so the entity leaves the map while it
		// runs. Reading or updating the same entity from inside `update` finds it gone and panics
		// with a message that names its type.
		let mut entity: Box<T> = self.entities.lease(entity_id);
		let result = update(&mut entity, &mut Context::new_context(self, entity_id));
		self.entities.end_lease(entity_id, entity);
		result
	}
}

impl AppContext for App {
	/// Builds an entity that is owned by the application.
	///
	/// The given function will be invoked with a [`Context`] and must return an object
	/// representing the entity. An [`Entity`] handle will be returned, which can be used to access
	/// the entity in a context.
	fn new<T: 'static>(&mut self, build_entity: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
		let handle = self.entities.reserve();
		if let Some(window) = self.updating_window {
			self.window_by_entity.insert(handle.entity_id(), window);
		}
		let entity = build_entity(&mut Context::new_context(self, handle.entity_id()));
		self.entities.insert(&handle, entity);
		handle
	}

	/// Updates the entity referenced by the given handle. The function is passed a mutable
	/// reference to the entity along with a `Context` for the entity.
	fn update_entity<T: 'static, R>(
		&mut self, handle: &Entity<T>, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> R {
		self.entities.assert_valid_context(handle);
		self.update_leased(handle.entity_id(), update)
	}

	fn read_entity<T: 'static, R>(
		&self, handle: &Entity<T>, read: impl FnOnce(&T, &App) -> R,
	) -> R {
		read(self.entities.read(handle), self)
	}

	fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>
	where
		R: Send + 'static,
	{
		self.background_executor.spawn(future)
	}

	fn update_window<R>(
		&mut self, handle: AnyWindowHandle,
		update: impl FnOnce(AnyView, &mut Window, &mut App) -> R,
	) -> Result<R> {
		if !self.has_window(handle) {
			bail!("the app has removed the window");
		}
		self.with_presentation(handle.window_id(), |presentation, cx| {
			let window = presentation.window_mut();
			update(window.root(), window, cx)
		})
		.ok_or_else(|| anyhow!("the window is being updated"))
	}

	fn with_window<R>(
		&mut self, entity_id: EntityId, f: impl FnOnce(&mut Window, &mut App) -> R,
	) -> Option<R> {
		App::with_window(self, entity_id, f)
	}
}

impl Debug for App {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("App").finish_non_exhaustive()
	}
}

/// Calls each listener in turn, until one stops the event's propagation.
pub(crate) fn dispatch<'listeners, E: 'listeners>(
	reached: impl Iterator<Item = &'listeners ElementListener<E>>, event: &E, window: &mut Window,
	cx: &mut App,
) {
	for listener in reached {
		listener.call(event, window, cx);
		if !cx.propagate_event {
			break;
		}
	}
}
