use std::collections::HashMap;
use std::mem;
use std::ops::Range;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use async_task::Runnable;
use gpui_android_layout::LayoutTree;
use gpui_android_wire::{
	AttachmentId, Batch, BatchSeq, CUSTOM_ACTION_SEPARATOR, ClickSource, Header, ImageLoad, NodeId,
	Op, PointerPhase, Prop, PropChange, PropId, ValueId,
};

use crate::android::{
	AppExt as _, BackEvent, CustomAction, DragEnded, DragReleased, Engine, Environment, Host,
	HostEvent, HostRequest, ImageLoadEvent, KeyClaims, KeyId, ListScrollState, PointerEvent,
	RangeAction, SelectionLayout, Settled,
};
use crate::executor::send_task;
use crate::text_layout::whole_device_pixels;
use crate::tree::ListScrolled;
use crate::{
	App, AssetSource, Bounds, DevicePixels, ForegroundExecutor, KeyDownEvent, KeyUpEvent,
	Keystroke, Modifiers, OperatingSystem, Pixels, Point, SharedString, Size, px,
};

/// How long [`TestApp::block_on`] waits for another thread before it gives the test up.
const STALLED: Duration = Duration::from_secs(60);

/// A headless app for tests: its host shows nothing and keeps each batch for the test to read.
///
/// A test attaches a host for each other window of the app by [`send`](Self::send)ing
/// [`HostEvent::Attached`]. What it has the user do is then on the host that attached last, or the
/// one that it chose since with [`use_host`](Self::use_host).
///
/// Each host checks every batch as a real one does, and panics on one a real host would refuse
/// or should never be sent. The app names no nodes until the test has it
/// [`name_nodes`](crate::android::AppExt::name_nodes), so that its batches are the same in a debug
/// and a release build.
#[derive(Debug)]
pub struct TestApp {
	engine: Engine,
	submitted: Receiver<Vec<u8>>,
	requests: Receiver<HostRequest>,
	key_claims: Receiver<KeyClaims>,
	key_answers: Receiver<(KeyId, bool)>,
	/// How many keys have gone down. The last one's id is this number.
	keys: u32,
	/// The tasks of the foreground executor that can make progress.
	tasks: Receiver<Runnable>,
	batches: Vec<Vec<u8>>,
	/// The hosts that are attached, the one that the user acts on last.
	attached: Vec<Attached>,
	acknowledges: bool,
}

/// What an attached host has been sent.
#[derive(Debug)]
struct Attached {
	id: AttachmentId,
	window: Option<SharedString>,
	scale_factor: f32,
	tree: LayoutTree,
	last_seq: Option<BatchSeq>,
	outstanding: Option<BatchSeq>,
	/// The last batch reported applied, or 0 if there is none.
	applied: BatchSeq,
	/// The test tag of each node that has one.
	tags: HashMap<NodeId, String>,
	/// The custom actions of each node that has any.
	custom_actions: HashMap<NodeId, String>,
}

struct ChannelHost {
	batches: Sender<Vec<u8>>,
	requests: Sender<HostRequest>,
	key_claims: Sender<KeyClaims>,
	key_answers: Sender<(KeyId, bool)>,
}

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.batches
			.send(batch)
			.expect("the `TestApp` that owns this host also owns the receiver");
	}

	fn request(&mut self, request: HostRequest) {
		self.requests
			.send(request)
			.expect("the `TestApp` that owns this host also owns the receiver");
	}

	fn claim_keys(&mut self, claims: KeyClaims) {
		self.key_claims
			.send(claims)
			.expect("the `TestApp` that owns this host also owns the receiver");
	}

	fn key_answered(&mut self, key: KeyId, used: bool) {
		self.key_answers
			.send((key, used))
			.expect("the `TestApp` that owns this host also owns the receiver");
	}
}

impl TestApp {
	/// Creates an app with a host attached as [`AttachmentId`] 1 in the default [`Environment`], for
	/// the window that has no name, which reports every batch applied as soon as the turn that
	/// submitted it ends.
	#[must_use]
	pub fn new() -> Self {
		Self::with_assets(())
	}

	/// Creates an app as [`TestApp::new`] does, whose assets are those of `asset_source`.
	#[must_use]
	pub fn with_assets(asset_source: impl AssetSource) -> Self {
		let (batch_sender, submitted) = mpsc::channel();
		let (request_sender, requests) = mpsc::channel();
		let (claim_sender, key_claims) = mpsc::channel();
		let (answer_sender, key_answers) = mpsc::channel();
		let (task_sender, tasks) = mpsc::channel();
		let executor = ForegroundExecutor::new(move |task| send_task(&task_sender, task));
		let mut app = Self {
			engine: Engine::new(
				Box::new(ChannelHost {
					batches: batch_sender,
					requests: request_sender,
					key_claims: claim_sender,
					key_answers: answer_sender,
				}),
				executor,
				Arc::new(asset_source),
			),
			submitted,
			requests,
			key_claims,
			key_answers,
			keys: 0,
			tasks,
			batches: Vec::new(),
			attached: Vec::new(),
			acknowledges: true,
		};
		app.update(|cx| cx.name_nodes(false));
		app.send(HostEvent::Attached {
			attachment: AttachmentId(1),
			window: None,
			environment: Box::default(),
		});
		app
	}

	/// Runs `f` as one turn: when it returns, the effects it left are flushed, each window is
	/// rendered if anything invalidated it and its host is sent what changed.
	///
	/// Effects that the turn leaves are flushed in further turns, as they are when no host event
	/// is waiting, and so are the tasks of the foreground executor that can make progress run.
	/// This does not return while effects keep causing effects or tasks keep waking tasks.
	pub fn update<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
		let result = self.engine.turn(f);
		self.run_until_parked();
		result
	}

	/// Runs the turn that `event` starts, as if the host had sent it.
	///
	/// An `Attached` or `Detached` event also changes which hosts the batches are checked
	/// against.
	///
	/// # Panics
	///
	/// Panics if a batch the engine submits is one a host would refuse, is not the next batch of
	/// the attached host that it is for, or is sent while that host still has one to report.
	pub fn send(&mut self, event: HostEvent) {
		self.deliver(event);
		self.run_until_parked();
	}

	/// Makes the host `attachment` the one that the user acts on from here on, and that
	/// [`find_tag`](Self::find_tag) looks in.
	///
	/// # Panics
	///
	/// Panics if that host is not attached.
	pub fn use_host(&mut self, attachment: AttachmentId) {
		let mut attached = self.attached.iter();
		let index = attached
			.position(|attached| attached.id == attachment)
			.expect("the host that a test uses is attached");
		self.attached[index..].rotate_left(1);
	}

	/// The host that the user acts on: the one that attached last, or that
	/// [`use_host`](Self::use_host) chose since, if one is attached.
	#[must_use]
	pub fn host(&self) -> Option<AttachmentId> {
		self.attached.last().map(|attached| attached.id)
	}

	/// Clicks the view of `node` by touch, as the host has it, which is as the last batch
	/// reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node is not clickable in that batch.
	pub fn click(&mut self, node: NodeId) {
		let attached = self
			.attached
			.last()
			.expect("a click is on a view of the host that is attached");
		self.send(HostEvent::Click {
			attachment: attached.id,
			seq: attached.applied,
			node,
			source: ClickSource::Touch,
			x: 0.,
			y: 0.,
			modifiers: Modifiers::none(),
			click_count: 1,
		});
	}

	/// Presses the view of `node`, as the host has it, for as long as a long press takes, with a
	/// finger that came down at (`x`, `y`) in the window, in pixels.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for a long press in the last
	/// batch reported applied.
	pub fn long_press(&mut self, node: NodeId, x: f32, y: f32) {
		let attached = self
			.attached
			.last()
			.expect("a long press is on a view of the host that is attached");
		self.send(HostEvent::LongPress {
			attachment: attached.id,
			seq: attached.applied,
			node,
			source: ClickSource::Touch,
			x,
			y,
		});
	}

	/// Taps the view of `node`, as the host has it, twice, the second time with a finger that came
	/// down at (`x`, `y`) in the window, in pixels.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for a double tap in the last
	/// batch reported applied.
	pub fn double_tap(&mut self, node: NodeId, x: f32, y: f32) {
		let attached = self
			.attached
			.last()
			.expect("a double tap is on a view of the host that is attached");
		self.send(HostEvent::DoubleTap {
			attachment: attached.id,
			seq: attached.applied,
			node,
			x,
			y,
		});
	}

	/// Taps the range `range`, by its index among the text's clickable ranges, of the text `node`,
	/// as the host has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the text has no clickable ranges in the last batch
	/// reported applied.
	pub fn click_text(&mut self, node: NodeId, range: u32) {
		let attached = self
			.attached
			.last()
			.expect("a tap is on a view of the host that is attached");
		self.send(HostEvent::TextClick {
			attachment: attached.id,
			seq: attached.applied,
			node,
			range,
		});
	}

	/// Long presses the range `range`, by its index among the text's long-pressable ranges, of the
	/// text `node`, as the host has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the text has no long-pressable ranges in the last batch
	/// reported applied.
	pub fn long_press_text(&mut self, node: NodeId, range: u32) {
		let attached = self
			.attached
			.last()
			.expect("a long press is on a view of the host that is attached");
		self.send(HostEvent::TextLongPress {
			attachment: attached.id,
			seq: attached.applied,
			node,
			range,
		});
	}

	/// Gives the text input `node` an item of content that `uri` reads and whose MIME type is
	/// `mime_type`, as a keyboard, a paste or a drop does on the host, which is as the last batch
	/// reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn receive_content(&mut self, node: NodeId, uri: &str, mime_type: &str) {
		let attached = self
			.attached
			.last()
			.expect("content is given to a view of the host that is attached");
		self.send(HostEvent::ReceiveContent {
			attachment: attached.id,
			seq: attached.applied,
			node,
			uri: uri.to_owned(),
			mime_type: mime_type.to_owned(),
		});
	}

	/// Chooses the action `action`, by its index among the text's selection actions, of the
	/// selection menu of the text `node` for the selection `selection`, in UTF-16 code units, as
	/// the host has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the text has no selection actions in the last batch
	/// reported applied.
	pub fn choose_selection_action(&mut self, node: NodeId, action: u32, selection: Range<u32>) {
		let attached = self
			.attached
			.last()
			.expect("a selection is in a view of the host that is attached");
		self.send(HostEvent::SelectionAction {
			attachment: attached.id,
			seq: attached.applied,
			node,
			action,
			start: selection.start,
			end: selection.end,
		});
	}

	/// Pulls the list `node` far enough down to refresh it and lets go, as the host has it, which
	/// is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the list has no refresh listener in the last batch
	/// reported applied.
	pub fn refresh_list(&mut self, node: NodeId) {
		let attached = self
			.attached
			.last()
			.expect("a pull is of a list of the host that is attached");
		self.send(HostEvent::ListRefresh {
			attachment: attached.id,
			seq: attached.applied,
			node,
		});
	}

	/// Has the list `node` start to scroll as `state` says, or stop, on a host as the last batch
	/// reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the list has no scroll state listener in the last batch
	/// reported applied.
	pub fn change_list_scroll_state(&mut self, node: NodeId, state: ListScrollState) {
		let attached = self
			.attached
			.last()
			.expect("a list that scrolls is of the host that is attached");
		self.send(HostEvent::ListScrollState {
			attachment: attached.id,
			seq: attached.applied,
			node,
			state,
		});
	}

	/// Drags the item `from` of the list `node` to `to` and lets go, on a host whose list is as of
	/// `version` and otherwise as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the list has no reorder listener in the last batch
	/// reported applied.
	pub fn reorder_list(&mut self, node: NodeId, version: u32, from: u32, to: u32) {
		let attached = self
			.attached
			.last()
			.expect("a drag is in a list of the host that is attached");
		self.send(HostEvent::ListReorder {
			attachment: attached.id,
			seq: attached.applied,
			node,
			version,
			from,
			to,
		});
	}

	/// Touches outside the overlay `node`, as the host has it, which is as the last batch reported
	/// applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn click_outside(&mut self, node: NodeId) {
		let attached = self
			.attached
			.last()
			.expect("a touch is on a view of the host that is attached");
		self.send(HostEvent::OutsideClick {
			attachment: attached.id,
			seq: attached.applied,
			node,
			source: ClickSource::Touch,
			x: 0.,
			y: 0.,
			modifiers: Modifiers::none(),
		});
	}

	/// Has an accessibility service ask for `action` on the range of the view of `node`, as the
	/// host has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node is not adjustable in that batch.
	pub fn range_action(&mut self, node: NodeId, action: RangeAction) {
		let attached = self
			.attached
			.last()
			.expect("a range action is on a view of the host that is attached");
		self.send(HostEvent::RangeAction {
			attachment: attached.id,
			seq: attached.applied,
			node,
			action,
		});
	}

	/// Has an accessibility service dismiss the view of `node`, as the host has it, which is as the
	/// last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node is not dismissable in that batch.
	pub fn dismiss_action(&mut self, node: NodeId) {
		let attached = self
			.attached
			.last()
			.expect("a dismiss is of a view of the host that is attached");
		self.send(HostEvent::DismissAction {
			attachment: attached.id,
			seq: attached.applied,
			node,
		});
	}

	/// Has an accessibility service ask for the custom action labelled `label` of the view of
	/// `node`, as the host has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node offers no such action in that batch.
	pub fn custom_action(&mut self, node: NodeId, label: &str) {
		let attached = self
			.attached
			.last()
			.expect("a custom action is of a view of the host that is attached");
		let index = attached
			.custom_actions
			.get(&node)
			.and_then(|labels| {
				labels
					.split(CUSTOM_ACTION_SEPARATOR)
					.position(|given| given == label)
			})
			.unwrap_or_else(|| panic!("the node {node:?} offers no custom action {label:?}"));
		self.send(HostEvent::CustomAction {
			attachment: attached.id,
			seq: attached.applied,
			node,
			action: CustomAction {
				index,
				label: SharedString::new(label),
			},
		});
	}

	/// Reports the view of `node`, as the host has it, laid out in `bounds`, in dp from the top
	/// left of the node it is in. The host has it as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for its frame in that batch.
	pub fn laid_out(&mut self, node: NodeId, bounds: Bounds<Pixels>) {
		let attached = self
			.attached
			.last()
			.expect("a frame is of a view of the host that is attached");
		self.send(HostEvent::Layout {
			attachment: attached.id,
			seq: attached.applied,
			node,
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
		});
	}

	/// Reports the view of `node`, as the host has it, drawn in `bounds`, in dp from the start
	/// edge and the top of the host's view. The host has it as the last batch reported applied
	/// left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for where it is in the window in
	/// that batch.
	pub fn laid_out_in_window(&mut self, node: NodeId, bounds: Bounds<Pixels>) {
		let attached = self
			.attached
			.last()
			.expect("a place in the window is of a view of the host that is attached");
		self.send(HostEvent::LayoutInWindow {
			attachment: attached.id,
			seq: attached.applied,
			node,
			x: bounds.origin.x.into(),
			y: bounds.origin.y.into(),
			width: bounds.size.width.into(),
			height: bounds.size.height.into(),
		});
	}

	/// Reports the text `node`, as the host has it, which is as the last batch reported applied left
	/// it, laid out in the `lines` lines that are shown of it, which are `size` large, up to
	/// `visible_end` of the text, in UTF-16 code units, with some of the text hidden if `truncated`.
	/// The node is as wide as the lines, and each inline image that has no width of its own is not
	/// loaded.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the text has no listener for its layout in that batch.
	pub fn text_laid_out(
		&mut self, node: NodeId, size: Size<Pixels>, lines: u32, visible_end: u32, truncated: bool,
	) {
		let attached = self
			.attached
			.last()
			.expect("a layout is of a text of the host that is attached");
		self.send(HostEvent::TextLayout {
			attachment: attached.id,
			seq: attached.applied,
			node,
			width: size.width.into(),
			height: size.height.into(),
			lines,
			visible_end,
			truncated,
			node_width: whole_device_pixels(size.width.as_f32() * attached.scale_factor),
			image_widths: Vec::new(),
		});
	}

	/// Reports the cursor of the text input `node`, as the host has it, which is as the last batch
	/// reported applied left it, drawn in `cursor`, or out of sight if that is `None`, and the letters
	/// that are selected in the boxes of `selection`.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the input has no listener for them in that batch.
	pub fn selection_laid_out(
		&mut self, node: NodeId, cursor: Option<Bounds<Pixels>>,
		selection: impl IntoIterator<Item = Bounds<Pixels>>,
	) {
		let attached = self
			.attached
			.last()
			.expect("a cursor is of a text input of the host that is attached");
		self.send(HostEvent::SelectionLayout {
			attachment: attached.id,
			seq: attached.applied,
			node,
			layout: SelectionLayout {
				cursor,
				selection: selection.into_iter().collect(),
			},
		});
	}

	/// Takes back for `node`, as the host has it, which is as the last batch reported applied left
	/// it, at the end of a predictive back gesture if `gesture`, which settled no back value.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for back in that batch.
	pub fn back(&mut self, node: NodeId, gesture: bool) {
		self.send_back(node, BackEvent {
			gesture,
			settled: false,
		});
	}

	/// Takes back for `node`, as the host has it, at the end of a predictive back gesture that
	/// moved the node's back value and settled it. The host tells the app the value's number
	/// first, which a test does with [`value_changed`](Self::value_changed).
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for back in that batch.
	pub fn settled_back(&mut self, node: NodeId) {
		self.send_back(node, BackEvent {
			gesture: true,
			settled: true,
		});
	}

	fn send_back(&mut self, node: NodeId, BackEvent { gesture, settled }: BackEvent) {
		let attached = self
			.attached
			.last()
			.expect("back is taken for a view of the host that is attached");
		self.send(HostEvent::Back {
			attachment: attached.id,
			seq: attached.applied,
			node,
			gesture,
			settled,
		});
	}

	/// Takes the pointer through `phase` at (`x`, `y`) over the view of `node` as the host has
	/// it, which is as the last batch reported applied left it. `None` is a pointer over no node
	/// that has a listener for that phase. A pointer that goes down is in the bounds of `node` and
	/// of the elements around it, and of no other.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for the mouse in that batch.
	pub fn pointer(&mut self, node: Option<NodeId>, phase: PointerPhase, x: f32, y: f32) {
		let attached = self
			.attached
			.last()
			.expect("a pointer is on the view of the host that is attached");
		self.send(HostEvent::Pointer {
			attachment: attached.id,
			seq: attached.applied,
			node,
			phase,
			under: node.into_iter().collect(),
			x,
			y,
		});
	}

	/// Has the pointers over the view of `node`, as the host has it, report `event` raw.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for raw pointers in the last batch
	/// reported applied.
	pub fn pointer_event(&mut self, node: NodeId, event: PointerEvent) {
		let attached = self
			.attached
			.last()
			.expect("a pointer is over the view of the host that is attached");
		self.send(HostEvent::RawPointer {
			attachment: attached.id,
			seq: attached.applied,
			node,
			event,
		});
	}

	/// Has a mouse start to hover over the view of `node` as the host has it, if `hovered`, or stop.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the node has no listener for a hover in the last batch
	/// reported applied.
	pub fn hover(&mut self, node: NodeId, hovered: bool) {
		let attached = self
			.attached
			.last()
			.expect("a mouse hovers over a view of the host that is attached");
		self.send(HostEvent::Hover {
			attachment: attached.id,
			seq: attached.applied,
			node,
			hovered,
		});
	}

	/// Reports the view of `node`, which scrolls, scrolled until its children are `x` dp left and
	/// `y` dp up of where they start.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn scroll(&mut self, node: NodeId, x: f32, y: f32) {
		let attached = self
			.attached
			.last()
			.expect("a scroll is of a view of the host that is attached");
		self.send(HostEvent::Scroll {
			attachment: attached.id,
			node,
			x,
			y,
		});
	}

	/// Reports the view of `node`, which scrolls, laid out at `bounds` in the window with its
	/// `children` there while it is at its start, and that it scrolls as far as `max_offset`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn scroll_laid_out(
		&mut self, node: NodeId, bounds: Bounds<Pixels>, max_offset: Point<Pixels>,
		children: &[Bounds<Pixels>],
	) {
		let attached = self
			.attached
			.last()
			.expect("a layout is of a view of the host that is attached");
		self.send(HostEvent::ScrollLayout {
			attachment: attached.id,
			node,
			bounds,
			max_offset,
			children: children.iter().copied().map(Some).collect(),
		});
	}

	/// Reports the view of the canvas `node` laid out `width` by `height` dp.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn canvas_size(&mut self, node: NodeId, width: f32, height: f32) {
		let attached = self
			.attached
			.last()
			.expect("a canvas size is of a view of the host that is attached");
		self.send(HostEvent::CanvasSize {
			attachment: attached.id,
			node,
			width,
			height,
		});
	}

	/// Reports that the load of the image at `source` for the image `node` stands as `load`, for
	/// an image of 0 by 0 pixels that is loaded and with no error for one that failed.
	/// [`image_load_ended`](Self::image_load_ended) reports an end with what its event says.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn image_load(&mut self, node: NodeId, source: &str, load: ImageLoad) {
		self.send_image_load(node, source, load, Size::default(), String::new());
	}

	/// Reports that the load of the image at `source` for the image `node` ended as `ended`.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or if a loaded image's size is less than 0.
	pub fn image_load_ended(&mut self, node: NodeId, source: &str, ended: ImageLoadEvent) {
		match ended {
			ImageLoadEvent::Loaded { size } => {
				let pixels = |length: DevicePixels| {
					u32::try_from(length.0).expect("an image is at least 0 pixels large")
				};
				let size = size.map(pixels);
				self.send_image_load(node, source, ImageLoad::Loaded, size, String::new());
			}
			ImageLoadEvent::Failed { error } => {
				let error = error.to_string();
				self.send_image_load(node, source, ImageLoad::Failed, Size::default(), error);
			}
		}
	}

	fn send_image_load(
		&mut self, node: NodeId, source: &str, load: ImageLoad, size: Size<u32>, error: String,
	) {
		let attached = self
			.attached
			.last()
			.expect("an image is loaded for a view of the host that is attached");
		self.send(HostEvent::ImageLoad {
			attachment: attached.id,
			node,
			source: source.to_owned(),
			load,
			width: size.width,
			height: size.height,
			error,
		});
	}

	/// Asks for a node for each of the rows `rows` of the list `node`, which the host has as it
	/// is after the splice that gave it `version`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn list_range(&mut self, node: NodeId, version: u32, rows: Range<u32>) {
		let attached = self
			.attached
			.last()
			.expect("rows are wanted by the host that is attached");
		self.send(HostEvent::ListRange {
			attachment: attached.id,
			node,
			version,
			start: rows.start,
			end: rows.end,
		});
	}

	/// Reports that the list `node`, which the host has as it is after the splice that gave it
	/// `version`, has the rows `in_sight` in sight with the top of the first of them `offset` dp
	/// above the top of the list, and is away from its start.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn list_scroll(&mut self, node: NodeId, version: u32, in_sight: Range<u32>, offset: f32) {
		self.send_list_scroll(node, ListScrolled {
			row_bounds: vec![None; in_sight.len()],
			version,
			in_sight,
			offset: px(offset),
			at_start: false,
			at_end: None,
			following: false,
			viewport: Bounds::default(),
		});
	}

	/// Reports that the list `node`, which the host has as it is after the splice that gave it
	/// `version`, is laid out at `viewport` in the window with the rows from `first` in sight at
	/// `rows`, and with the end of its last row at its end if `at_end`, or all its rows in it if
	/// `None`. It is at its start if `first` is its first row and that row's top is at its top.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or `rows` is empty.
	pub fn list_laid_out(
		&mut self, node: NodeId, version: u32, first: u32, viewport: Bounds<Pixels>,
		rows: &[Bounds<Pixels>], at_end: Option<bool>,
	) {
		let top = rows.first().expect("a list has a row in sight").top();
		let offset = viewport.top() - top;
		let in_sight = u32::try_from(rows.len()).expect("a list has fewer than 2^32 rows");
		self.send_list_scroll(node, ListScrolled {
			version,
			in_sight: first..first + in_sight,
			offset,
			at_start: first == 0 && offset == Pixels::ZERO,
			at_end,
			following: false,
			viewport,
			row_bounds: rows.iter().copied().map(Some).collect(),
		});
	}

	/// Reports that the list `node`, which the host has as it is after the splice that gave it
	/// `version`, is at its start with the rows `in_sight` in sight.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn list_at_start(&mut self, node: NodeId, version: u32, in_sight: Range<u32>) {
		self.send_list_scroll(node, ListScrolled {
			row_bounds: vec![None; in_sight.len()],
			version,
			in_sight,
			offset: Pixels::ZERO,
			at_start: true,
			at_end: None,
			following: false,
			viewport: Bounds::default(),
		});
	}

	/// Reports that the list `node`, which the host has as it is after the splice that gave it
	/// `version`, has the rows `in_sight` in sight with the top of the first of them `offset` dp
	/// above the top of the list, is away from its start and follows its end, as a list does that
	/// is at its end while its `ListFollowsEnd` prop is set.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn list_following(
		&mut self, node: NodeId, version: u32, in_sight: Range<u32>, offset: f32,
	) {
		self.send_list_scroll(node, ListScrolled {
			row_bounds: vec![None; in_sight.len()],
			version,
			in_sight,
			offset: px(offset),
			at_start: false,
			at_end: Some(true),
			following: true,
			viewport: Bounds::default(),
		});
	}

	fn send_list_scroll(&mut self, node: NodeId, scrolled: ListScrolled) {
		let ListScrolled {
			version,
			in_sight,
			offset,
			at_start,
			at_end,
			following,
			viewport,
			row_bounds,
		} = scrolled;
		let attached = self
			.attached
			.last()
			.expect("a list is scrolled by the host that is attached");
		self.send(HostEvent::ListScroll {
			attachment: attached.id,
			node,
			version,
			first: in_sight.start,
			end: in_sight.end,
			offset: offset.into(),
			at_start,
			at_end,
			following,
			bounds: viewport,
			rows: row_bounds,
		});
	}

	/// Lets go of `row`, a node that the host was given for a row of the list `node`.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or `row` shows no row of the list in the last batch
	/// submitted.
	pub fn release_row(&mut self, node: NodeId, row: NodeId) {
		let attached = self
			.attached
			.last_mut()
			.expect("a row is let go of by the host that is attached");
		attached.tree.release_row(node, row);
		let attachment = attached.id;
		self.send(HostEvent::RowReleased {
			attachment,
			node,
			row,
		});
	}

	/// Flushes deferred row deletions immediately, as the runtime does after an idle delay.
	pub fn flush_deferred_deletes(&mut self) {
		self.engine.flush_deferred_deletes();
		self.run_until_parked();
	}

	/// Reports input focus on the view of `node`, or on none of the host's views, as the host has
	/// them, which is as the last batch reported applied left them.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn focus_changed(&mut self, node: Option<NodeId>) {
		let attached = self
			.attached
			.last()
			.expect("focus moves among the views of the host that is attached");
		self.send(HostEvent::FocusChanged {
			attachment: attached.id,
			seq: attached.applied,
			node,
			elsewhere: false,
		});
	}

	/// Reports that the Activity that shows the host was resumed, or paused if not `resumed`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn activity_resumed(&mut self, resumed: bool) {
		let attached = self
			.attached
			.last()
			.expect("the Activity of the host that is attached is resumed or paused");
		let attachment = attached.id;
		self.send(if resumed {
			HostEvent::Resumed { attachment }
		} else {
			HostEvent::Paused { attachment }
		});
	}

	/// Reports that the Activity that shows the host was started, or stopped if not `started`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn activity_started(&mut self, started: bool) {
		let attached = self
			.attached
			.last()
			.expect("the Activity of the host that is attached is started or stopped");
		let attachment = attached.id;
		self.send(if started {
			HostEvent::Started { attachment }
		} else {
			HostEvent::Stopped { attachment }
		});
	}

	/// Reports that the host drew what it was sent, and then that it draws a frame at `time`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn frame(&mut self, time: Duration) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached draws the frame");
		let attachment = attached.id;
		self.send(HostEvent::Drawn { attachment });
		self.send(HostEvent::Frame { attachment, time });
	}

	/// Reports that the host's window gained input focus, or lost it if not `active`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn window_active(&mut self, active: bool) {
		let attached = self
			.attached
			.last()
			.expect("the window of the host that is attached has focus or not");
		self.send(HostEvent::WindowActive {
			attachment: attached.id,
			active,
		});
	}

	/// Reports that the user edited the text of the text input `node`, as the host has it, which
	/// is as the last batch reported applied left it, to `text` of `revision`, with the cursor at
	/// its end.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn edit_text(&mut self, node: NodeId, revision: u32, text: &str) {
		let attached = self
			.attached
			.last()
			.expect("the user edits a view of the host that is attached");
		let end = u32::try_from(text.encode_utf16().count())
			.expect("a text on the wire is shorter than 4 GiB");
		self.send(HostEvent::TextChanged {
			attachment: attached.id,
			seq: attached.applied,
			node,
			revision,
			text: text.to_owned(),
			selection: end..end,
		});
	}

	/// Reports that the user selected `selection`, in UTF-16 code units, of the text of `revision`
	/// of the text input `node`, as the host has it, which is as the last batch reported applied
	/// left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn select_text(&mut self, node: NodeId, revision: u32, selection: Range<u32>) {
		let attached = self
			.attached
			.last()
			.expect("the user selects in a view of the host that is attached");
		self.send(HostEvent::SelectionChanged {
			attachment: attached.id,
			seq: attached.applied,
			node,
			revision,
			selection,
		});
	}

	/// Reports that the host moved the driven value `value` to `number`, as the host has it, which
	/// is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn value_changed(&mut self, value: ValueId, number: f32) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached moves its values");
		self.send(HostEvent::ValueChanged {
			attachment: attached.id,
			seq: attached.applied,
			value,
			number,
		});
	}

	/// Reports that the animation `token` of the driven value `value` ended as `settled` says.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn value_settled(&mut self, value: ValueId, token: u32, settled: Settled) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached moves its values");
		self.send(HostEvent::ValueSettled {
			attachment: attached.id,
			value,
			token,
			settled,
		});
	}

	/// Reports that a finger took the driven value `value` to move it, as the host does as a drag
	/// or a pinch of it starts.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn drag_started(&mut self, value: ValueId) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached runs its drags");
		self.send(HostEvent::DragStarted {
			attachment: attached.id,
			value,
		});
	}

	/// Reports that the finger let go of the driven value `value` as `released` says, as the host
	/// does as a drag or a pinch of it lets it go.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn drag_released(&mut self, value: ValueId, released: DragReleased) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached runs its drags");
		self.send(HostEvent::DragReleased {
			attachment: attached.id,
			value,
			released,
		});
	}

	/// Reports that a drag of the driven value `value` ended as `ended` says, as the host has it,
	/// which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn drag_ended(&mut self, value: ValueId, ended: DragEnded) {
		let attached = self
			.attached
			.last()
			.expect("the host that is attached runs its drags");
		self.send(HostEvent::DragEnded {
			attachment: attached.id,
			seq: attached.applied,
			value,
			ended,
		});
	}

	/// Reports that the user submitted `text` of `revision` in the text input `node`, as the host
	/// has it, which is as the last batch reported applied left it.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn submit_text(&mut self, node: NodeId, revision: u32, text: &str) {
		let attached = self
			.attached
			.last()
			.expect("the user submits in a view of the host that is attached");
		self.send(HostEvent::Submit {
			attachment: attached.id,
			seq: attached.applied,
			node,
			revision,
			text: text.to_owned(),
		});
	}

	/// Reports that the host's view or the screen it is on changed to `environment`.
	///
	/// # Panics
	///
	/// Panics if no host is attached.
	pub fn environment_changed(&mut self, environment: Environment) {
		let attached = self
			.attached
			.last()
			.expect("the view of the host that is attached changed");
		self.send(HostEvent::Environment {
			attachment: attached.id,
			environment: Box::new(environment),
		});
	}

	/// Presses the key of `keystroke`, which [`Keystroke::parse_with_os`] reads, and offers it to the app
	/// whether or not it is one that the app could use. Returns what the app's answer calls it.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or `keystroke` does not parse.
	pub fn key_down(&mut self, keystroke: &str) -> KeyId {
		let attached = self
			.attached
			.last()
			.expect("a key goes down in the window of the host that is attached");
		self.keys += 1;
		let key = KeyId(self.keys);
		self.send(HostEvent::KeyDown {
			attachment: attached.id,
			key,
			event: KeyDownEvent {
				keystroke: Keystroke::parse_with_os(keystroke, OperatingSystem::Android)
					.expect("the test names a key"),
				is_held: false,
			},
		});
		key
	}

	/// Lets go of the key of `keystroke`, which [`Keystroke::parse_with_os`] reads.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or `keystroke` does not parse.
	pub fn key_up(&mut self, keystroke: &str) {
		let attached = self
			.attached
			.last()
			.expect("a key comes up in the window of the host that is attached");
		self.send(HostEvent::KeyUp {
			attachment: attached.id,
			event: KeyUpEvent {
				keystroke: Keystroke::parse_with_os(keystroke, OperatingSystem::Android)
					.expect("the test names a key"),
			},
		});
	}

	/// Returns the keys that the app could use, if it has told the host of them since the last call.
	pub fn take_key_claims(&mut self) -> Option<KeyClaims> {
		self.key_claims.try_iter().last()
	}

	/// Returns whether the app used each key that it has answered for since the last call, oldest first.
	pub fn take_key_answers(&mut self) -> Vec<(KeyId, bool)> {
		self.key_answers.try_iter().collect()
	}

	/// Stops the host reporting batches applied. From here on the test reports them itself, with
	/// [`send`](Self::send).
	pub fn hold_acknowledgements(&mut self) {
		self.acknowledges = false;
	}

	/// Returns the batches submitted since the last call, to whichever host, oldest first.
	pub fn take_batches(&mut self) -> Vec<Vec<u8>> {
		mem::take(&mut self.batches)
	}

	/// The node that has `tag` as its test tag, as
	/// [`AccessibleElement::test_tag`](crate::android::AccessibleElement::test_tag) gives it, in the batches sent to
	/// the attached host, if one has.
	///
	/// # Panics
	///
	/// Panics if more than one node has it.
	#[must_use]
	pub fn find_tag(&self, tag: &str) -> Option<NodeId> {
		let tags = &self.attached.last()?.tags;
		let mut tagged = tags.iter().filter(|(_, given)| *given == tag);
		let (&node, _) = tagged.next()?;
		assert!(
			tagged.next().is_none(),
			"a test finds a node by a tag that no other node has, and more than one has {tag:?}"
		);
		Some(node)
	}

	/// Returns what the app asked of its Android code and answered it since the last call, oldest first.
	/// The test answers, and calls the app's methods, with [`send`](Self::send).
	pub fn take_host_requests(&mut self) -> Vec<HostRequest> {
		self.requests.try_iter().collect()
	}

	/// Runs turns until nothing is left that starts one: no batch for the host to report applied,
	/// no pending effect, and no task of the foreground executor that can make progress.
	///
	/// [`update`](Self::update) and [`send`](Self::send) end with this. A test calls it after
	/// something outside the app, such as another thread, woke a task.
	///
	/// # Panics
	///
	/// Panics as [`send`](Self::send) does on a batch that the engine should not have submitted.
	pub fn run_until_parked(&mut self) {
		loop {
			if let Ok(batch) = self.submitted.try_recv() {
				let header = self.check(&batch);
				self.batches.push(batch);
				if self.acknowledges {
					self.deliver(HostEvent::Applied {
						attachment: header.attachment,
						seq: header.seq,
					});
				}
			} else if let Ok(task) = self.tasks.try_recv() {
				self.engine.run_task(task);
			} else if self.engine.has_pending_effects() {
				self.engine.turn(|_| {});
			} else {
				break;
			}
		}
	}

	/// Spawns `future` on the foreground executor and runs turns until it returns its value.
	///
	/// Whenever nothing is left that starts a turn, this waits for another thread to wake a task
	/// of the foreground executor, as a task of the background executor or a timer does when it
	/// finishes.
	///
	/// # Panics
	///
	/// Panics if the future is not done and no thread wakes a task for a minute, and as
	/// [`send`](Self::send) does on a batch that the engine should not have submitted.
	pub fn block_on<R: 'static>(&mut self, future: impl Future<Output = R> + 'static) -> R {
		let mut task = self.update(|cx| cx.foreground_executor().spawn(future));
		loop {
			let mut cx = Context::from_waker(Waker::noop());
			if let Poll::Ready(output) = Pin::new(&mut task).poll(&mut cx) {
				return output;
			}
			let woken = self
				.tasks
				.recv_timeout(STALLED)
				.expect("the future waits for something that happens within a minute");
			self.engine.run_task(woken);
			self.run_until_parked();
		}
	}

	fn deliver(&mut self, event: HostEvent) {
		match event {
			HostEvent::Attached {
				attachment,
				ref window,
				ref environment,
			} => {
				self.attached.retain(|attached| attached.window != *window);
				self.attached.push(Attached {
					id: attachment,
					window: window.clone(),
					scale_factor: environment.scale_factor,
					tree: LayoutTree::new(environment.scale_factor),
					last_seq: None,
					outstanding: None,
					applied: BatchSeq(0),
					tags: HashMap::new(),
					custom_actions: HashMap::new(),
				});
			}
			HostEvent::Detached { attachment } => {
				self.attached.retain(|attached| attached.id != attachment);
			}
			HostEvent::Applied { attachment, seq } => {
				let mut attached = self.attached.iter_mut();
				if let Some(attached) = attached.find(|attached| attached.id == attachment) {
					let reported = attached
						.outstanding
						.take_if(|outstanding| *outstanding == seq);
					attached.applied = reported.unwrap_or(attached.applied);
				}
			}
			HostEvent::Click { .. }
			| HostEvent::LongPress { .. }
			| HostEvent::DoubleTap { .. }
			| HostEvent::TextClick { .. }
			| HostEvent::TextLongPress { .. }
			| HostEvent::ReceiveContent { .. }
			| HostEvent::SelectionAction { .. }
			| HostEvent::ListRefresh { .. }
			| HostEvent::ListScrollState { .. }
			| HostEvent::ListReorder { .. }
			| HostEvent::OutsideClick { .. }
			| HostEvent::RangeAction { .. }
			| HostEvent::DismissAction { .. }
			| HostEvent::CustomAction { .. }
			| HostEvent::Layout { .. }
			| HostEvent::LayoutInWindow { .. }
			| HostEvent::TextLayout { .. }
			| HostEvent::SelectionLayout { .. }
			| HostEvent::Back { .. }
			| HostEvent::Pointer { .. }
			| HostEvent::RawPointer { .. }
			| HostEvent::Hover { .. }
			| HostEvent::Scroll { .. }
			| HostEvent::ScrollLayout { .. }
			| HostEvent::CanvasSize { .. }
			| HostEvent::ImageLoad { .. }
			| HostEvent::ListRange { .. }
			| HostEvent::ListScroll { .. }
			| HostEvent::RowReleased { .. }
			| HostEvent::FocusChanged { .. }
			| HostEvent::KeyDown { .. }
			| HostEvent::KeyUp { .. }
			| HostEvent::WindowActive { .. }
			| HostEvent::Resumed { .. }
			| HostEvent::Paused { .. }
			| HostEvent::Started { .. }
			| HostEvent::Stopped { .. }
			| HostEvent::Frame { .. }
			| HostEvent::Drawn { .. }
			| HostEvent::TextChanged { .. }
			| HostEvent::SelectionChanged { .. }
			| HostEvent::Submit { .. }
			| HostEvent::ValueChanged { .. }
			| HostEvent::ValueSettled { .. }
			| HostEvent::DragStarted { .. }
			| HostEvent::DragReleased { .. }
			| HostEvent::DragEnded { .. }
			| HostEvent::Environment { .. }
			| HostEvent::Reply { .. }
			| HostEvent::StreamItem { .. }
			| HostEvent::BytesReply { .. }
			| HostEvent::BytesStreamItem { .. }
			| HostEvent::StreamEnded { .. }
			| HostEvent::RequestFailed { .. }
			| HostEvent::MethodCalled { .. }
			| HostEvent::CallCancelled { .. } => {}
		}
		self.engine.handle(event);
	}

	fn check(&mut self, batch: &[u8]) -> Header {
		let batch = Batch::parse(batch).expect("the engine writes well-formed batches");
		let header = batch.header();
		let attached = self
			.attached
			.iter_mut()
			.find(|attached| attached.id == header.attachment)
			.expect("the engine sends batches only to the hosts that are attached");
		assert_eq!(
			attached.outstanding, None,
			"the engine waits for a batch to be applied before it sends the next"
		);
		let expected = attached.last_seq.map_or(1, |seq| seq.0 + 1);
		assert_eq!(
			header.seq,
			BatchSeq(expected),
			"batches are numbered from 1 with no gaps"
		);
		attached
			.tree
			.apply(&batch)
			.expect("the engine's batches leave a well-formed tree");
		for op in batch.ops() {
			match op {
				Op::SetProps { node, props } => {
					for change in props {
						match change {
							PropChange::Set(Prop::TestTag(tag)) if !tag.is_empty() => {
								attached.tags.insert(node, tag.to_owned());
							}
							PropChange::Set(Prop::TestTag(_))
							| PropChange::Reset(PropId::TestTag) => {
								attached.tags.remove(&node);
							}
							PropChange::Set(Prop::CustomActions(labels)) => {
								attached.custom_actions.insert(node, labels.to_owned());
							}
							PropChange::Reset(PropId::CustomActions) => {
								attached.custom_actions.remove(&node);
							}
							_ => {}
						}
					}
				}
				Op::Delete { node } => {
					attached.tags.remove(&node);
					attached.custom_actions.remove(&node);
				}
				_ => {}
			}
		}
		attached.last_seq = Some(header.seq);
		attached.outstanding = Some(header.seq);
		header
	}
}

impl Default for TestApp {
	fn default() -> Self {
		Self::new()
	}
}
