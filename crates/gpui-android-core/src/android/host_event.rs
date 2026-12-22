use std::ops::Range;
use std::time::Duration;

use gpui_android_wire::{
	AttachmentId, BatchSeq, ClickSource, ImageLoad, NodeId, PointerPhase, ValueId,
};

use crate::android::{
	AppCallId, CustomAction, DragEnded, DragReleased, Environment, HostError, KeyId,
	ListScrollState, PointerEvent, RangeAction, RequestId, SelectionLayout, Settled,
};
use crate::{Bounds, KeyDownEvent, KeyUpEvent, Modifiers, Pixels, Point, SharedString};

/// What a host tells the engine. Each event starts a turn on the app thread.
///
/// Every event but the last six names the attachment it comes from, which is of one window, and one
/// from an attachment that has ended is dropped. Those six are of the calls that the app and its
/// Android code make of each other, which need no attachment and outlive them: four answer a
/// [`HostRequest`](crate::android::HostRequest), and are dropped if the app has dropped the
/// request.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum HostEvent {
	/// A host with no views yet is ready to show a window in `environment`. It replaces the host
	/// attached for that window before, if there is one, and its first batch builds the whole tree.
	/// The hosts of other windows stay attached.
	Attached {
		attachment: AttachmentId,
		/// The [`name`](crate::WindowOptions::name) of the window. The host is sent nothing until
		/// the app opens the window.
		window: Option<SharedString>,
		environment: Box<Environment>,
	},
	/// What the host's view is and the screen it is on changed to `environment`. The app is not
	/// told of a change that another follows before it has handled the first.
	Environment {
		attachment: AttachmentId,
		environment: Box<Environment>,
	},
	/// The host is gone. Its window is not rendered until another attaches for it.
	Detached { attachment: AttachmentId },
	/// The host applied batch `seq`, so the next one can be sent.
	Applied {
		attachment: AttachmentId,
		seq: BatchSeq,
	},
	/// `source` clicked the view of `node` when `seq` was the last batch the host had applied, or
	/// 0 if it had applied none. Only a node whose `Clickable` prop is set is clicked.
	Click {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		source: ClickSource,
		/// Where the finger or the mouse was as it lifted, or the bottom left corner of the view if
		/// neither made the click, in dp from the edge of the host's view that a line of text starts
		/// at.
		x: f32,
		/// As `x`, in dp from the top of the host's view.
		y: f32,
		/// The modifiers that were held, if `source` is a mouse.
		modifiers: Modifiers,
		/// How many clicks in a row this is there, or 1 if neither a finger nor a mouse made it.
		click_count: u32,
	},
	/// `source` pressed the view of `node` for as long as Android's long press takes when `seq`
	/// was the last batch the host had applied, or 0 if it had applied none. Only a node whose
	/// `LongPressable` prop is set is reported, and the press makes no click.
	LongPress {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		source: ClickSource,
		/// Where the finger or the mouse came down, in dp from the edge of the host's view that a
		/// line of text starts at, if `source` is one of them.
		x: f32,
		/// Where the finger or the mouse came down, in dp from the top of the host's view, if
		/// `source` is one of them.
		y: f32,
	},
	/// A touch tapped the view of `node` twice when `seq` was the last batch the host had applied,
	/// or 0 if it had applied none. Only a node whose `DoubleTappable` prop is set is reported, and
	/// neither tap is reported as a click.
	DoubleTap {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		/// Where the second tap came down, in dp from the edge of the host's view that a line of text
		/// starts at.
		x: f32,
		/// Where the second tap came down, in dp from the top of the host's view.
		y: f32,
	},
	/// A touch tapped the range `range` of the text `node`, its index among the text's
	/// `ClickableRanges`, when `seq` was the last batch the host had applied, or 0 if it had
	/// applied none. A tap on parts of the text that ranges share is reported once for each.
	TextClick {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		range: u32,
	},
	/// A touch long pressed the range `range` of the text `node`, its index among the text's
	/// `LongPressRanges`, when `seq` was the last batch the host had applied, or 0 if it had applied
	/// none. A long press on parts of the text that ranges share is reported once for each.
	TextLongPress {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		range: u32,
	},
	/// The user gave the text input `node` an item of content of one of its `ReceivedContentTypes`,
	/// which `uri` reads and whose MIME type is `mime_type`, when `seq` was the last batch the host
	/// had applied, or 0 if it had applied none.
	ReceiveContent {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		uri: String,
		mime_type: String,
	},
	/// The user chose the action `action`, its index among the text's `SelectionActions`, of the
	/// selection menu of the text `node` for the selection from `start` to `end`, in UTF-16 code
	/// units of the text, when `seq` was the last batch the host had applied, or 0 if it had
	/// applied none.
	SelectionAction {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		action: u32,
		start: u32,
		end: u32,
	},
	/// The user let go of a pull of the list `node` far enough down to refresh it when `seq` was the
	/// last batch the host had applied, or 0 if it had applied none. Only a list whose
	/// `ListRefreshable` prop is set is pulled, and the host shows that it refreshes until a
	/// `ListRefreshed` op answers the pull.
	ListRefresh {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
	},
	/// The list `node` started to scroll as `state` says, or stopped, when `seq` was the last batch
	/// the host had applied, or 0 if it had applied none. Only a list whose
	/// `ListScrollStateReported` prop is set reports it.
	ListScrollState {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		state: ListScrollState,
	},
	/// The user let go of the row `from` of the list `node` at `to`, having dragged it there, when
	/// `seq` was the last batch the host had applied, or 0 if it had applied none, and the list
	/// was as of `version`. Only a list whose `ListReorderable` prop is set is dragged. Until a
	/// `ListMove` op of `from` to `to` at the next version answers the drag, the host shows the
	/// row at `to`, and the rows of any `ListRows` op where they are after the drag. Any other op
	/// that gives the list a version first undoes the drag, as the app does not take a drag of a
	/// list it has other changes of to tell the host.
	ListReorder {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		version: u32,
		from: u32,
		to: u32,
	},
	/// A touch went down and came up on the overlay `node` that blocks what is beneath it and on
	/// none of its children, or went down outside the overlay `node` that does not, when `seq` was
	/// the last batch the host had applied, or 0 if it had applied none. A host reports it on any
	/// overlay, whatever its listeners.
	OutsideClick {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		/// Whether it was a finger or a mouse.
		source: ClickSource,
		/// Where it was, in dp from the edge of the host's view that a line of text starts at.
		x: f32,
		/// Where it was, in dp from the top of the host's view.
		y: f32,
		/// The modifiers that were held, if `source` is a mouse.
		modifiers: Modifiers,
	},
	/// An accessibility service asked for `action` on the range of the view of `node` when `seq`
	/// was the last batch the host had applied, or 0 if it had applied none. Only a node whose
	/// `Adjustable` prop is set and that has a `ValueRange` is asked, and a value that is set is in
	/// that range.
	RangeAction {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		action: RangeAction,
	},
	/// An accessibility service asked to dismiss the view of `node` when `seq` was the last batch
	/// the host had applied, or 0 if it had applied none. Only a node whose `Dismissable` prop is
	/// set is asked.
	DismissAction {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
	},
	/// An accessibility service asked for `action` of the view of `node` when `seq` was the last
	/// batch the host had applied, or 0 if it had applied none. Only a node whose `CustomActions`
	/// prop has the action is asked.
	CustomAction {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		action: CustomAction,
	},
	/// The host laid the view of `node` out `width` by `height` dp, `x` dp right and `y` dp down
	/// of the top left of the node it is in, before that node scrolls it, when `seq` was the last
	/// batch the host had applied, or 0 if it had applied none.
	///
	/// A host reports the frame of a node whose `ReportsLayout` prop is set once it lays the
	/// node out, and again whenever the frame changes. The app is not told of a report that
	/// another for the same node follows at once, before it has handled the first.
	Layout {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		x: f32,
		y: f32,
		width: f32,
		height: f32,
	},
	/// The host draws the view of `node` `width` by `height` dp, `x` dp from the start edge and
	/// `y` dp down from the top of the host's view, after the nodes it is in scroll it and it and
	/// they are translated, when `seq` was the last batch the host had applied, or 0 if it had
	/// applied none.
	///
	/// A host reports where a node whose `ReportsLayoutInWindow` prop is set is once it lays the
	/// node out, and again before it draws a frame in which that changed. The app is not told of
	/// a report that another for the same node follows at once, before it has handled the first.
	LayoutInWindow {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		x: f32,
		y: f32,
		width: f32,
		height: f32,
	},
	/// The host laid the text of `node` out when `seq` was the last batch the host had applied, or 0
	/// if it had applied none, in the `lines` lines that it shows of it, which are `height` dp high
	/// together and the widest of which is `width` dp wide. The part it shows ends `visible_end`
	/// UTF-16 code units into the text, and `truncated` says that a line clamp or an ellipsis hides
	/// some of it, which can be before that end.
	///
	/// `node_width` is the width of the node in device pixels, and `image_widths` that of each inline
	/// image that its image gives its width, in the order they are in the text: with them the host's
	/// [`TextLayouts`](crate::android::TextLayouts) lays the text out in the same way.
	///
	/// A host reports the layout of a text whose `ReportsTextLayout` prop is set once it lays the
	/// text out after a batch that changes the text or how it is laid out, and again whenever that
	/// changes. The app is not told of a report that another for the same node follows at once,
	/// before it has handled the first.
	TextLayout {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		width: f32,
		height: f32,
		lines: u32,
		visible_end: u32,
		truncated: bool,
		node_width: u32,
		image_widths: Vec<u32>,
	},
	/// The host drew the cursor and the selection of the text input `node` where `layout` says when
	/// `seq` was the last batch the host had applied, or 0 if it had applied none.
	///
	/// A host reports them for an input whose `ReportsSelectionLayout` prop is set once it draws the
	/// input, and again whenever they move. The app is not told of a report that another for the same
	/// node follows at once, before it has handled the first.
	SelectionLayout {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		layout: SelectionLayout,
	},
	/// The host took back for `node` when `seq` was the last batch the host had applied, or 0 if
	/// it had applied none: of the nodes whose `BackHandler` prop is set and that are not hidden
	/// or in a hidden node, the one last in the order that prop gives. `gesture` says that back
	/// ends a predictive back gesture that Android showed the progress of, and `settled` that the
	/// gesture moved the node's back value and the host settled it, after telling the app its
	/// number.
	Back {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		gesture: bool,
		settled: bool,
	},
	/// The pointer went through `phase` when `seq` was the last batch the host had applied, or 0
	/// if it had applied none. The pointer is the first finger of a touch, and the app is told
	/// of no other, or a mouse or a stylus, which also hovers.
	///
	/// `node` is the innermost node under the pointer whose `PointerEvents` prop asks for that
	/// phase, if there is one. A pointer that moves over no such node is not reported. The app is not
	/// told of a move that another move follows before it has handled the first.
	Pointer {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: Option<NodeId>,
		phase: PointerPhase,
		/// The nodes with a `PointerEvents` prop whose views a pointer that goes down is in the
		/// bounds of, whatever is over them, and none in another phase.
		under: Vec<NodeId>,
		/// In dp from the edge of the host's view that a line of text starts at.
		x: f32,
		/// In dp from the top of the host's view.
		y: f32,
	},
	/// A pointer over the view of `node` did what `event` says when `seq` was the last batch the host
	/// had applied, or 0 if it had applied none. Only a node whose `RawPointer` prop is set is
	/// reported, and of the nodes under the pointer that have it the innermost, out to one that
	/// occludes. A host reports each pointer of a touch whose first finger came down on the view to
	/// that node, from then until the last lifts or the touch is cancelled, and a pointer that
	/// hovers or scrolls over the view, each as Android reports it.
	RawPointer {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		event: PointerEvent,
	},
	/// A mouse or a stylus started to hover over the view of `node` if `hovered`, and stopped if not,
	/// when `seq` was the last batch the host had applied, or 0 if it had applied none. Only a node
	/// whose `ReportsHover` prop is set is reported. The hover ends as a button or the stylus goes
	/// down, and the end of one over a node that is gone is not reported.
	Hover {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		hovered: bool,
	},
	/// The view of `node`, which scrolls, has its children `x` dp left and `y` dp up of where
	/// they start. A host reports it when that changes, and when it has run a `ScrollTo` op
	/// whether or not that changed it. The app is not told of a report that another for the same
	/// node follows before it has handled the first.
	Scroll {
		attachment: AttachmentId,
		node: NodeId,
		x: f32,
		y: f32,
	},
	/// The view of `node`, which scrolls, is laid out at `bounds` in the window, in dp, and
	/// scrolls until its children are `max_offset` left and up of where they start, which is 0 on
	/// an axis that it does not scroll along. Each of its `children` is laid out there in the
	/// window while the node is at its start, or is `None` for an overlay. The left of each is
	/// from the left of the window, or its right in a right-to-left layout, and without what a
	/// transform of the node, the child or an element around them moves or scales.
	///
	/// A host reports it of a node whose `ReportsScrollLayout` prop is set once it lays the node
	/// out, and again as that changes, though not of a node that is laid out with no size, as a
	/// hidden one is. While an animation lays it out in every frame, the host reports it as that
	/// starts and once it is at rest.
	ScrollLayout {
		attachment: AttachmentId,
		node: NodeId,
		bounds: Bounds<Pixels>,
		max_offset: Point<Pixels>,
		children: Vec<Option<Bounds<Pixels>>>,
	},
	/// The host lays the view of the canvas `node` out `width` by `height` dp, which is not the
	/// size of the display list it was last given for the node. A host reports it once it lays
	/// the node out at a size a pixel or more off that one and off the size it last reported
	/// for that list. The app is not told of a report that another for the same node follows
	/// before it has handled the first.
	CanvasSize {
		attachment: AttachmentId,
		node: NodeId,
		width: f32,
		height: f32,
	},
	/// The host's load of the image at `source` for the image `node`, whose `ReportsImageLoad`
	/// prop is set, stands as `load`. A host reports that it is loading once that has taken 200
	/// ms, and each time it ends. It reports where the load stands again when it is given that
	/// prop after the fact. The app drops a report of a source that the node no longer has.
	///
	/// A loaded image is `width` by `height` of its own pixels, or the part of it that the node's
	/// `ImageSourceRect` cuts is, and `error` says what went wrong with an image that failed to
	/// load. The size is 0 by 0 and `error` is empty otherwise.
	ImageLoad {
		attachment: AttachmentId,
		node: NodeId,
		source: String,
		load: ImageLoad,
		width: u32,
		height: u32,
		error: String,
	},
	/// The host wants a node for each of the rows from `start` up to `end` of the list `node`,
	/// as the list is after the `ListSplice`, `ListScrollTo` or `ListScrollToStart` op that gave
	/// it `version`, or 0 if it has run none on the list. They are the rows it shows and some
	/// around them.
	///
	/// A host reports it when those rows change. A `ListSplice` op leaves a host wanting those of
	/// them that come before the op's `start` and, if `start` is among them or right after them,
	/// as many of the rows that the op inserts as it wanted rows, which it does not report. The
	/// app makes the same of a report of a list as it was before splices the host has yet to
	/// run. The app is not told of a report that another for the same list follows before it has
	/// handled the first.
	ListRange {
		attachment: AttachmentId,
		node: NodeId,
		version: u32,
		start: u32,
		end: u32,
	},
	/// The list `node`, as it is after the `ListSplice`, `ListScrollTo` or `ListScrollToStart` op
	/// that gave it `version`, or 0 if the host has run none on it, has the rows from `first` up
	/// to `end` in sight, and the top of the row `first` is `offset` dp above the top of the list.
	/// `at_start` says that the list is at its start: its first row is at its top or, if the
	/// list is aligned to its bottom, its last row is at its bottom. A list that has no rows is
	/// at its start. `at_end` says whether the end of the list's last row is at the end of the
	/// list, past its padding there, and is `None` while all its rows fit in it. `following` says
	/// that the list follows its end, as its `ListFollowsEnd` prop has it do while it is there.
	/// `bounds` are where the list is laid out in the window, in dp, and `rows` where each of the
	/// rows from `first` up to `end` is, or `None` for one that the host has yet to lay out, each
	/// from the left of the window, or its right in a right-to-left layout, and without what a
	/// transform of the row, the list or an element around it moves or scales.
	///
	/// A host reports it when any of that changes, but not of a list that it has yet to scroll
	/// to where a `ListScrollTo` op said, as the splices since moved that, and that has not been
	/// scrolled since. The app takes a report of a list as it was before splices the host has yet
	/// to run for where those splices leave the list, and drops one of a list as it was before an
	/// op to scroll it that the host has yet to run. The app is not told of a report that another
	/// for the same list follows before it has handled the first.
	ListScroll {
		attachment: AttachmentId,
		node: NodeId,
		version: u32,
		first: u32,
		end: u32,
		offset: f32,
		at_start: bool,
		at_end: Option<bool>,
		following: bool,
		bounds: Bounds<Pixels>,
		rows: Vec<Option<Bounds<Pixels>>>,
	},
	/// Input focus moved to the view of `node`, or to none of the host's views, when `seq` was the
	/// last batch the host had applied, or 0 if it had applied none. A host reports it when focus
	/// moves to another view, and after it applies a batch that has a `Focus` or `Blur` op,
	/// whether or not that moved focus. When focus left a view that is gone, a host reports that first,
	/// also if another view has focus by then.
	///
	/// The app drops a report made before the host applied a batch that moves focus, and one made
	/// after the app moved focus and before it sent the batch that moves it. A report on a view
	/// whose node the host has yet to apply a batch to is of what that batch has the node show.
	FocusChanged {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: Option<NodeId>,
		/// Whether focus moved to a view around the host's or beside it.
		elsewhere: bool,
	},
	/// The host's window gained input focus, or lost it. A host reports it when that changes,
	/// and once it attaches if its window has focus then. Until then, and once the host
	/// detaches, its window is not active.
	WindowActive {
		attachment: AttachmentId,
		active: bool,
	},
	/// The Activity that shows the host was resumed. A host reports it when that happens, and once
	/// it attaches if its Activity is resumed then. Until then, and once the host detaches, its
	/// window is paused.
	Resumed { attachment: AttachmentId },
	/// The Activity that shows the host was paused.
	Paused { attachment: AttachmentId },
	/// The Activity that shows the host was started, so that it is visible. A host reports it when
	/// that happens, and once it attaches if its Activity is started then. Until then, and once the
	/// host detaches, its window is stopped.
	Started { attachment: AttachmentId },
	/// The Activity that shows the host was stopped, so that it is no longer visible.
	Stopped { attachment: AttachmentId },
	/// The host drew a frame at `time`, as Android's `Choreographer` tells: since an arbitrary
	/// point that stays the same while the app's process runs. A host tells of the frame that it
	/// applies a batch that has a `RequestFrame` op in, or of the first frame once its Activity is
	/// started if it is stopped then.
	Frame {
		attachment: AttachmentId,
		time: Duration,
	},
	/// The host has laid out and drawn what it was sent. A host tells it once for a batch that has a
	/// `RequestDrawn` op in: after the frame that the batch is laid out in, or the first frame once its
	/// Activity is started if it is stopped then.
	Drawn { attachment: AttachmentId },
	/// The key that the host calls `key` went down. A host offers the app those that
	/// [`Host::claim_keys`](crate::android::Host::claim_keys) says it could use, and those that go down
	/// while one waits for its answer, and is told of each whether the app used it with
	/// [`Host::key_answered`](crate::android::Host::key_answered).
	KeyDown {
		attachment: AttachmentId,
		key: KeyId,
		event: KeyDownEvent,
	},
	/// A key came up while the app could use [every key](crate::android::KeyClaims::All).
	KeyUp {
		attachment: AttachmentId,
		event: KeyUpEvent,
	},
	/// The host has let go of `row`, a node it was given for a row of the list `node`: it wants
	/// no node for that row and none of its views shows the node. The app deletes the node. A
	/// host reports it once for each node it lets go of, unless a `ListSplice` op took the
	/// node's row out of the list.
	RowReleased {
		attachment: AttachmentId,
		node: NodeId,
		row: NodeId,
	},
	/// The user edited the text of the text input `node`, which is `text` now with `selection`
	/// selected, when `seq` was the last batch the host had applied. `revision` is the text's
	/// revision: the host adds one to it for each edit, and makes it the `base` of each `SetText`
	/// op that it runs. A host reports each edit, and not the change that a `SetText` op makes. A
	/// selection is in UTF-16 code units, and starts where it ends at the cursor.
	///
	/// The app drops a report of a text that it has set since: one made before the host applied a
	/// batch that sets the text, based on `revision` or a later one or forced, and one made after
	/// the app set the text and before it sent the batch that sets it, of a revision the app had
	/// heard of or of any if the set is forced. The app is not told of a report that another for
	/// the same node follows before it has handled the first.
	TextChanged {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		revision: u32,
		text: String,
		selection: Range<u32>,
	},
	/// The user selected `selection` of the text of the text input `node`, or moved the cursor
	/// there, without changing the text, whose revision is `revision`, when `seq` was the last
	/// batch the host had applied. A host reports each such move that a `TextChanged` does not
	/// tell of, and not the selection that a `SetText` op makes.
	///
	/// The app drops a report as it drops a `TextChanged`, and one of a revision whose text it
	/// does not have. The app is not told of a report that another for the same node follows
	/// before it has handled the first.
	SelectionChanged {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		revision: u32,
		selection: Range<u32>,
	},
	/// The user submitted `text`, the text of the text input `node`, whose revision is
	/// `revision`, when `seq` was the last batch the host had applied: with the action key of the
	/// on-screen keyboard, or with the Enter key in an input of one line. The host reports the
	/// edits that made the text first. The app drops a submit as it drops a `TextChanged`.
	Submit {
		attachment: AttachmentId,
		seq: BatchSeq,
		node: NodeId,
		revision: u32,
		text: String,
	},
	/// The host moved the driven value `value` to `number` when `seq` was the last batch it had
	/// applied. A host tells of the values that an `ObserveValue` op has it tell of, and not of a
	/// change that a `SetValue` op makes.
	///
	/// The app drops a report made before the host applied a batch that sets the value, and one
	/// of a value it has dropped. The app is not told of a report that another for the same value
	/// follows before it has handled the first.
	ValueChanged {
		attachment: AttachmentId,
		seq: BatchSeq,
		value: ValueId,
		number: f32,
	},
	/// The animation that an `AnimateValue` op gave the driven value `value` with `token` ended
	/// as `settled` says: at its target, or where a later command stopped it. A host that
	/// detaches first brings each animation to its target and tells of it.
	///
	/// The value takes the number if the animation is the app's last command of it.
	ValueSettled {
		attachment: AttachmentId,
		value: ValueId,
		token: u32,
		settled: Settled,
	},
	/// A finger took the driven value `value` to move it with a drag or a pinch, which the host
	/// tells of once for each, before the [`DragEnded`](Self::DragEnded) that ends it.
	DragStarted {
		attachment: AttachmentId,
		value: ValueId,
	},
	/// The finger let go of the driven value `value` as `released` says, which the host tells of
	/// once for each drag or pinch that lets the value go, after its
	/// [`DragStarted`](Self::DragStarted) and before its [`DragEnded`](Self::DragEnded).
	DragReleased {
		attachment: AttachmentId,
		value: ValueId,
		released: DragReleased,
	},
	/// A drag or a pinch of the driven value `value` ended as `ended` says, which the host tells of
	/// once, when the value comes to rest after the finger lifts or something else moves it. `seq`
	/// was the last batch the host had applied. A host that detaches first ends each drag as the
	/// finger lifting with no fling, brings each settle to its end, and tells of it.
	///
	/// A value that settled takes the number, unless the app has given it a command since.
	DragEnded {
		attachment: AttachmentId,
		seq: BatchSeq,
		value: ValueId,
		ended: DragEnded,
	},
	/// The method that `request` called returned `value`, which is JSON.
	Reply { request: RequestId, value: String },
	/// The stream that `request` opened emitted `value`, which is JSON.
	StreamItem { request: RequestId, value: String },
	/// The method that `request` called returned `value`, the bytes of a `ByteArray`.
	BytesReply { request: RequestId, value: Vec<u8> },
	/// The stream that `request` opened emitted `value`, the bytes of a `ByteArray`.
	BytesStreamItem { request: RequestId, value: Vec<u8> },
	/// The stream that `request` opened has ended.
	StreamEnded { request: RequestId },
	/// The call or the stream `request` ended with `error`.
	RequestFailed {
		request: RequestId,
		error: HostError,
	},
	/// The Android code makes `call` of the method that the app registered as `name`, with `arguments`,
	/// which are JSON. The app answers with a [`HostRequest::Reply`](crate::android::HostRequest::Reply) or
	/// a [`HostRequest::Fail`](crate::android::HostRequest::Fail).
	MethodCalled {
		call: AppCallId,
		name: String,
		arguments: String,
	},
	/// The Android code has given `call` up. The app drops what answers it, if it has not answered yet.
	CallCancelled { call: AppCallId },
}
