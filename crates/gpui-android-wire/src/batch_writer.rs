use crate::animated_prop::AnimatedValues;
use crate::batch::{Header, NodeId, NodeKind, OpCode, ValueId, WIRE_VERSION};
use crate::prop::{self, PropChange};
use crate::system_bar_icons::SystemBarIcons;
use crate::text_runs::TextRange;
use crate::timing::Timing;
use crate::value::{RevealAt, Value};
use crate::value_source::ValueSource;

/// Encodes a batch, one op per call, in the order the host must apply them.
#[derive(Debug, Clone)]
pub struct BatchWriter {
	bytes: Vec<u8>,
	header: Header,
	header_len: usize,
}

impl BatchWriter {
	/// Starts a batch in `bytes`, which is cleared first so that one buffer can be reused.
	#[must_use]
	pub fn new(mut bytes: Vec<u8>, header: Header) -> Self {
		bytes.clear();
		for field in [WIRE_VERSION, header.attachment.0, header.seq.0] {
			bytes.extend_from_slice(&field.to_le_bytes());
		}
		Self {
			header_len: bytes.len(),
			bytes,
			header,
		}
	}

	#[must_use]
	pub fn header(&self) -> Header {
		self.header
	}

	/// Whether no op has been written, so the batch would change nothing on the host.
	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.bytes.len() == self.header_len
	}

	pub fn create(&mut self, node: NodeId, kind: NodeKind) {
		self.op(OpCode::Create, node.0);
		kind.write(&mut self.bytes);
	}

	pub fn delete(&mut self, node: NodeId) {
		self.op(OpCode::Delete, node.0);
	}

	/// # Panics
	///
	/// Panics if a string value is 4 GiB or longer.
	pub fn set_props<'text>(
		&mut self, node: NodeId, changes: impl IntoIterator<Item = PropChange<'text>>,
	) {
		self.op(OpCode::SetProps, node.0);
		for change in changes {
			change.write(&mut self.bytes);
		}
		prop::write_end(&mut self.bytes);
	}

	/// # Panics
	///
	/// Panics if there are more than `u32::MAX` children.
	pub fn set_children(&mut self, node: NodeId, children: &[NodeId]) {
		self.op(OpCode::SetChildren, node.0);
		self.nodes(children);
	}

	pub fn set_root(&mut self, node: NodeId) {
		self.op(OpCode::SetRoot, node.0);
	}

	pub fn show_overlay(&mut self, node: NodeId) {
		self.op(OpCode::ShowOverlay, node.0);
	}

	pub fn focus(&mut self, node: NodeId) {
		self.op(OpCode::Focus, node.0);
	}

	pub fn blur(&mut self, node: NodeId) {
		self.op(OpCode::Blur, node.0);
	}

	pub fn finish_activity(&mut self, node: NodeId) {
		self.op(OpCode::FinishActivity, node.0);
	}

	pub fn attach_again(&mut self, node: NodeId) {
		self.op(OpCode::AttachAgain, node.0);
	}

	pub fn hide_keyboard(&mut self, node: NodeId) {
		self.op(OpCode::HideKeyboard, node.0);
	}

	/// # Panics
	///
	/// Panics if `text` is 4 GiB or longer.
	pub fn announce(&mut self, node: NodeId, text: &str) {
		self.op(OpCode::Announce, node.0);
		text.write(&mut self.bytes);
	}

	pub fn request_frame(&mut self, node: NodeId) {
		self.op(OpCode::RequestFrame, node.0);
	}

	pub fn request_drawn(&mut self, node: NodeId) {
		self.op(OpCode::RequestDrawn, node.0);
	}

	pub fn set_system_bar_icons(
		&mut self, node: NodeId, status: Option<SystemBarIcons>, navigation: Option<SystemBarIcons>,
	) {
		self.op(OpCode::SetSystemBarIcons, node.0);
		status.write(&mut self.bytes);
		navigation.write(&mut self.bytes);
	}

	pub fn scroll_to(&mut self, node: NodeId, x: f32, y: f32) {
		self.op(OpCode::ScrollTo, node.0);
		x.write(&mut self.bytes);
		y.write(&mut self.bytes);
	}

	pub fn animate_scroll_to(&mut self, node: NodeId, x: f32, y: f32, timing: Timing) {
		self.op(OpCode::AnimateScrollTo, node.0);
		x.write(&mut self.bytes);
		y.write(&mut self.bytes);
		timing.write(&mut self.bytes);
	}

	pub fn scroll_to_node(&mut self, node: NodeId, target: NodeId, x: RevealAt, y: RevealAt) {
		self.op(OpCode::ScrollToNode, node.0);
		self.bytes.extend_from_slice(&target.0.to_le_bytes());
		x.write(&mut self.bytes);
		y.write(&mut self.bytes);
	}

	pub fn list_splice(
		&mut self, node: NodeId, version: u32, start: u32, removed: u32, inserted: u32,
	) {
		self.op(OpCode::ListSplice, node.0);
		for field in [version, start, removed, inserted] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
	}

	/// # Panics
	///
	/// Panics if there are more than `u32::MAX` rows.
	pub fn list_rows(&mut self, node: NodeId, start: u32, rows: &[NodeId]) {
		self.op(OpCode::ListRows, node.0);
		self.bytes.extend_from_slice(&start.to_le_bytes());
		self.nodes(rows);
	}

	pub fn list_scroll_to(&mut self, node: NodeId, version: u32, row: u32, offset: f32) {
		self.op(OpCode::ListScrollTo, node.0);
		for field in [version, row] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
		offset.write(&mut self.bytes);
	}

	pub fn list_animate_scroll_to(&mut self, node: NodeId, version: u32, row: u32, offset: f32) {
		self.op(OpCode::ListAnimateScrollTo, node.0);
		for field in [version, row] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
		offset.write(&mut self.bytes);
	}

	pub fn list_scroll_to_start(&mut self, node: NodeId, version: u32) {
		self.op(OpCode::ListScrollToStart, node.0);
		self.bytes.extend_from_slice(&version.to_le_bytes());
	}

	pub fn list_pause_following(&mut self, node: NodeId, version: u32) {
		self.op(OpCode::ListPauseFollowing, node.0);
		self.bytes.extend_from_slice(&version.to_le_bytes());
	}

	pub fn list_scroll_by(&mut self, node: NodeId, distance: f32) {
		self.op(OpCode::ListScrollBy, node.0);
		distance.write(&mut self.bytes);
	}

	pub fn list_wanted(&mut self, node: NodeId, start: u32, end: u32) {
		self.op(OpCode::ListWanted, node.0);
		for field in [start, end] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
	}

	pub fn list_reveal(&mut self, node: NodeId, version: u32, row: u32, at: RevealAt) {
		self.op(OpCode::ListReveal, node.0);
		for field in [version, row] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
		at.write(&mut self.bytes);
	}

	pub fn list_animate_reveal(&mut self, node: NodeId, version: u32, row: u32, at: RevealAt) {
		self.op(OpCode::ListAnimateReveal, node.0);
		for field in [version, row] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
		at.write(&mut self.bytes);
	}

	pub fn list_refreshed(&mut self, node: NodeId) {
		self.op(OpCode::ListRefreshed, node.0);
	}

	pub fn list_move(&mut self, node: NodeId, version: u32, from: u32, to: u32) {
		self.op(OpCode::ListMove, node.0);
		for field in [version, from, to] {
			self.bytes.extend_from_slice(&field.to_le_bytes());
		}
	}

	/// # Panics
	///
	/// Panics if `text` is 4 GiB or longer.
	pub fn set_text(
		&mut self, node: NodeId, base: u32, forced: bool, text: &str, selection: TextRange,
	) {
		self.op(OpCode::SetText, node.0);
		base.write(&mut self.bytes);
		forced.write(&mut self.bytes);
		text.write(&mut self.bytes);
		selection.write(&mut self.bytes);
	}

	pub fn enter(&mut self, node: NodeId, from: AnimatedValues<'_>) {
		self.op(OpCode::Enter, node.0);
		from.write(&mut self.bytes);
	}

	pub fn create_value(&mut self, value: ValueId, number: f32, source: ValueSource) {
		self.op(OpCode::CreateValue, value.0);
		number.write(&mut self.bytes);
		source.write(&mut self.bytes);
	}

	pub fn delete_value(&mut self, value: ValueId) {
		self.op(OpCode::DeleteValue, value.0);
	}

	pub fn set_value(&mut self, value: ValueId, number: f32) {
		self.op(OpCode::SetValue, value.0);
		number.write(&mut self.bytes);
	}

	pub fn observe_value(&mut self, value: ValueId, observed: bool) {
		self.op(OpCode::ObserveValue, value.0);
		observed.write(&mut self.bytes);
	}

	pub fn animate_value(&mut self, value: ValueId, token: u32, target: f32, timing: Timing) {
		self.op(OpCode::AnimateValue, value.0);
		token.write(&mut self.bytes);
		target.write(&mut self.bytes);
		timing.write(&mut self.bytes);
	}

	#[must_use]
	pub fn finish(self) -> Vec<u8> {
		self.bytes
	}

	fn op(&mut self, code: OpCode, id: u32) {
		code.write(&mut self.bytes);
		self.bytes.extend_from_slice(&id.to_le_bytes());
	}

	fn nodes(&mut self, nodes: &[NodeId]) {
		let count = u32::try_from(nodes.len()).expect("an op lists fewer than 2^32 nodes");
		self.bytes.extend_from_slice(&count.to_le_bytes());
		for node in nodes {
			self.bytes.extend_from_slice(&node.0.to_le_bytes());
		}
	}
}
