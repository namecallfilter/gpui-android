use gpui_android_wire::{NodeKind, Prop, PropId, Role, Toggled};

use crate::screen::Takes;

/// What a node is apart from how it looks: what finds it, what an accessibility service tells of
/// it, and which input it takes.
#[expect(
	clippy::struct_excessive_bools,
	reason = "each is the value of a wire prop that is a bool"
)]
pub(crate) struct Semantics {
	pub(crate) test_tag: String,
	pub(crate) label: String,
	pub(crate) role: Option<Role>,
	pub(crate) checked: Option<Toggled>,
	pub(crate) disabled: bool,
	pub(crate) clickable: bool,
	pub(crate) focusable: bool,
	pub(crate) back_handler: Option<u32>,
	pub(crate) modal: bool,
	pub(crate) overlay_order: u32,
	pub(crate) overlay_z_index: i32,
	occludes: bool,
	selectable: bool,
	input_disabled: bool,
	read_only: bool,
}

impl Default for Semantics {
	fn default() -> Self {
		let mut semantics = Self {
			test_tag: String::new(),
			label: String::new(),
			role: None,
			checked: None,
			disabled: false,
			clickable: false,
			focusable: false,
			back_handler: None,
			modal: false,
			overlay_order: 0,
			overlay_z_index: 0,
			occludes: false,
			selectable: false,
			input_disabled: false,
			read_only: false,
		};
		for &id in PropId::ALL {
			semantics.set(id.default_value());
		}
		semantics
	}
}

impl Semantics {
	pub(crate) fn set(&mut self, prop: Prop<'_>) {
		match prop {
			Prop::TestTag(tag) => tag.clone_into(&mut self.test_tag),
			Prop::AccessibilityLabel(label) => label.clone_into(&mut self.label),
			Prop::AccessibilityRole(role) => self.role = role,
			Prop::Checked(checked) => self.checked = checked,
			Prop::Disabled(disabled) => self.disabled = disabled,
			Prop::Clickable(clickable) => self.clickable = clickable,
			Prop::Focusable(focusable) => self.focusable = focusable,
			Prop::BackHandler(order) => self.back_handler = order,
			Prop::OverlayModal(modal) => self.modal = modal,
			Prop::OverlayOrder(order) => self.overlay_order = order,
			Prop::OverlayZIndex(z_index) => self.overlay_z_index = z_index,
			Prop::Occlude(occludes) => self.occludes = occludes,
			Prop::Selectable(selectable) => self.selectable = selectable,
			Prop::InputDisabled(disabled) => self.input_disabled = disabled,
			Prop::ReadOnly(read_only) => self.read_only = read_only,
			_ => {}
		}
	}

	/// What a node of `kind` that has these semantics does with a touch on it, if it takes one
	/// and so keeps it from what is beneath.
	pub(crate) fn takes(&self, kind: NodeKind) -> Option<Takes> {
		if self.clickable {
			Some(Takes::Click)
		} else if kind == NodeKind::TextInput && !self.input_disabled {
			Some(Takes::Focus)
		} else if self.occludes || self.selectable || kind.scrolls() {
			Some(Takes::Nothing)
		} else {
			None
		}
	}

	/// Whether the user can edit the text of a text input that has these semantics.
	pub(crate) fn is_editable(&self) -> bool {
		!self.input_disabled && !self.read_only
	}
}
