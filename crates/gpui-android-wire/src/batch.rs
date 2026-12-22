use std::fmt::{self, Debug, Formatter};

use crate::animated_prop::AnimatedValues;
use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::prop::Props;
use crate::reader::Reader;
use crate::system_bar_icons::SystemBarIcons;
use crate::text_runs::TextRange;
use crate::timing::Timing;
use crate::value::{RevealAt, wire_enum};
use crate::value_source::ValueSource;

/// Version of the batch format and of the codes the host sends with its events. A host and a
/// library built with different versions cannot talk.
///
/// It changes at a release, and not with each change to the format. Between releases it does not
/// tell two formats apart, so a host and a library are built from the same commit.
pub const WIRE_VERSION: u32 = 25;

/// Names one node of the tree. The host keeps its nodes in an array indexed by this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

/// Names one driven value: a number that lives on the host and moves without the engine. The
/// engine never uses an id for a second value, and gives each value a higher id than the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ValueId(pub u32);

/// Names one attachment of a host to the engine. It changes each time the host is recreated, so
/// messages from a host that is gone can be told apart from the current one's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttachmentId(pub u32);

/// The position of a batch in the sequence sent to one attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BatchSeq(pub u32);

/// What every batch starts with, after the wire version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Header {
	pub attachment: AttachmentId,
	pub seq: BatchSeq,
}

wire_enum! {
	/// What a node is on the host. It is fixed when the node is created.
	pub enum NodeKind {
		Container = 0,
		Text = 1,
		/// A container whose children scroll sideways when they are wider than it.
		ScrollX = 2,
		/// A container whose children scroll up and down when they are taller than it.
		ScrollY = 3,
		/// A list of rows that scrolls up and down. It has no children: the host asks for the
		/// rows it shows, and is given a node for each.
		List = 4,
		/// An image, which the host loads from the node's `ImageSource`. Its children are shown in
		/// the image's place, until the host has an image to show.
		Image = 5,
		/// An SVG, which the host renders from the node's `SvgDocument` or `SvgPath` in the node's
		/// `TextColor`, or a document in its own colors if `SvgPreservesColors`. It has no children.
		Svg = 6,
		/// A text that the user edits, which the host measures. It has no children. `SetText`
		/// gives it its text, and the host counts the user's edits of it: each one adds one to
		/// the text's revision.
		TextInput = 7,
		/// A view that the app's own code on the host makes, with the factory it registered
		/// under the node's `NativeViewName`. It has no children.
		NativeView = 8,
		/// A container whose children the host shows in a layer above the window's content,
		/// laid out on their own in the size of the host's view. It is a child of the node it is
		/// declared in, which its parent's layout does not hold, and is shown while that node is.
		Overlay = 9,
		/// A canvas, which the host draws from the node's `DisplayList`, scaled to the size it
		/// lays the node out at. It has no children.
		Canvas = 30,
	}
}

impl NodeKind {
	/// Whether a node of this kind scrolls its children.
	#[must_use]
	pub fn scrolls(self) -> bool {
		match self {
			Self::Container
			| Self::Text
			| Self::List
			| Self::Image
			| Self::Svg
			| Self::TextInput
			| Self::NativeView
			| Self::Overlay
			| Self::Canvas => false,
			Self::ScrollX | Self::ScrollY => true,
		}
	}
}

wire_enum! {
	pub(crate) enum OpCode {
		Create = 1,
		Delete = 2,
		SetProps = 3,
		SetChildren = 4,
		SetRoot = 5,
		Focus = 6,
		ScrollTo = 7,
		ListSplice = 8,
		ListRows = 9,
		ListScrollTo = 10,
		Blur = 11,
		SetText = 12,
		FinishActivity = 13,
		AttachAgain = 14,
		HideKeyboard = 15,
		Announce = 16,
		Enter = 20,
		RequestFrame = 21,
		SetSystemBarIcons = 22,
		AnimateScrollTo = 23,
		ListScrollToStart = 50,
		ListWanted = 51,
		ListReveal = 52,
		ListRefreshed = 53,
		ListMove = 54,
		ListAnimateScrollTo = 55,
		ListAnimateReveal = 56,
		ListPauseFollowing = 57,
		ScrollToNode = 85,
		ListScrollBy = 86,
		CreateValue = 70,
		DeleteValue = 71,
		SetValue = 72,
		ObserveValue = 73,
		AnimateValue = 74,
		ShowOverlay = 100,
		RequestDrawn = 101,
	}
}

/// One instruction to the host.
#[derive(Debug, Clone, PartialEq)]
pub enum Op<'batch> {
	Create {
		node: NodeId,
		kind: NodeKind,
	},
	Delete {
		node: NodeId,
	},
	SetProps {
		node: NodeId,
		props: Props<'batch>,
	},
	/// Replaces the node's whole child list.
	SetChildren {
		node: NodeId,
		children: NodeIds<'batch>,
	},
	/// Makes the node the root of the window.
	SetRoot {
		node: NodeId,
	},
	/// Shows the node, an overlay that no node is the parent of, over the whole window until it is
	/// deleted.
	ShowOverlay {
		node: NodeId,
	},
	/// Moves input focus to the node. A command: it runs once and is not part of the tree's state.
	Focus {
		node: NodeId,
	},
	/// Takes input focus from the node and the nodes in it, so that none of them has it. A
	/// command, like `Focus`.
	Blur {
		node: NodeId,
	},
	/// Finishes the Activity that shows the tree whose root is the node, as Android's back does
	/// when no back handler takes it. A command, like `Focus`.
	FinishActivity {
		node: NodeId,
	},
	/// Hides the on-screen keyboard of the window that shows the tree whose root is the node, and
	/// leaves input focus where it is. A command, like `Focus`.
	HideKeyboard {
		node: NodeId,
	},
	/// Has accessibility services tell the user `text` at once, wherever they are, as an
	/// announcement of the window that shows the tree whose root is the node. A command, like
	/// `Focus`.
	Announce {
		node: NodeId,
		text: &'batch str,
	},
	/// Has the host drop the tree whose root is the node and attach again once it has applied the
	/// batch, as it does when the density changes, so that it shows nothing until a window is opened
	/// for it and then a tree that is built from nothing. The app removed the window. A command, like
	/// `Focus`.
	AttachAgain {
		node: NodeId,
	},
	/// Has the host tell the engine the time of the frame that it applies the batch in, or of the
	/// first frame once the Activity is started if it is stopped then, where the node is the root
	/// of the tree. A command, like `Focus`: the host tells of one frame for each batch that has
	/// it.
	RequestFrame {
		node: NodeId,
	},
	/// Has the host tell the engine once it has laid out and drawn the batch, or the first frame once
	/// the Activity is started if it is stopped then, where the node is the root of the tree. A
	/// command, like `Focus`.
	RequestDrawn {
		node: NodeId,
	},
	/// Gives the status bar the icons that `status` says and the navigation bar those that
	/// `navigation` says, in the Activity that shows the tree whose root is the node. A bar that
	/// has `None` keeps the icons it has. State of the window: the engine sends it again to a host
	/// that attaches.
	SetSystemBarIcons {
		node: NodeId,
		status: Option<SystemBarIcons>,
		navigation: Option<SystemBarIcons>,
	},
	/// Scrolls the node until its children are `x` dp left and `y` dp up of where they start, or
	/// as far that way as they go. A command, which the host runs once it has laid the batch out.
	ScrollTo {
		node: NodeId,
		x: f32,
		y: f32,
	},
	/// Scrolls the node as [`ScrollTo`](Self::ScrollTo) does, but from where it is, a frame at a
	/// time, with `timing`. The host stops it when a touch goes down on the node, the node is
	/// scrolled otherwise, or a later op scrolls it.
	AnimateScrollTo {
		node: NodeId,
		x: f32,
		y: f32,
		timing: Timing,
	},
	/// Scrolls the node to where it shows `target`, a node inside it that is laid out with it, or
	/// as near there as its children go. Of the node's two directions, it scrolls those that the
	/// user can scroll it in: sideways to where `x` says and up and down to where `y` says. In a
	/// direction whose place is [`Nearest`](RevealAt::Nearest) it stays where it is if `target`
	/// is all in sight there already. A command, which the host runs once it has laid the batch
	/// out, and after a `ScrollTo` or `AnimateScrollTo` of the same batch. A later op that scrolls
	/// the node, or a batch that takes `target` out of it, before then takes its place.
	ScrollToNode {
		node: NodeId,
		target: NodeId,
		x: RevealAt,
		y: RevealAt,
	},
	/// Replaces `removed` rows of the list, from the row at `start` on, with `inserted` rows that
	/// the host has no node for, and makes `version` the list's version. The nodes that showed the
	/// removed rows show no row from here on, and the rows after them keep theirs.
	ListSplice {
		node: NodeId,
		version: u32,
		start: u32,
		removed: u32,
		inserted: u32,
	},
	/// Gives the host the nodes that show the rows of the list from the row at `start` on, one
	/// each. A node that showed one of those rows until now shows no row from here on.
	ListRows {
		node: NodeId,
		start: u32,
		rows: NodeIds<'batch>,
	},
	/// Scrolls the list until the top of the row `row` is `offset` dp above the top of the list,
	/// or as far that way as the rows go, and makes `version` the list's version. A `row` that is
	/// the number of rows the list has stands for its end. A command, which the host runs as it
	/// lays the batch out, and again as it lays out the node of that row if it had none and the
	/// list has not been scrolled since.
	///
	/// Until then, each `ListSplice` moves where the list is to be with the row, or to the top of
	/// the splice's `start` if the splice removes the row, as the engine moves where it takes the
	/// list to be. A list asked for its end stays at its end. Of a list aligned to its top, rows
	/// put before row 0 come before where it is to be, out of sight, while a list asked for its
	/// [start](Self::ListScrollToStart) shows them.
	ListScrollTo {
		node: NodeId,
		version: u32,
		row: u32,
		offset: f32,
	},
	/// Scrolls the list as [`ListScrollTo`](Self::ListScrollTo) does, but from where it is, a frame
	/// at a time, and makes `version` the list's version. The host starts the scroll as it lays the
	/// batch out, tells where the list is as it moves, and stops it when a touch goes down on the
	/// list, the list is scrolled otherwise, or a later op scrolls it. Each `ListSplice` until it
	/// stops moves the row as it moves one that `ListScrollTo` asks for. While the system's
	/// settings turn animations off, the host runs it as `ListScrollTo`.
	ListAnimateScrollTo {
		node: NodeId,
		version: u32,
		row: u32,
		offset: f32,
	},
	/// Scrolls the list to its start, with its first row at its top or, if it is aligned to its
	/// bottom, its last row at its bottom, and makes `version` the list's version. The list stays
	/// at its start, whatever rows come or go, until it is scrolled or asked to scroll elsewhere:
	/// unlike a row that [`ListScrollTo`](Self::ListScrollTo) asks for, the start does not move
	/// with a splice. A command, which the host runs as it lays the batch out.
	ListScrollToStart {
		node: NodeId,
		version: u32,
	},
	/// Brings the row `row` of the list into full sight, unless it is in full sight already, at
	/// the place `at` along the list or as near there as the rows go, and makes `version` the
	/// list's version. A `row` past the last row stands for the last. A command, which the host
	/// runs as it lays the batch out, and again as it lays the list out until it has laid it out
	/// with the node of that row, unless the list is scrolled or asked to scroll elsewhere
	/// first. Each `ListSplice` until then moves the row as it moves one that
	/// [`ListScrollTo`](Self::ListScrollTo) asks for.
	ListReveal {
		node: NodeId,
		version: u32,
		row: u32,
		at: RevealAt,
	},
	/// Brings the row into sight as [`ListReveal`](Self::ListReveal) does, but from where the list
	/// is, a frame at a time, as [`ListAnimateScrollTo`](Self::ListAnimateScrollTo) scrolls it.
	ListAnimateReveal {
		node: NodeId,
		version: u32,
		row: u32,
		at: RevealAt,
	},
	/// Has a list that [follows its end](crate::PropId::ListFollowsEnd) stop following it, and
	/// keep the rows in sight where they are, until it is at its end again, and makes `version`
	/// the list's version. A command, which the host runs as it lays the batch out.
	ListPauseFollowing {
		node: NodeId,
		version: u32,
	},
	/// Scrolls the list `distance` toward its end, or toward its start if that is less than zero,
	/// from where the host has it, as far as the rows go. A command, which the host runs once it
	/// has laid the batch out, and the list with length, and answers by telling where the list is.
	/// The list keeps its version: until then a host may tell where the list was before it. The
	/// `ListScrollBy`s that a host has yet to run add up, and an op that asks it to scroll the
	/// list elsewhere takes their place. One stops a [`ListAnimateScrollTo`](Self::ListAnimateScrollTo)
	/// that is under way, and one in the same batch as that scrolls from where it asks for.
	ListScrollBy {
		node: NodeId,
		distance: f32,
	},
	/// Makes the rows of the list from `start` up to `end` the ones that the host wants, as if it
	/// had asked for them: the batch gives it their nodes, and it asks for rows again only once it
	/// wants others. The engine sends it where it gives a list rows ahead of the host's asking:
	/// those where the list is to be laid out next.
	ListWanted {
		node: NodeId,
		start: u32,
		end: u32,
	},
	/// Moves the row at `from` of the list to `to`, with its node, and the rows between them one
	/// place toward `from`, and makes `version` the list's version. The rows that the host wants
	/// stay the same rows by number. Until the list has been where a
	/// [`ListScrollTo`](Self::ListScrollTo) or a [`ListReveal`](Self::ListReveal) asked, the move
	/// moves that row as a `ListSplice` that removes the row at `from`, and then one that inserts
	/// a row at `to`, would.
	ListMove {
		node: NodeId,
		version: u32,
		from: u32,
		to: u32,
	},
	/// Answers the pull of the list to refresh it that the host reported last: the app has handled
	/// it, and the batch leaves the list's `ListRefreshing` as that left it. A host shows that the
	/// list refreshes from such a pull until this op, and from then on while `ListRefreshing` says
	/// so. A host that reported no pull, such as one that attached after the host that did, has
	/// none to answer.
	ListRefreshed {
		node: NodeId,
	},
	/// Gives the text input the text `text`, unless the text's revision on the host is not
	/// `base` and the set is not `forced`, and selects `selection` of it. The text's revision is
	/// `base` once it is set. A command, like `Focus`.
	SetText {
		node: NodeId,
		base: u32,
		forced: bool,
		text: &'batch str,
		selection: TextRange,
	},
	/// Has the node, which the batch creates, start its props that `from` gives values from those,
	/// and move to its own as its transitions move them: its entrance. Each is a prop that is drawn
	/// and not laid out, and one that has no transition shows the node's own value at once. It
	/// comes after the node's `SetProps`.
	Enter {
		node: NodeId,
		from: AnimatedValues<'batch>,
	},
	/// Creates the value at `number`, moved by `source`. A value is created before a prop is bound
	/// to it.
	CreateValue {
		value: ValueId,
		number: f32,
		source: ValueSource,
	},
	/// Deletes the value. No prop is bound to it by then.
	DeleteValue {
		value: ValueId,
	},
	/// Sets the value to `number`. A command, which moves each prop bound to the value at once.
	SetValue {
		value: ValueId,
		number: f32,
	},
	/// Has the host tell the engine of each change it makes to the value, if `observed`, and of
	/// none from here on if not. A value is created unobserved.
	ObserveValue {
		value: ValueId,
		observed: bool,
	},
	/// Moves the value to `target` with `timing`. A command, which stops what moved the value
	/// before. The host tells the engine with `token` once the value is at `target`, or once
	/// something else moves it first.
	AnimateValue {
		value: ValueId,
		token: u32,
		target: f32,
		timing: Timing,
	},
}

impl<'batch> Op<'batch> {
	#[expect(clippy::too_many_lines, reason = "one short arm for each op")]
	fn read(reader: &mut Reader<'batch>) -> Result<Self, DecodeError> {
		use crate::value::Value;

		let code = OpCode::read(reader)?;
		let id = reader.u32()?;
		let node = NodeId(id);
		Ok(match code {
			OpCode::Create => Self::Create {
				node,
				kind: NodeKind::read(reader)?,
			},
			OpCode::Delete => Self::Delete { node },
			OpCode::SetProps => Self::SetProps {
				node,
				props: Props::read(reader)?,
			},
			OpCode::SetChildren => Self::SetChildren {
				node,
				children: NodeIds::read(reader)?,
			},
			OpCode::SetRoot => Self::SetRoot { node },
			OpCode::ShowOverlay => Self::ShowOverlay { node },
			OpCode::Focus => Self::Focus { node },
			OpCode::Blur => Self::Blur { node },
			OpCode::FinishActivity => Self::FinishActivity { node },
			OpCode::AttachAgain => Self::AttachAgain { node },
			OpCode::HideKeyboard => Self::HideKeyboard { node },
			OpCode::Announce => Self::Announce {
				node,
				text: reader.str()?,
			},
			OpCode::RequestFrame => Self::RequestFrame { node },
			OpCode::RequestDrawn => Self::RequestDrawn { node },
			OpCode::SetSystemBarIcons => Self::SetSystemBarIcons {
				node,
				status: Option::read(reader)?,
				navigation: Option::read(reader)?,
			},
			OpCode::ScrollTo => Self::ScrollTo {
				node,
				x: reader.f32()?,
				y: reader.f32()?,
			},
			OpCode::AnimateScrollTo => Self::AnimateScrollTo {
				node,
				x: reader.f32()?,
				y: reader.f32()?,
				timing: Timing::read(reader)?,
			},
			OpCode::ScrollToNode => Self::ScrollToNode {
				node,
				target: NodeId(reader.u32()?),
				x: RevealAt::read(reader)?,
				y: RevealAt::read(reader)?,
			},
			OpCode::ListSplice => Self::ListSplice {
				node,
				version: reader.u32()?,
				start: reader.u32()?,
				removed: reader.u32()?,
				inserted: reader.u32()?,
			},
			OpCode::ListRows => Self::ListRows {
				node,
				start: reader.u32()?,
				rows: NodeIds::read(reader)?,
			},
			OpCode::ListScrollTo => Self::ListScrollTo {
				node,
				version: reader.u32()?,
				row: reader.u32()?,
				offset: reader.f32()?,
			},
			OpCode::ListAnimateScrollTo => Self::ListAnimateScrollTo {
				node,
				version: reader.u32()?,
				row: reader.u32()?,
				offset: reader.f32()?,
			},
			OpCode::ListScrollToStart => Self::ListScrollToStart {
				node,
				version: reader.u32()?,
			},
			OpCode::ListPauseFollowing => Self::ListPauseFollowing {
				node,
				version: reader.u32()?,
			},
			OpCode::ListScrollBy => Self::ListScrollBy {
				node,
				distance: reader.f32()?,
			},
			OpCode::ListWanted => Self::ListWanted {
				node,
				start: reader.u32()?,
				end: reader.u32()?,
			},
			OpCode::ListReveal => Self::ListReveal {
				node,
				version: reader.u32()?,
				row: reader.u32()?,
				at: RevealAt::read(reader)?,
			},
			OpCode::ListAnimateReveal => Self::ListAnimateReveal {
				node,
				version: reader.u32()?,
				row: reader.u32()?,
				at: RevealAt::read(reader)?,
			},
			OpCode::ListRefreshed => Self::ListRefreshed { node },
			OpCode::ListMove => Self::ListMove {
				node,
				version: reader.u32()?,
				from: reader.u32()?,
				to: reader.u32()?,
			},
			OpCode::SetText => Self::SetText {
				node,
				base: reader.u32()?,
				forced: bool::read(reader)?,
				text: reader.str()?,
				selection: TextRange::read(reader)?,
			},
			OpCode::Enter => Self::Enter {
				node,
				from: AnimatedValues::read(reader)?,
			},
			OpCode::CreateValue => Self::CreateValue {
				value: ValueId(id),
				number: reader.f32()?,
				source: ValueSource::read(reader)?,
			},
			OpCode::DeleteValue => Self::DeleteValue { value: ValueId(id) },
			OpCode::SetValue => Self::SetValue {
				value: ValueId(id),
				number: reader.f32()?,
			},
			OpCode::ObserveValue => Self::ObserveValue {
				value: ValueId(id),
				observed: bool::read(reader)?,
			},
			OpCode::AnimateValue => Self::AnimateValue {
				value: ValueId(id),
				token: reader.u32()?,
				target: reader.f32()?,
				timing: Timing::read(reader)?,
			},
		})
	}
}

/// The nodes that a [`SetChildren`](Op::SetChildren) or a [`ListRows`](Op::ListRows) op lists, in
/// the order it lists them.
#[must_use]
#[derive(Clone, PartialEq)]
pub struct NodeIds<'batch> {
	ids: &'batch [u8],
}

impl<'batch> NodeIds<'batch> {
	pub(crate) fn read(reader: &mut Reader<'batch>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		reader
			.take_items(count, u32::BITS / 8)
			.map(|ids| Self { ids })
	}
}

impl Iterator for NodeIds<'_> {
	type Item = NodeId;

	fn next(&mut self) -> Option<Self::Item> {
		let (id, rest) = self.ids.split_first_chunk()?;
		self.ids = rest;
		Some(NodeId(u32::from_le_bytes(*id)))
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		let len = self.ids.len() / size_of::<u32>();
		(len, Some(len))
	}
}

impl ExactSizeIterator for NodeIds<'_> {}

impl Debug for NodeIds<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.clone()).finish()
	}
}

/// A batch that has been checked from end to end, so reading its ops cannot fail part way.
#[derive(Clone, PartialEq)]
pub struct Batch<'batch> {
	header: Header,
	ops: &'batch [u8],
}

impl<'batch> Batch<'batch> {
	/// Checks that `bytes` is a well-formed batch.
	///
	/// # Errors
	///
	/// Fails if the batch has another [`WIRE_VERSION`], ends early, or holds a code or string this
	/// version does not define.
	pub fn parse(bytes: &'batch [u8]) -> Result<Self, DecodeError> {
		let mut reader = Reader::new(bytes);
		let version = reader.u32()?;
		if version != WIRE_VERSION {
			return Err(DecodeError {
				offset: 0,
				kind: DecodeErrorKind::UnsupportedVersion { found: version },
			});
		}
		let header = Header {
			attachment: AttachmentId(reader.u32()?),
			seq: BatchSeq(reader.u32()?),
		};
		let ops = reader.rest();
		while !reader.is_at_end() {
			Op::read(&mut reader)?;
		}
		Ok(Self { header, ops })
	}

	#[must_use]
	pub fn header(&self) -> Header {
		self.header
	}

	pub fn ops(&self) -> Ops<'batch> {
		Ops {
			reader: Reader::new(self.ops),
		}
	}
}

impl Debug for Batch<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Batch")
			.field("header", &self.header)
			.field("ops", &self.ops())
			.finish()
	}
}

/// The ops of a [`Batch`], in the order they must be applied.
#[must_use]
#[derive(Clone)]
pub struct Ops<'batch> {
	reader: Reader<'batch>,
}

impl<'batch> Iterator for Ops<'batch> {
	type Item = Op<'batch>;

	fn next(&mut self) -> Option<Self::Item> {
		if self.reader.is_at_end() {
			return None;
		}
		Some(Op::read(&mut self.reader).expect("`Batch::parse` checked every op"))
	}
}

impl Debug for Ops<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.clone()).finish()
	}
}
