use std::cell::RefCell;
use std::ffi::CStr;
use std::fmt::{self, Debug, Formatter};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "test-support")]
use async_task::Runnable;

use crate::android::attachment::Attachment;
use crate::android::{
	ActivityState, AttachmentId, BackEvent, BatchSeq, ChosenAction, ClickSource, DoubleTapEvent,
	EventQueue, Host, HostEvent, HostValue, ImageLoad, ImageLoadEvent, Instant, LongPressEvent,
	Message, NodeId, ReceivedContent, ReportedMetrics, TextChange, TextReport, TraceSection,
	app_method,
};
use crate::app::WindowId;
use crate::element::index;
use crate::elements::ScrollLayout;
use crate::event_targets::EventTargets;
use crate::key_dispatch::OfferedKey;
use crate::listeners::LayoutSpace;
use crate::tree::ListScrolled;
use crate::window::FlushDeletes;
use crate::{
	App, AssetSource, Bounds, ClickEvent, ForegroundExecutor, TextSystem, point, px, size,
};

/// How long a host that draws 60 frames a second waits for its next frame.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// Cap on extra queued host messages drained into a single turn so a continuous input flood cannot
/// starve rendering.
const MAX_DRAINED_PER_TURN: usize = 64;

/// An [`App`] and its [`Host`], driven one turn at a time.
///
/// App code only ever sees the [`App`] inside a turn, so the end of a turn is the one place where
/// what it changed is rendered and sent.
pub(crate) struct Engine {
	/// The handle that keeps the app alive. An [`AsyncApp`](crate::AsyncApp) holds a weak one,
	/// which it upgrades only for the length of a call, so the futures of the foreground executor
	/// find the app gone once the engine is dropped.
	app: Rc<RefCell<App>>,
	host: Box<dyn Host>,
	/// The hosts that are attached, each of which is shown another window.
	attachments: Vec<Attachment>,
}

impl Engine {
	/// `executor` gives its tasks to whoever calls [`run_task`](Self::run_task) with them.
	pub(crate) fn new(
		host: Box<dyn Host>, executor: ForegroundExecutor, asset_source: Arc<dyn AssetSource>,
	) -> Self {
		let text_system = Arc::new(TextSystem::new(host.fonts(), host.text_layouts()));
		let clipboard = host.clipboard();
		let content_files = host.content_files();
		Self {
			app: Rc::new_cyclic(|this| {
				RefCell::new(App::new_app(
					Weak::clone(this),
					executor,
					asset_source,
					text_system,
					clipboard,
					content_files,
				))
			}),
			host,
			attachments: Vec::new(),
		}
	}

	/// Runs `f` as one turn. When it returns, the effects it left are flushed, each window is
	/// rendered if anything invalidated it, and its host is sent one batch if that render changed
	/// the tree and the host is ready for it.
	pub(crate) fn turn<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
		let timer = TurnTimer::start(c"gpui:turn");
		let result = f(&mut self.app.borrow_mut());
		self.finish_turn(timer);
		result
	}

	/// Runs the turn in which `task`, a task of the app's foreground executor, makes progress.
	///
	/// The app is not borrowed while the task runs, which is what lets the task's future borrow
	/// it through an [`AsyncApp`](crate::AsyncApp).
	#[cfg(feature = "test-support")]
	pub(crate) fn run_task(&mut self, task: Runnable) {
		let timer = TurnTimer::start(c"gpui:task");
		task.run();
		self.finish_turn(timer);
	}

	/// Whether the last turn left effects, which are flushed by the next turn whatever starts it.
	pub(crate) fn has_pending_effects(&self) -> bool {
		self.app.borrow().has_pending_effects()
	}

	/// Whether any attached host ready for a batch has deferred row deletions waiting to flush.
	pub(crate) fn has_deferred_deletes(&self) -> bool {
		let app = self.app.borrow();
		self.attachments.iter().any(|attachment| {
			attachment.next_batch().is_some() && app.has_deferred_deletes(attachment.window())
		})
	}

	/// Flushes deferred row deletions for ready attachments after an idle interval.
	pub(crate) fn flush_deferred_deletes(&mut self) {
		let timer = TurnTimer::start(c"gpui:flush-deletes");
		self.finish_turn_with(timer, FlushDeletes::Flush);
	}

	/// Runs the turn that `event` starts. An event from a host that is no longer attached is
	/// dropped.
	#[cfg(feature = "test-support")]
	pub(crate) fn handle(&mut self, event: HostEvent) {
		let timer = TurnTimer::start(c"gpui:event");
		self.dispatch_event(event);
		self.finish_turn(timer);
	}

	/// Runs `first` and drains any host events already waiting in `queue` in one turn, flushing
	/// effects between messages so observers and subscribers see each message's changes in order
	/// before the turn renders and submits once. Returns `false` once the host is gone.
	pub(crate) fn handle_queued(&mut self, first: Message, queue: &mut EventQueue) -> bool {
		let timer = match first {
			Message::HostGone => return false,
			Message::Task(task) => {
				let timer = TurnTimer::start(c"gpui:task");
				task.run();
				timer
			}
			Message::Host(event) => {
				let timer = TurnTimer::start(c"gpui:event");
				self.dispatch_event(event);
				timer
			}
			Message::HostBatch(events) => {
				let timer = TurnTimer::start(c"gpui:event");
				for event in events {
					self.dispatch_event(event);
				}
				timer
			}
		};
		self.app.borrow_mut().flush_effects();
		let mut drained = 0;
		let mut host_gone = false;
		while !self.has_pending_effects() && drained < MAX_DRAINED_PER_TURN {
			let Some(next) = queue.try_recv() else {
				break;
			};
			match next {
				Message::Host(event) if self.needs_render_before(&event) => {
					queue.put_back(Message::Host(event));
					break;
				}
				Message::Host(event) => {
					self.dispatch_event(event);
					self.app.borrow_mut().flush_effects();
					drained += 1;
				}
				Message::HostBatch(events) => {
					for event in events {
						self.dispatch_event(event);
					}
					self.app.borrow_mut().flush_effects();
					drained += 1;
				}
				Message::Task(task) => {
					queue.put_back(Message::Task(task));
					break;
				}
				Message::HostGone => {
					host_gone = true;
					break;
				}
			}
		}
		self.finish_turn(timer);
		!host_gone
	}

	fn needs_render_before(&self, event: &HostEvent) -> bool {
		let (HostEvent::Scroll { attachment, .. }
		| HostEvent::KeyDown { attachment, .. }
		| HostEvent::KeyUp { attachment, .. }) = *event
		else {
			return false;
		};
		let Some(current) = self.attached(attachment) else {
			return false;
		};
		current.next_batch().is_some() && self.app.borrow().has_app_invalidation(current.window())
	}

	#[expect(clippy::too_many_lines, reason = "one short arm for each host event")]
	fn dispatch_event(&mut self, event: HostEvent) {
		match event {
			HostEvent::Attached {
				attachment,
				window,
				environment,
			} => {
				let mut app = self.app.borrow_mut();
				let window = app.windows.named(window.as_ref());
				self.attachments.retain(|other| other.window() != window);
				self.attachments.push(Attachment::new(attachment, window));
				app.window_activated(window, false);
				app.environment_changed(window, *environment);
				app.activity_changed(window, ActivityState::Stopped);
			}
			HostEvent::Environment {
				attachment,
				environment,
			} => self.told_by(attachment, |app, window| {
				app.environment_changed(window, *environment);
			}),
			HostEvent::Detached { attachment } => {
				let detached = self
					.attachments
					.extract_if(.., |current| current.id() == attachment)
					.next();
				if let Some(detached) = detached {
					let window = detached.window();
					let mut app = self.app.borrow_mut();
					app.window_activated(window, false);
					app.activity_changed(window, ActivityState::Stopped);
					app.host_detached(window);
				}
			}
			HostEvent::Applied { attachment, seq } => {
				let mut attachments = self.attachments.iter_mut();
				if let Some(current) = attachments.find(|current| current.id() == attachment) {
					current.applied(seq);
				}
			}
			HostEvent::Click {
				attachment,
				seq,
				node,
				source,
				x,
				y,
				modifiers,
				click_count,
			} => {
				let event = ClickEvent {
					source,
					position: point(px(x), px(y)),
					modifiers,
					click_count: usize::try_from(click_count).expect("a count of clicks fits"),
				};
				self.on_views(attachment, seq, |app, window, shown| {
					app.click(window, node, &event, shown);
				});
			}
			HostEvent::LongPress {
				attachment,
				seq,
				node,
				source,
				x,
				y,
			} => {
				let event = LongPressEvent {
					source,
					position: matches!(source, ClickSource::Touch | ClickSource::Mouse)
						.then(|| point(px(x), px(y))),
				};
				self.on_views(attachment, seq, |app, window, shown| {
					app.long_press(window, node, event, shown);
				});
			}
			HostEvent::DoubleTap {
				attachment,
				seq,
				node,
				x,
				y,
			} => {
				let event = DoubleTapEvent {
					position: point(px(x), px(y)),
				};
				self.on_views(attachment, seq, |app, window, shown| {
					app.double_tap(window, node, event, shown);
				});
			}
			HostEvent::TextClick {
				attachment,
				seq,
				node,
				range,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.text_click(window, node, index(range), shown);
			}),
			HostEvent::TextLongPress {
				attachment,
				seq,
				node,
				range,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.text_long_press(window, node, index(range), shown);
			}),
			HostEvent::ReceiveContent {
				attachment,
				seq,
				node,
				uri,
				mime_type,
			} => self.on_views(attachment, seq, |app, window, shown| {
				let content = ReceivedContent {
					uri: uri.into(),
					mime_type: mime_type.into(),
				};
				app.content_received(window, node, &content, shown);
			}),
			HostEvent::SelectionAction {
				attachment,
				seq,
				node,
				action,
				start,
				end,
			} => self.on_views(attachment, seq, |app, window, shown| {
				let chosen = ChosenAction {
					action: index(action),
					selection: start..end,
				};
				app.selection_action(window, node, &chosen, shown);
			}),
			HostEvent::ListRefresh {
				attachment,
				seq,
				node,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.list_refresh(window, node, shown);
			}),
			HostEvent::ListScrollState {
				attachment,
				seq,
				node,
				state,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.list_scroll_state(window, node, state, shown);
			}),
			HostEvent::ListReorder {
				attachment,
				seq,
				node,
				version,
				from,
				to,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.list_reorder(window, node, version, from, to, shown);
			}),
			HostEvent::Hover {
				attachment,
				seq,
				node,
				hovered,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.hover(window, node, hovered, shown);
			}),
			HostEvent::OutsideClick {
				attachment,
				seq,
				node,
				source,
				x,
				y,
				modifiers,
			} => {
				let event = ClickEvent {
					source,
					position: point(px(x), px(y)),
					modifiers,
					click_count: 1,
				};
				self.on_views(attachment, seq, |app, window, shown| {
					app.outside_click(window, node, &event, shown);
				});
			}
			HostEvent::RangeAction {
				attachment,
				seq,
				node,
				action,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.range_action(window, node, action, shown);
			}),
			HostEvent::DismissAction {
				attachment,
				seq,
				node,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.dismiss_action(window, node, shown);
			}),
			HostEvent::CustomAction {
				attachment,
				seq,
				node,
				action,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.custom_action(window, node, &action, shown);
			}),
			HostEvent::Layout {
				attachment,
				seq,
				node,
				x,
				y,
				width,
				height,
			} => {
				let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
				self.on_views(attachment, seq, |app, window, shown| {
					app.laid_out(window, node, LayoutSpace::Parent, bounds, shown);
				});
			}
			HostEvent::LayoutInWindow {
				attachment,
				seq,
				node,
				x,
				y,
				width,
				height,
			} => {
				let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
				self.on_views(attachment, seq, |app, window, shown| {
					app.laid_out(window, node, LayoutSpace::Window, bounds, shown);
				});
			}
			HostEvent::TextLayout {
				attachment,
				seq,
				node,
				width,
				height,
				lines,
				visible_end,
				truncated,
				node_width,
				image_widths,
			} => {
				let metrics = ReportedMetrics {
					size: size(px(width), px(height)),
					line_count: lines,
					visible_end,
					truncated,
					width: node_width,
					image_widths,
				};
				self.on_views(attachment, seq, |app, window, shown| {
					app.text_laid_out(window, node, &metrics, shown);
				});
			}
			HostEvent::SelectionLayout {
				attachment,
				seq,
				node,
				layout,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.selection_laid_out(window, node, &layout, shown);
			}),
			HostEvent::Back {
				attachment,
				seq,
				node,
				gesture,
				settled,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.back(window, node, BackEvent { gesture, settled }, shown);
			}),
			HostEvent::Pointer {
				attachment,
				seq,
				node,
				phase,
				under,
				x,
				y,
			} => {
				let position = point(px(x), px(y));
				self.on_views(attachment, seq, |app, window, shown| {
					app.pointer(window, node, phase, &under, position, shown);
				});
			}
			HostEvent::RawPointer {
				attachment,
				seq,
				node,
				event,
			} => self.on_views(attachment, seq, |app, window, shown| {
				app.pointer_event(window, node, &event, shown);
			}),
			HostEvent::Scroll {
				attachment,
				node,
				x,
				y,
			} => {
				let scrolled = point(px(x), px(y));
				self.told_by(attachment, |app, window| {
					app.host_told(window, |tree| tree.scrolled(node, scrolled));
				});
			}
			HostEvent::ScrollLayout {
				attachment,
				node,
				bounds,
				max_offset,
				children,
			} => {
				let layout = ScrollLayout {
					bounds,
					max_offset,
					children,
				};
				self.told_by(attachment, |app, window| {
					app.host_told(window, |tree| tree.scroll_laid_out(node, layout));
				});
			}
			HostEvent::CanvasSize {
				attachment,
				node,
				width,
				height,
			} => {
				let laid_out = size(px(width), px(height));
				self.told_by(attachment, |app, window| {
					app.host_told(window, |tree| tree.canvas_sized(node, laid_out));
				});
			}
			HostEvent::ImageLoad {
				attachment,
				node,
				source,
				load,
				width,
				height,
				error,
			} => {
				let ended = match load {
					ImageLoad::Loading => None,
					ImageLoad::Loaded => Some(ImageLoadEvent::Loaded {
						size: size(width.into(), height.into()),
					}),
					ImageLoad::Failed => Some(ImageLoadEvent::Failed {
						error: error.into(),
					}),
				};
				self.told_by(attachment, |app, window| {
					app.image_load(window, node, &source, load, ended.as_ref());
				});
			}
			HostEvent::ListRange {
				attachment,
				node,
				version,
				start,
				end,
			} => self.told_by(attachment, |app, window| {
				app.list_range(window, node, version, start..end);
			}),
			HostEvent::ListScroll {
				attachment,
				node,
				version,
				first,
				end,
				offset,
				at_start,
				at_end,
				following,
				bounds,
				rows,
			} => {
				let scrolled = ListScrolled {
					version,
					in_sight: first..end,
					offset: px(offset),
					at_start,
					at_end,
					following,
					viewport: bounds,
					row_bounds: rows,
				};
				self.told_by(attachment, |app, window| {
					app.list_scrolled(window, node, scrolled);
				});
			}
			HostEvent::FocusChanged {
				attachment,
				seq,
				node,
				elsewhere,
			} => self.focus_changed(attachment, seq, node, elsewhere),
			HostEvent::KeyDown {
				attachment,
				key,
				event,
			} => {
				let window = self.attached(attachment).map(Attachment::window);
				let mut app = self.app.borrow_mut();
				match window {
					Some(window) => app.key_down(window, OfferedKey { id: key, event }),
					None => app.keys.unused(key),
				}
			}
			HostEvent::KeyUp { attachment, event } => {
				self.told_by(attachment, |app, window| app.key_up(window, &event));
			}
			HostEvent::WindowActive { attachment, active } => {
				self.told_by(attachment, |app, window| {
					app.window_activated(window, active);
				});
			}
			HostEvent::Started { attachment } | HostEvent::Paused { attachment } => {
				self.told_by(attachment, |app, window| {
					app.activity_changed(window, ActivityState::Started);
				});
			}
			HostEvent::Resumed { attachment } => {
				self.told_by(attachment, |app, window| {
					app.activity_changed(window, ActivityState::Resumed);
				});
			}
			HostEvent::Stopped { attachment } => {
				self.told_by(attachment, |app, window| {
					app.activity_changed(window, ActivityState::Stopped);
				});
			}
			HostEvent::Frame { attachment, time } => {
				self.told_by(attachment, |app, window| app.frame_drawn(window, time));
			}
			HostEvent::Drawn { attachment } => {
				self.told_by(attachment, App::batch_drawn);
			}
			HostEvent::RowReleased {
				attachment,
				node,
				row,
			} => self.told_by(attachment, |app, window| {
				app.row_released(window, node, row);
			}),
			HostEvent::TextChanged {
				attachment,
				seq,
				node,
				revision,
				text,
				selection,
			} => {
				let report = TextReport {
					seq,
					revision,
					change: TextChange::Edited {
						text,
						selection: selection.into(),
					},
				};
				self.told_by(attachment, |app, window| {
					app.text_reported(window, node, report);
				});
			}
			HostEvent::SelectionChanged {
				attachment,
				seq,
				node,
				revision,
				selection,
			} => {
				let report = TextReport {
					seq,
					revision,
					change: TextChange::Selected(selection.into()),
				};
				self.told_by(attachment, |app, window| {
					app.text_reported(window, node, report);
				});
			}
			HostEvent::Submit {
				attachment,
				seq,
				node,
				revision,
				text,
			} => {
				let report = TextReport {
					seq,
					revision,
					change: TextChange::Submitted(text),
				};
				self.told_by(attachment, |app, window| {
					app.text_reported(window, node, report);
				});
			}
			HostEvent::ValueChanged {
				attachment,
				seq,
				value,
				number,
			} => self.told_by(attachment, |app, window| {
				app.value_changed(window, value, number, seq);
			}),
			HostEvent::ValueSettled {
				attachment,
				value,
				token,
				settled,
			} => self.told_by(attachment, |app, window| {
				app.value_settled(window, value, token, settled);
			}),
			HostEvent::DragStarted { attachment, value } => {
				self.told_by(attachment, |app, window| app.drag_started(window, value));
			}
			HostEvent::DragReleased {
				attachment,
				value,
				released,
			} => self.told_by(attachment, |app, window| {
				app.drag_released(window, value, released);
			}),
			HostEvent::DragEnded {
				attachment,
				seq,
				value,
				ended,
			} => self.told_by(attachment, |app, window| {
				app.drag_ended(window, value, ended, seq);
			}),
			HostEvent::Reply { request, value } => {
				let app = self.app.borrow();
				app.host_requests
					.end(request, Some(Ok(HostValue::Json(value))));
			}
			HostEvent::StreamItem { request, value } => {
				let app = self.app.borrow();
				app.host_requests.item(request, HostValue::Json(value));
			}
			HostEvent::BytesReply { request, value } => {
				let app = self.app.borrow();
				app.host_requests
					.end(request, Some(Ok(HostValue::Bytes(value))));
			}
			HostEvent::BytesStreamItem { request, value } => {
				let app = self.app.borrow();
				app.host_requests.item(request, HostValue::Bytes(value));
			}
			HostEvent::StreamEnded { request } => {
				self.app.borrow().host_requests.end(request, None);
			}
			HostEvent::RequestFailed { request, error } => {
				let app = self.app.borrow();
				app.host_requests.end(request, Some(Err(error)));
			}
			HostEvent::MethodCalled {
				call,
				name,
				arguments,
			} => app_method::start(&mut self.app.borrow_mut(), call, &name, &arguments),
			HostEvent::CallCancelled { call } => self.app.borrow_mut().methods.cancel(call),
		}
	}

	/// Has `handle` handle an event on the views of the window that the host `attachment` showed
	/// when `seq` was the last batch it applied, unless the host is no longer attached or shows a
	/// window that the app removed. `handle` is given the event targets of those views, or `None`
	/// if they are the window's.
	fn on_views(
		&self, attachment: AttachmentId, seq: BatchSeq,
		handle: impl FnOnce(&mut App, WindowId, Option<&EventTargets>),
	) {
		if let Some(current) = self.attached(attachment) {
			let mut app = self.app.borrow_mut();
			handle(&mut app, current.window(), current.shown(seq));
		}
	}

	/// Records that the host `attachment` has input focus on the view of `node`, or on none, as it is
	/// `elsewhere` or nothing has it, unless the host is no longer attached, shows a window that the
	/// app removed, or was sent a batch after `seq` that moves focus.
	fn focus_changed(
		&self, attachment: AttachmentId, seq: BatchSeq, node: Option<NodeId>, elsewhere: bool,
	) {
		if let Some(current) = self.attached(attachment)
			&& !current.moved_focus_after(seq)
		{
			self.app.borrow_mut().focus_moved_on_host(
				current.window(),
				node,
				elsewhere,
				current.shown(seq),
			);
		}
	}

	/// Has `record` record in the app what the host `attachment` told of its views of the window it
	/// is given, unless the host is no longer attached or shows a window that the app removed.
	fn told_by(&self, attachment: AttachmentId, record: impl FnOnce(&mut App, WindowId)) {
		if let Some(current) = self.attached(attachment) {
			record(&mut self.app.borrow_mut(), current.window());
		}
	}

	/// The host `id` if it is attached and shows no window that the app removed, whose views are
	/// gone.
	fn attached(&self, id: AttachmentId) -> Option<&Attachment> {
		let attachment = self
			.attachments
			.iter()
			.find(|attachment| attachment.id() == id)?;
		let removed = self.app.borrow().removal_unsent(attachment.window());
		(!attachment.shows_removed(removed)).then_some(attachment)
	}

	/// Flushes the effects, renders each window if anything invalidated it, sends its host the
	/// batch of what changed, releases the entities whose last handle the render dropped, gives the
	/// host what the app asks and answers its Android code, the keys that the app could use and its
	/// answers for those it was offered, and tells the host how long the turn that `timer` times took.
	///
	/// With no host attached for it, or while that host has a batch it has not applied, a window is
	/// not rendered and stays invalidated, so the changes of every turn until then go out as one
	/// batch.
	fn finish_turn(&mut self, timer: TurnTimer) {
		self.finish_turn_with(timer, FlushDeletes::Defer);
	}

	fn finish_turn_with(&mut self, timer: TurnTimer, flush_deletes: FlushDeletes) {
		let mut app = self.app.borrow_mut();
		app.flush_effects();
		// The render of one window can put another out of date, so there are as many rounds as hosts.
		for _ in 0..self.attachments.len() {
			for attachment in &mut self.attachments {
				if let Some((header, base)) = attachment.next_batch()
					&& let Some(rendered) =
						app.render(attachment.window(), header, base, flush_deletes)
				{
					{
						let _section = TraceSection::begin(c"gpui:submit");
						self.host.submit(rendered.batch);
					}
					attachment.sent(rendered.shown, rendered.moves_focus);
					if rendered.attaches_again {
						attachment.attaches_again();
					}
				}
			}
		}
		app.release_dropped_entities();
		app.tell_fullscreen();
		for request in app.host_requests.take_unsent() {
			self.host.request(request);
		}
		if let Some(claims) = app.keys.take_changed_claims() {
			self.host.claim_keys(claims);
		}
		for (key, used) in app.keys.take_answers() {
			self.host.key_answered(key, used);
		}
		self.host.turn_took(timer.stop());
	}
}

impl Debug for Engine {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Engine")
			.field("app", &self.app)
			.field("attachments", &self.attachments)
			.finish_non_exhaustive()
	}
}

/// Times a turn, from when it is started to when it is stopped, as a section of the system trace. A
/// debug build warns of one that took longer than a frame: the host's events wait that long for the
/// app.
struct TurnTimer {
	started: Instant,
	_section: TraceSection,
}

impl TurnTimer {
	fn start(name: &'static CStr) -> Self {
		Self {
			started: Instant::now(),
			_section: TraceSection::begin(name),
		}
	}

	fn stop(self) -> Duration {
		let took = self.started.elapsed();
		if cfg!(debug_assertions) && took > FRAME {
			log::warn!("a turn took {took:?}, which is longer than a frame");
		}
		took
	}
}

#[cfg(test)]
mod tests {
	use std::sync::Arc;
	use std::sync::atomic::{AtomicUsize, Ordering};
	use std::sync::mpsc::{self, Receiver, Sender};

	use gpui_android_wire::{Batch, Header, Op, PointerPhase};

	use super::*;
	use crate::android::{EventSender, KeyId, event_queue};
	use crate::prelude::*;
	use crate::{
		ClickEvent, Entity, FocusHandle, KeyDownEvent, Keystroke, Modifiers, OperatingSystem,
		ScrollHandle, Window, WindowOptions, div,
	};

	struct RecordingHost {
		batches: Sender<Vec<u8>>,
		turns: Arc<AtomicUsize>,
	}

	impl Host for RecordingHost {
		fn submit(&mut self, batch: Vec<u8>) {
			self.batches.send(batch).unwrap();
		}

		fn turn_took(&mut self, _took: Duration) {
			self.turns.fetch_add(1, Ordering::Relaxed);
		}
	}

	struct Counter {
		count: u32,
		renders: usize,
		log: Rc<RefCell<Vec<&'static str>>>,
	}

	impl Render for Counter {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			self.renders += 1;
			let clicked = cx.listener(|counter: &mut Self, _: &ClickEvent, _, cx| {
				counter.count += 1;
				counter.log.borrow_mut().push("click");
				let log = Rc::clone(&counter.log);
				cx.defer(move |_| log.borrow_mut().push("effect"));
				cx.notify();
			});
			div().child(
				div()
					.id("add")
					.child(self.count.to_string())
					.on_click(clicked),
			)
		}
	}

	struct Harness {
		engine: Engine,
		sender: EventSender,
		queue: EventQueue,
		batches: Receiver<Vec<u8>>,
		turns: Arc<AtomicUsize>,
		log: Rc<RefCell<Vec<&'static str>>>,
		counter: Entity<Counter>,
	}

	impl Harness {
		fn new() -> Self {
			let (batch_tx, batches) = mpsc::channel();
			let turns = Arc::new(AtomicUsize::new(0));
			let log = Rc::new(RefCell::new(Vec::new()));
			let (sender, queue) = event_queue();
			let mut engine = Engine::new(
				Box::new(RecordingHost {
					batches: batch_tx,
					turns: Arc::clone(&turns),
				}),
				queue.executor(),
				Arc::new(()),
			);
			let counter = engine.turn(|cx| {
				let counter = cx.new(|_| Counter {
					count: 0,
					renders: 0,
					log: Rc::clone(&log),
				});
				let root = counter.clone();
				cx.open_window(WindowOptions::default(), |_, _| root)
					.unwrap();
				counter
			});
			Self {
				engine,
				sender,
				queue,
				batches,
				turns,
				log,
				counter,
			}
		}

		fn step(&mut self) -> bool {
			let first = self.queue.recv();
			self.engine.handle_queued(first, &mut self.queue)
		}
	}

	fn batch_header(bytes: &[u8]) -> Header {
		Batch::parse(bytes).unwrap().header()
	}

	#[test]
	fn handle_queued_drains_queued_events_and_flushes_effects_in_one_turn() {
		let mut h = Harness::new();
		for event in [
			HostEvent::Attached {
				attachment: AttachmentId(1),
				window: None,
				environment: Box::default(),
			},
			HostEvent::WindowActive {
				attachment: AttachmentId(1),
				active: true,
			},
			HostEvent::Started {
				attachment: AttachmentId(1),
			},
			HostEvent::Resumed {
				attachment: AttachmentId(1),
			},
		] {
			h.sender.send(event).unwrap();
		}

		assert!(h.step());
		assert_eq!(h.engine.turn(|cx| h.counter.read(cx).renders), 1);
		assert_eq!(batch_header(&h.batches.try_recv().unwrap()), Header {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
		});
		assert!(h.batches.try_recv().is_err());

		let turns_before = h.turns.load(Ordering::Relaxed);
		for event in [
			HostEvent::Applied {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
			},
			HostEvent::Pointer {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: None,
				phase: PointerPhase::Up,
				under: Vec::new(),
				x: 0.,
				y: 0.,
			},
			HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			},
			HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			},
		] {
			h.sender.send(event).unwrap();
		}

		assert!(h.step());
		assert_eq!(h.turns.load(Ordering::Relaxed), turns_before + 1);
		assert_eq!(h.engine.turn(|cx| h.counter.read(cx).renders), 2);
		assert_eq!(h.engine.turn(|cx| h.counter.read(cx).count), 2);
		assert_eq!(*h.log.borrow(), ["click", "effect", "click", "effect"]);
		assert_eq!(batch_header(&h.batches.try_recv().unwrap()), Header {
			attachment: AttachmentId(1),
			seq: BatchSeq(2),
		});
		assert!(h.batches.try_recv().is_err());
	}

	#[test]
	fn handle_queued_stops_before_tasks_to_preserve_fifo_order() {
		let mut h = Harness::new();
		h.sender
			.send(HostEvent::Attached {
				attachment: AttachmentId(1),
				window: None,
				environment: Box::default(),
			})
			.unwrap();
		assert!(h.step());
		let _ = h.batches.try_recv().unwrap();
		h.sender
			.send(HostEvent::Applied {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
			})
			.unwrap();
		assert!(h.step());

		let executor = h.queue.executor();
		let task_log = Rc::clone(&h.log);
		h.sender
			.send(HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			})
			.unwrap();
		executor
			.spawn(async move {
				task_log.borrow_mut().push("task");
			})
			.detach();
		h.sender
			.send(HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			})
			.unwrap();

		assert!(h.step());
		assert_eq!(*h.log.borrow(), ["click", "effect"]);

		assert!(h.step());
		assert_eq!(*h.log.borrow(), [
			"click", "effect", "task", "click", "effect"
		]);

		let Harness {
			mut engine,
			sender,
			mut queue,
			..
		} = h;
		drop(sender);
		let gone = queue.recv();
		assert!(!engine.handle_queued(gone, &mut queue));
	}

	#[test]
	fn a_host_that_attaches_to_a_removed_window_is_heard_from_its_first_report() {
		let mut h = Harness::new();
		h.sender
			.send(HostEvent::Attached {
				attachment: AttachmentId(1),
				window: None,
				environment: Box::default(),
			})
			.unwrap();
		assert!(h.step());
		h.sender
			.send(HostEvent::Detached {
				attachment: AttachmentId(1),
			})
			.unwrap();
		assert!(h.step());
		h.engine.turn(|cx| {
			let window = cx.windows()[0];
			window
				.update(cx, |_, window, _| window.remove_window())
				.unwrap();
		});

		for event in [
			HostEvent::Attached {
				attachment: AttachmentId(2),
				window: None,
				environment: Box::default(),
			},
			HostEvent::WindowActive {
				attachment: AttachmentId(2),
				active: true,
			},
		] {
			h.sender.send(event).unwrap();
		}
		assert!(h.step());
		let root = h.counter.clone();
		let active = h.engine.turn(|cx| {
			let window = cx
				.open_window(WindowOptions::default(), |_, _| root)
				.unwrap();
			window
				.update(cx, |_, window, _| window.is_window_active())
				.unwrap()
		});
		assert!(active);
	}

	fn attach_root<V: Render>(
		build: impl FnOnce(&mut Context<V>) -> V,
	) -> (
		Engine,
		EventSender,
		EventQueue,
		Receiver<Vec<u8>>,
		Entity<V>,
	) {
		let (batch_tx, batches) = mpsc::channel();
		let (sender, mut queue) = event_queue();
		let mut engine = Engine::new(
			Box::new(RecordingHost {
				batches: batch_tx,
				turns: Arc::new(AtomicUsize::new(0)),
			}),
			queue.executor(),
			Arc::new(()),
		);
		let root = engine.turn(|cx| {
			let view = cx.new(build);
			let root = view.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.unwrap();
			view
		});
		sender
			.send(HostEvent::Attached {
				attachment: AttachmentId(1),
				window: None,
				environment: Box::default(),
			})
			.unwrap();
		let first = queue.try_recv().expect("attach event is queued");
		assert!(engine.handle_queued(first, &mut queue));
		let _ = batches.try_recv().unwrap();
		sender
			.send(HostEvent::Applied {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
			})
			.unwrap();
		let applied = queue.try_recv().expect("applied event is queued");
		assert!(engine.handle_queued(applied, &mut queue));
		(engine, sender, queue, batches, root)
	}

	struct TrackablePage {
		tracked: bool,
		handle: ScrollHandle,
	}

	impl Render for TrackablePage {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			let toggle = cx.listener(|page: &mut Self, _: &ClickEvent, _, cx| {
				page.tracked = !page.tracked;
				cx.notify();
			});
			div()
				.child(
					div()
						.id("toggle")
						.child(if self.tracked { "Untrack" } else { "Track" })
						.on_click(toggle),
				)
				.child(
					div()
						.id("page")
						.overflow_y_scroll()
						.when(self.tracked, |page| page.track_scroll(&self.handle)),
				)
		}
	}

	#[test]
	fn handle_queued_renders_app_invalidation_before_scroll() {
		let (mut engine, sender, mut queue, batches, page) = attach_root(|_| TrackablePage {
			tracked: false,
			handle: ScrollHandle::new(),
		});

		for event in [
			HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			},
			HostEvent::Scroll {
				attachment: AttachmentId(1),
				node: NodeId(3),
				x: 0.,
				y: 73.,
			},
		] {
			sender.send(event).unwrap();
		}

		let click = queue.try_recv().expect("click is queued");
		assert!(engine.handle_queued(click, &mut queue));
		let retrack_batch = batches.try_recv().unwrap();
		let parsed = Batch::parse(&retrack_batch).unwrap();
		assert!(
			!parsed.ops().any(|op| matches!(op, Op::ScrollTo { .. })),
			"re-tracking before hearing the queued scroll must not emit ScrollTo"
		);
		assert_eq!(
			engine.turn(|cx| page.read(cx).handle.offset()),
			point(px(0.), px(0.))
		);

		let scroll = queue
			.try_recv()
			.expect("scroll waits for the re-track render");
		assert!(engine.handle_queued(scroll, &mut queue));
		assert_eq!(
			engine.turn(|cx| page.read(cx).handle.offset()),
			point(px(0.), px(-73.))
		);

		sender
			.send(HostEvent::Applied {
				attachment: AttachmentId(1),
				seq: BatchSeq(2),
			})
			.unwrap();
		let applied = queue.try_recv().expect("applied event is queued");
		assert!(engine.handle_queued(applied, &mut queue));
		while batches.try_recv().is_ok() {}

		for event in [
			HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(2),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			},
			HostEvent::Scroll {
				attachment: AttachmentId(1),
				node: NodeId(3),
				x: 0.,
				y: 120.,
			},
		] {
			sender.send(event).unwrap();
		}

		let untrack = queue.try_recv().expect("untrack click is queued");
		assert!(engine.handle_queued(untrack, &mut queue));
		let _ = batches.try_recv().unwrap();
		let scroll_after_untrack = queue
			.try_recv()
			.expect("scroll waits for the untrack render");
		assert!(engine.handle_queued(scroll_after_untrack, &mut queue));
		assert_eq!(
			engine.turn(|cx| page.read(cx).handle.offset()),
			point(px(0.), px(-73.)),
			"scroll after untracking must not update the detached handle"
		);
	}

	struct FocusPanel {
		open: bool,
		panel_focus: FocusHandle,
		keys_received: usize,
	}

	impl Render for FocusPanel {
		fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
			let open = cx.listener(|panel: &mut Self, _: &ClickEvent, window, cx| {
				panel.open = true;
				panel.panel_focus.focus(window, cx);
				cx.notify();
			});
			let on_key = cx.listener(|panel: &mut Self, _: &KeyDownEvent, _, _| {
				panel.keys_received += 1;
			});
			div()
				.child(div().id("open").child("Open").on_click(open))
				.when(self.open, |parent| {
					parent.child(
						div()
							.id("panel")
							.track_focus(&self.panel_focus)
							.on_key_down(on_key),
					)
				})
		}
	}

	#[test]
	fn handle_queued_renders_app_invalidation_before_key_down() {
		let (mut engine, sender, mut queue, batches, panel) = attach_root(|cx| FocusPanel {
			open: false,
			panel_focus: cx.focus_handle(),
			keys_received: 0,
		});

		for event in [
			HostEvent::Click {
				attachment: AttachmentId(1),
				seq: BatchSeq(1),
				node: NodeId(1),
				source: ClickSource::Touch,
				x: 0.,
				y: 0.,
				modifiers: Modifiers::none(),
				click_count: 1,
			},
			HostEvent::KeyDown {
				attachment: AttachmentId(1),
				key: KeyId(1),
				event: KeyDownEvent {
					keystroke: Keystroke::parse_with_os("escape", OperatingSystem::Android)
						.unwrap(),
					is_held: false,
				},
			},
		] {
			sender.send(event).unwrap();
		}

		let click = queue.try_recv().expect("click is queued");
		assert!(engine.handle_queued(click, &mut queue));
		let _ = batches.try_recv().unwrap();
		let key = queue
			.try_recv()
			.expect("key down waits for the panel render");
		assert!(engine.handle_queued(key, &mut queue));
		assert_eq!(engine.turn(|cx| panel.read(cx).keys_received), 1);
	}
}
