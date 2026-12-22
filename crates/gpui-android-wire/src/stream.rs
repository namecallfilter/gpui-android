use crate::animated_prop::AnimatedValues;
use crate::batch::{
	AttachmentId, BatchSeq, Header, NodeId, NodeIds, NodeKind, OpCode, ValueId, WIRE_VERSION,
};
use crate::binding::Binding;
use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::prop::{BIND, END, Prop, PropId, RESET};
use crate::reader::Reader;
use crate::system_bar_icons::SystemBarIcons;
use crate::text_runs::TextRange;
use crate::timing::Timing;
use crate::value::Value;
use crate::value_source::ValueSource;

/// Single-pass streaming decoder for a wire batch.
///
/// Unlike [`Batch::parse`](crate::Batch::parse), this decodes each op once as it is read and lets
/// callers fast-skip [`SetProps`](StreamOp::SetProps) values and bindings they do not need without
/// constructing values or UTF-8 validating skipped strings.
pub struct BatchReader<'batch> {
	header: Header,
	reader: Reader<'batch>,
	pending_props: Option<PendingProp>,
	in_props: bool,
}

#[derive(Clone, Copy)]
enum PendingProp {
	Set(PropId),
	Bind(PropId),
}

/// One op yielded by [`BatchReader::next_op`].
pub enum StreamOp<'a, 'batch> {
	Create {
		node: NodeId,
		kind: NodeKind,
	},
	Delete {
		node: NodeId,
	},
	SetProps {
		node: NodeId,
		props: PropReader<'a, 'batch>,
	},
	SetChildren {
		node: NodeId,
		children: NodeIds<'batch>,
	},
	SetRoot {
		node: NodeId,
	},
	ShowOverlay {
		node: NodeId,
	},
	Focus {
		node: NodeId,
	},
	Blur {
		node: NodeId,
	},
	FinishActivity {
		node: NodeId,
	},
	AttachAgain {
		node: NodeId,
	},
	HideKeyboard {
		node: NodeId,
	},
	Announce {
		node: NodeId,
	},
	RequestFrame {
		node: NodeId,
	},
	RequestDrawn {
		node: NodeId,
	},
	SetSystemBarIcons {
		node: NodeId,
	},
	ScrollTo {
		node: NodeId,
	},
	AnimateScrollTo {
		node: NodeId,
	},
	ScrollToNode {
		node: NodeId,
		target: NodeId,
	},
	ListSplice {
		node: NodeId,
		start: u32,
		removed: u32,
		inserted: u32,
	},
	ListRows {
		node: NodeId,
		start: u32,
		rows: NodeIds<'batch>,
	},
	ListScrollTo {
		node: NodeId,
		row: u32,
	},
	ListAnimateScrollTo {
		node: NodeId,
		row: u32,
	},
	ListScrollToStart {
		node: NodeId,
	},
	ListPauseFollowing {
		node: NodeId,
	},
	ListScrollBy {
		node: NodeId,
	},
	ListReveal {
		node: NodeId,
		row: u32,
	},
	ListAnimateReveal {
		node: NodeId,
		row: u32,
	},
	ListWanted {
		node: NodeId,
		start: u32,
		end: u32,
	},
	ListMove {
		node: NodeId,
		from: u32,
		to: u32,
	},
	ListRefreshed {
		node: NodeId,
	},
	SetText {
		node: NodeId,
	},
	Enter {
		node: NodeId,
	},
	CreateValue {
		value: ValueId,
		source: ValueSource,
	},
	DeleteValue {
		value: ValueId,
	},
	SetValue {
		value: ValueId,
	},
	ObserveValue {
		value: ValueId,
	},
	AnimateValue {
		value: ValueId,
	},
}

/// Header of one entry inside a streamed [`SetProps`](StreamOp::SetProps) op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropHeader {
	/// Sets `PropId`; call [`PropReader::read_value`] to decode its value, or advance to the next
	/// entry to fast-skip it.
	Set(PropId),
	/// Resets `PropId` to its default.
	Reset(PropId),
	/// Binds `prop` to `value`; its mapping payload is fast-skipped automatically on the next
	/// advance.
	Bind { prop: PropId, value: ValueId },
}

/// Streams the entries of a [`SetProps`](StreamOp::SetProps) op in a single pass.
pub struct PropReader<'a, 'batch> {
	reader: &'a mut Reader<'batch>,
	pending: &'a mut Option<PendingProp>,
	in_props: &'a mut bool,
}

impl<'batch> BatchReader<'batch> {
	/// Opens `bytes` for single-pass decoding after checking [`WIRE_VERSION`] and reading its
	/// [`Header`].
	///
	/// # Errors
	///
	/// Fails if the header is truncated or carries another [`WIRE_VERSION`].
	pub fn new(bytes: &'batch [u8]) -> Result<Self, DecodeError> {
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
		Ok(Self {
			header,
			reader,
			pending_props: None,
			in_props: false,
		})
	}

	/// The header of the batch being read.
	#[must_use]
	pub fn header(&self) -> Header {
		self.header
	}

	/// Reads the next op from the batch, or `Ok(None)` at the end.
	///
	/// # Errors
	///
	/// Fails if the op ends early or holds an unknown code.
	#[expect(clippy::too_many_lines, reason = "one short arm for each op")]
	pub fn next_op(&mut self) -> Result<Option<StreamOp<'_, 'batch>>, DecodeError> {
		if self.in_props {
			let mut props = PropReader {
				reader: &mut self.reader,
				pending: &mut self.pending_props,
				in_props: &mut self.in_props,
			};
			while props.next_header()?.is_some() {}
		}
		if self.reader.is_at_end() {
			return Ok(None);
		}
		let code = OpCode::read(&mut self.reader)?;
		let id = self.reader.u32()?;
		let node = NodeId(id);
		Ok(Some(match code {
			OpCode::Create => StreamOp::Create {
				node,
				kind: NodeKind::read(&mut self.reader)?,
			},
			OpCode::Delete => StreamOp::Delete { node },
			OpCode::SetProps => {
				self.in_props = true;
				self.pending_props = None;
				StreamOp::SetProps {
					node,
					props: PropReader {
						reader: &mut self.reader,
						pending: &mut self.pending_props,
						in_props: &mut self.in_props,
					},
				}
			}
			OpCode::SetChildren => StreamOp::SetChildren {
				node,
				children: NodeIds::read(&mut self.reader)?,
			},
			OpCode::SetRoot => StreamOp::SetRoot { node },
			OpCode::ShowOverlay => StreamOp::ShowOverlay { node },
			OpCode::Focus => StreamOp::Focus { node },
			OpCode::Blur => StreamOp::Blur { node },
			OpCode::FinishActivity => StreamOp::FinishActivity { node },
			OpCode::AttachAgain => StreamOp::AttachAgain { node },
			OpCode::HideKeyboard => StreamOp::HideKeyboard { node },
			OpCode::Announce => {
				self.reader.skip_str()?;
				StreamOp::Announce { node }
			}
			OpCode::RequestFrame => StreamOp::RequestFrame { node },
			OpCode::RequestDrawn => StreamOp::RequestDrawn { node },
			OpCode::SetSystemBarIcons => {
				Option::<SystemBarIcons>::skip(&mut self.reader)?;
				Option::<SystemBarIcons>::skip(&mut self.reader)?;
				StreamOp::SetSystemBarIcons { node }
			}
			OpCode::ScrollTo => {
				self.reader.skip(8)?;
				StreamOp::ScrollTo { node }
			}
			OpCode::AnimateScrollTo => {
				self.reader.skip(8)?;
				Timing::skip(&mut self.reader)?;
				StreamOp::AnimateScrollTo { node }
			}
			OpCode::ScrollToNode => {
				let target = NodeId(self.reader.u32()?);
				self.reader.skip(2)?;
				StreamOp::ScrollToNode { node, target }
			}
			OpCode::ListSplice => {
				self.reader.skip(4)?;
				StreamOp::ListSplice {
					node,
					start: self.reader.u32()?,
					removed: self.reader.u32()?,
					inserted: self.reader.u32()?,
				}
			}
			OpCode::ListRows => StreamOp::ListRows {
				node,
				start: self.reader.u32()?,
				rows: NodeIds::read(&mut self.reader)?,
			},
			OpCode::ListScrollTo => {
				self.reader.skip(4)?;
				let row = self.reader.u32()?;
				self.reader.skip(4)?;
				StreamOp::ListScrollTo { node, row }
			}
			OpCode::ListAnimateScrollTo => {
				self.reader.skip(4)?;
				let row = self.reader.u32()?;
				self.reader.skip(4)?;
				StreamOp::ListAnimateScrollTo { node, row }
			}
			OpCode::ListScrollToStart => {
				self.reader.skip(4)?;
				StreamOp::ListScrollToStart { node }
			}
			OpCode::ListPauseFollowing => {
				self.reader.skip(4)?;
				StreamOp::ListPauseFollowing { node }
			}
			OpCode::ListScrollBy => {
				self.reader.skip(4)?;
				StreamOp::ListScrollBy { node }
			}
			OpCode::ListWanted => StreamOp::ListWanted {
				node,
				start: self.reader.u32()?,
				end: self.reader.u32()?,
			},
			OpCode::ListReveal => {
				self.reader.skip(4)?;
				let row = self.reader.u32()?;
				self.reader.skip(1)?;
				StreamOp::ListReveal { node, row }
			}
			OpCode::ListAnimateReveal => {
				self.reader.skip(4)?;
				let row = self.reader.u32()?;
				self.reader.skip(1)?;
				StreamOp::ListAnimateReveal { node, row }
			}
			OpCode::ListRefreshed => StreamOp::ListRefreshed { node },
			OpCode::ListMove => {
				self.reader.skip(4)?;
				StreamOp::ListMove {
					node,
					from: self.reader.u32()?,
					to: self.reader.u32()?,
				}
			}
			OpCode::SetText => {
				self.reader.skip(5)?;
				self.reader.skip_str()?;
				TextRange::skip(&mut self.reader)?;
				StreamOp::SetText { node }
			}
			OpCode::Enter => {
				AnimatedValues::skip(&mut self.reader)?;
				StreamOp::Enter { node }
			}
			OpCode::CreateValue => {
				self.reader.skip(4)?;
				StreamOp::CreateValue {
					value: ValueId(id),
					source: ValueSource::read(&mut self.reader)?,
				}
			}
			OpCode::DeleteValue => StreamOp::DeleteValue { value: ValueId(id) },
			OpCode::SetValue => {
				self.reader.skip(4)?;
				StreamOp::SetValue { value: ValueId(id) }
			}
			OpCode::ObserveValue => {
				self.reader.skip(1)?;
				StreamOp::ObserveValue { value: ValueId(id) }
			}
			OpCode::AnimateValue => {
				self.reader.skip(8)?;
				Timing::skip(&mut self.reader)?;
				StreamOp::AnimateValue { value: ValueId(id) }
			}
		}))
	}
}

impl<'batch> PropReader<'_, 'batch> {
	/// Fast-skips any unread payload from the previous entry and reads the next entry's header, or
	/// `Ok(None)` at the end of the prop list.
	///
	/// # Errors
	///
	/// Fails if an entry is truncated or carries an unknown prop or binding code.
	pub fn next_header(&mut self) -> Result<Option<PropHeader>, DecodeError> {
		if !*self.in_props {
			return Ok(None);
		}
		if let Some(pending) = self.pending.take() {
			match pending {
				PendingProp::Set(id) => Prop::skip_value(id, self.reader)?,
				PendingProp::Bind(id) => {
					let offset = self.reader.position();
					if !Binding::skip_mapping(id, self.reader)? {
						return Err(DecodeError {
							offset,
							kind: DecodeErrorKind::UnknownCode {
								type_name: "PropChange",
								code: (id as u16) | BIND,
							},
						});
					}
				}
			}
		}
		let offset = self.reader.position();
		let code = self.reader.u16()?;
		if code == END {
			*self.in_props = false;
			return Ok(None);
		}
		let unknown = |type_name| DecodeError {
			offset,
			kind: DecodeErrorKind::UnknownCode { type_name, code },
		};
		let id = PropId::from_code(code & !(RESET | BIND)).ok_or(unknown("PropId"))?;
		match (code & RESET != 0, code & BIND != 0) {
			(false, false) => {
				*self.pending = Some(PendingProp::Set(id));
				Ok(Some(PropHeader::Set(id)))
			}
			(true, false) => Ok(Some(PropHeader::Reset(id))),
			(false, true) => {
				let value = ValueId(self.reader.u32()?);
				*self.pending = Some(PendingProp::Bind(id));
				Ok(Some(PropHeader::Bind { prop: id, value }))
			}
			(true, true) => Err(unknown("PropChange")),
		}
	}

	/// Decodes the value of the [`PropHeader::Set`] entry just returned by [`next_header`](Self::next_header).
	///
	/// # Errors
	///
	/// Fails if the prop's value is truncated or holds an invalid wire code or string.
	///
	/// # Panics
	///
	/// Panics if the last entry returned by [`next_header`](Self::next_header) was not
	/// [`PropHeader::Set`] or if its value was already read.
	pub fn read_value(&mut self) -> Result<Prop<'batch>, DecodeError> {
		let Some(PendingProp::Set(id)) = self.pending.take() else {
			panic!("`read_value` requires a pending `PropHeader::Set` entry");
		};
		Prop::read_value(id, self.reader)
	}
}
