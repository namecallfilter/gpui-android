use std::fmt::{self, Display, Formatter};

use gpui_android_wire::{NodeId, NodeKind, Role, Toggled};

/// A rectangle on the screen, in dp from the screen's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
	pub x: f32,
	pub y: f32,
	pub width: f32,
	pub height: f32,
}

impl Rect {
	/// Whether the point (`x`, `y`) is in the rectangle: on its top or left edge, or inside its
	/// edges, as a touch is on a view.
	#[must_use]
	pub fn contains(&self, x: f32, y: f32) -> bool {
		(self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
	}

	/// The point in the middle of the rectangle, as (`x`, `y`).
	#[must_use]
	pub fn center(&self) -> (f32, f32) {
		(self.x + self.width / 2., self.y + self.height / 2.)
	}
}

/// A node that the screen shows, where the preview laid it out, and the nodes shown in it.
///
/// Its [`Display`] is the node and those in it, one to a line, each indented under the node it is
/// in: its kind, id and bounds, then its text, test tag, label, role and checked state where it has
/// them, and whether it is clickable, focusable and disabled where it is.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ViewNode {
	pub id: NodeId,
	pub kind: NodeKind,
	/// Where the node is drawn. An overlay's is the screen.
	pub bounds: Rect,
	/// The text of a text or of a text input, as the host has it, and `None` for a node of another
	/// kind.
	pub text: Option<String>,
	pub test_tag: Option<String>,
	/// What an accessibility service reads for the node in place of what is in it.
	pub label: Option<String>,
	pub role: Option<Role>,
	pub checked: Option<Toggled>,
	/// Whether an accessibility service tells the node as one that does nothing for now.
	pub disabled: bool,
	/// Whether the host reports clicks on the node.
	pub clickable: bool,
	pub focusable: bool,
	/// The nodes shown in this one, in the order they are drawn, with each overlay where it is
	/// declared, and that of a prompt after the others in the root.
	pub children: Vec<ViewNode>,
}

impl ViewNode {
	/// The first node, depth first, that `matches`: this one or one shown in it.
	pub fn find(&self, mut matches: impl FnMut(&ViewNode) -> bool) -> Option<&ViewNode> {
		let mut pending = vec![self];
		while let Some(node) = pending.pop() {
			if matches(node) {
				return Some(node);
			}
			pending.extend(node.children.iter().rev());
		}
		None
	}

	fn write(&self, depth: usize, f: &mut Formatter<'_>) -> fmt::Result {
		let Rect {
			x,
			y,
			width,
			height,
		} = self.bounds;
		let indent = depth * 2;
		write!(
			f,
			"{:indent$}{:?} #{} ({x}, {y}) {width}x{height}",
			"", self.kind, self.id.0
		)?;
		if let Some(text) = &self.text {
			write!(f, " {text:?}")?;
		}
		if let Some(tag) = &self.test_tag {
			write!(f, " tag={tag:?}")?;
		}
		if let Some(label) = &self.label {
			write!(f, " label={label:?}")?;
		}
		if let Some(role) = self.role {
			write!(f, " role={role:?}")?;
		}
		if let Some(checked) = self.checked {
			write!(f, " checked={checked:?}")?;
		}
		let flags = [
			(self.clickable, "clickable"),
			(self.focusable, "focusable"),
			(self.disabled, "disabled"),
		];
		for (set, flag) in flags {
			if set {
				write!(f, " {flag}")?;
			}
		}
		writeln!(f)?;
		for child in &self.children {
			child.write(depth + 1, f)?;
		}
		Ok(())
	}
}

impl Display for ViewNode {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		self.write(0, f)
	}
}
