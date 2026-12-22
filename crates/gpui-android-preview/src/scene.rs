use std::collections::HashMap;
use std::fmt::{self, Write};
use std::ops::Range;

use gpui_android_layout::{Constraint, Frame, Insets, LayoutTree, Size};
use gpui_android_wire::{Batch, NodeId, NodeKind, Op, Prop, PropChange, PropId};

use crate::list::List;
use crate::look::Look;
use crate::screen::{BackHandler, Overlay, Screen, Takes};
use crate::semantics::Semantics;
use crate::view_node::{Rect, ViewNode};

pub(crate) struct Scene {
	tree: LayoutTree,
	nodes: HashMap<NodeId, Node>,
	lists: HashMap<NodeId, List>,
	root: Option<NodeId>,
	/// The overlays that are in no node.
	over_tree: Vec<NodeId>,
}

struct Node {
	kind: NodeKind,
	children: Vec<NodeId>,
	look: Look,
	semantics: Semantics,
	/// The revision of a text input's text, as its host counts it: the number of the user's
	/// edits, or the base of the text that the app set since.
	revision: u32,
}

impl Default for Scene {
	fn default() -> Self {
		Self {
			tree: LayoutTree::new(1.),
			nodes: HashMap::new(),
			lists: HashMap::new(),
			root: None,
			over_tree: Vec::new(),
		}
	}
}

impl Scene {
	pub(crate) fn apply(&mut self, batch: &Batch<'_>) {
		self.tree
			.apply(batch)
			.expect("the engine sends a well-formed tree");
		for op in batch.ops() {
			match op {
				Op::Create { node, kind } => {
					if kind == NodeKind::List {
						self.lists.insert(node, List::default());
					}
					let created = Node {
						kind,
						children: Vec::new(),
						look: Look::default(),
						semantics: Semantics::default(),
						revision: 0,
					};
					self.nodes.insert(node, created);
				}
				Op::Delete { node } => {
					self.nodes.remove(&node);
					self.lists.remove(&node);
					self.over_tree.retain(|&overlay| overlay != node);
				}
				Op::SetProps { node, props } => {
					let Node {
						look, semantics, ..
					} = self
						.nodes
						.get_mut(&node)
						.expect("the engine names only nodes it created");
					let mut list = self.lists.get_mut(&node);
					for change in props {
						let prop = match change {
							PropChange::Set(prop) => prop,
							PropChange::Reset(id) => id.default_value(),
							PropChange::Bind(_) => continue,
						};
						look.set(prop);
						semantics.set(prop);
						if let Some(list) = &mut list {
							list.set(prop);
						}
					}
				}
				Op::SetChildren { node, children } => {
					self.node_mut(node).children = children.collect();
				}
				Op::SetRoot { node } => self.root = Some(node),
				Op::ShowOverlay { node } => self.over_tree.push(node),
				Op::SetText {
					node,
					base,
					forced,
					text,
					..
				} => {
					let input = self.node_mut(node);
					if forced || input.revision == base {
						input.look.set(Prop::Text(text));
						input.revision = base;
					}
				}
				Op::ListSplice { node, .. }
				| Op::ListRows { node, .. }
				| Op::ListMove { node, .. }
				| Op::ListScrollTo { node, .. }
				| Op::ListAnimateScrollTo { node, .. }
				| Op::ListScrollToStart { node, .. }
				| Op::ListPauseFollowing { node, .. }
				| Op::ListReveal { node, .. }
				| Op::ListAnimateReveal { node, .. } => {
					let list = self.lists.get_mut(&node);
					list.expect("the engine runs list ops on lists").apply(op);
				}
				_ => {}
			}
		}
	}

	/// Has the user edit the text of the text input `node` to `text`, as its host counts an edit,
	/// and returns the text's revision then, or `None` if the input takes no edit.
	pub(crate) fn edit(&mut self, node: NodeId, text: &str) -> Option<u32> {
		let input = self.node_mut(node);
		if !input.semantics.is_editable() {
			return None;
		}
		input.revision += 1;
		input.look.set(Prop::Text(text));
		let revision = input.revision;
		self.tree.measure_again(node);
		Some(revision)
	}

	/// The revision and the text of the text input `node`, as its host has them, or `None` if the
	/// input takes no edit.
	pub(crate) fn text_input(&self, node: NodeId) -> Option<(u32, &str)> {
		let input = &self.nodes[&node];
		let editable = input.semantics.is_editable();
		editable.then(|| (input.revision, input.look.text()))
	}

	/// Pads the nodes that avoid the system bars and the keyboard by `safe_area`, and those that
	/// avoid the keyboard by `keyboard` where that is more.
	pub(crate) fn set_insets(&mut self, safe_area: Insets, keyboard: f32) {
		self.tree.set_safe_area(safe_area);
		self.tree.set_keyboard(keyboard);
	}

	/// Lays the screen out, and returns the rows that each list that it shows wants next, as its
	/// host asks for them, with the list's version.
	pub(crate) fn wanted_rows(&mut self, screen: Size<f32>) -> Vec<(NodeId, u32, Range<u32>)> {
		self.lay_out(screen);
		let wanted = self.lists.iter_mut().filter_map(|(&node, list)| {
			let rows = list.wanted()?;
			Some((node, list.version, rows))
		});
		wanted.collect()
	}

	pub(crate) fn svg(&mut self, screen: Size<f32>) -> String {
		let frames = self.lay_out(screen);
		let mut svg = String::new();
		self.write_svg(screen, &frames, &mut svg)
			.expect("writing to a String does not fail");
		svg
	}

	/// What the screen shows once it is laid out, or `None` if it shows no root.
	pub(crate) fn screen(&mut self, screen: Size<f32>) -> Option<Screen> {
		let frames = self.lay_out(screen);
		let mut shown = Shown {
			scene: self,
			frames: &frames,
			back_handlers: Vec::new(),
			takes: HashMap::new(),
		};
		let mut tree = shown.view(self.root?, (0., 0.), None)?;
		for &overlay in &self.over_tree {
			tree.children.extend(shown.view(overlay, (0., 0.), None));
		}
		let Shown {
			back_handlers,
			takes,
			..
		} = shown;
		let overlays = self.overlays().into_iter().map(|node| Overlay {
			node,
			modal: self.nodes[&node].semantics.modal,
		});
		Some(Screen {
			tree,
			overlays: overlays.collect(),
			back_handlers,
			takes,
		})
	}

	/// Lays the tree out as a host does: each prop that stopped following a frame is shown at its
	/// own value first, and each that follows one at that frame's length after, which takes a
	/// second layout if the frame's length moved a width.
	fn lay_out(&mut self, screen: Size<f32>) -> HashMap<NodeId, Frame> {
		let Self {
			tree, nodes, lists, ..
		} = self;
		let available = Size {
			width: Some(screen.width),
			height: Some(screen.height),
		};
		let mut shown = Vec::new();
		tree.unfollow_frame_lengths(|node, prop| shown.push((node, prop)));
		loop {
			for (node, prop) in shown.drain(..) {
				tree.show(node, prop);
			}
			tree.compute(available, |node, constraint| {
				measure(&nodes[&node], constraint)
			});
			tree.resolve_frame_lengths(|node, prop| shown.push((node, prop)));
			if shown.iter().all(|(_, prop)| prop.id() != PropId::Width) {
				break;
			}
		}
		let mut frames = tree.frames().collect();
		lay_out_rows(tree, nodes, lists, &mut frames);
		frames
	}

	/// The overlays that are shown, from the bottom one to the top one, as the last layout left the
	/// rows of lists.
	fn overlays(&self) -> Vec<NodeId> {
		let mut overlays = Vec::new();
		let mut pending = Vec::from_iter(self.root.iter().chain(&self.over_tree).copied());
		while let Some(id) = pending.pop() {
			let node = &self.nodes[&id];
			if node.look.is_drawn() {
				if node.kind == NodeKind::Overlay {
					overlays.push(id);
				}
				pending.extend(&node.children);
				pending.extend(self.lists.get(&id).into_iter().flat_map(List::shown));
			}
		}
		overlays.sort_by_key(|overlay| {
			let semantics = &self.nodes[overlay].semantics;
			(semantics.overlay_z_index, semantics.overlay_order)
		});
		overlays
	}

	fn write_svg(
		&self, screen: Size<f32>, frames: &HashMap<NodeId, Frame>, svg: &mut impl Write,
	) -> fmt::Result {
		let Size { width, height } = screen;
		write!(
			svg,
			r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="sans-serif">"#
		)?;
		let layers = self.root.into_iter().chain(self.overlays());
		for layer in layers {
			self.draw(layer, frames, svg)?;
		}
		writeln!(svg, "</svg>")
	}

	/// Draws `node` and what is in it, but the overlays declared in it, which are drawn above.
	fn draw(
		&self, node: NodeId, frames: &HashMap<NodeId, Frame>, svg: &mut impl Write,
	) -> fmt::Result {
		let Node {
			kind,
			children,
			look,
			..
		} = &self.nodes[&node];
		if !look.is_drawn() || look.only_cuts() {
			return Ok(());
		}
		let frame = frames[&node];
		look.open(&frame, svg)?;
		match kind {
			NodeKind::Text | NodeKind::TextInput => look.draw_text(frame.width, svg)?,
			NodeKind::Svg => look.draw_svg(node, &frame, svg)?,
			_ => {}
		}
		for &child in children {
			if self.nodes[&child].kind != NodeKind::Overlay {
				self.draw(child, frames, svg)?;
			}
		}
		for row in self.lists.get(&node).into_iter().flat_map(List::shown) {
			self.draw(row, frames, svg)?;
		}
		look.close(&frame, svg)
	}

	fn node_mut(&mut self, node: NodeId) -> &mut Node {
		self.nodes
			.get_mut(&node)
			.expect("the engine names only nodes it created")
	}
}

/// Gathers what the screen shows, from one layout.
struct Shown<'scene> {
	scene: &'scene Scene,
	frames: &'scene HashMap<NodeId, Frame>,
	back_handlers: Vec<BackHandler>,
	takes: HashMap<NodeId, Takes>,
}

impl Shown<'_> {
	/// The view of `id`, a node in the overlay `overlay` or in the window's content if that is
	/// `None`, whose parent's top left corner is at `origin`, or `None` if it is not drawn.
	fn view(
		&mut self, id: NodeId, origin: (f32, f32), overlay: Option<NodeId>,
	) -> Option<ViewNode> {
		let scene = self.scene;
		let Node {
			kind,
			children,
			look,
			semantics,
			..
		} = &scene.nodes[&id];
		if !look.is_drawn() {
			return None;
		}
		let frame = self.frames[&id];
		let (x, y, overlay) = if *kind == NodeKind::Overlay {
			(frame.x, frame.y, Some(id))
		} else {
			(origin.0 + frame.x, origin.1 + frame.y, overlay)
		};
		if let Some(order) = semantics.back_handler {
			self.back_handlers.push(BackHandler {
				node: id,
				order,
				overlay,
			});
		}
		if let Some(takes) = semantics.takes(*kind) {
			self.takes.insert(id, takes);
		}
		let mut shown_children = Vec::new();
		for &child in children {
			shown_children.extend(self.view(child, (x, y), overlay));
		}
		for row in scene.lists.get(&id).into_iter().flat_map(List::shown) {
			shown_children.extend(self.view(row, (x, y), overlay));
		}
		let given = |value: &str| (!value.is_empty()).then(|| value.to_owned());
		Some(ViewNode {
			id,
			kind: *kind,
			bounds: Rect {
				x,
				y,
				width: frame.width,
				height: frame.height,
			},
			text: matches!(kind, NodeKind::Text | NodeKind::TextInput)
				.then(|| look.text().to_owned()),
			test_tag: given(&semantics.test_tag),
			label: given(&semantics.label),
			role: semantics.role,
			checked: semantics.checked,
			disabled: semantics.disabled,
			clickable: semantics.clickable,
			focusable: semantics.focusable,
			children: shown_children,
		})
	}
}

/// Lays out the rows of each list in `frames` that have a node, from the first on until they fill
/// the list, one after another from its start, as nothing is scrolled, and the rows of the lists
/// in them. Each row's frame is put in `frames`, and those of the nodes in it.
fn lay_out_rows(
	tree: &mut LayoutTree, nodes: &HashMap<NodeId, Node>, lists: &mut HashMap<NodeId, List>,
	frames: &mut HashMap<NodeId, Frame>,
) {
	for list in lists.values_mut() {
		list.hide();
	}
	let mut pending: Vec<NodeId> = frames
		.keys()
		.filter(|node| lists.contains_key(node))
		.copied()
		.collect();
	while let Some(node) = pending.pop() {
		let list = lists.get_mut(&node).expect("only lists are pending");
		let frame = frames[&node];
		let (across, length) = if list.horizontal {
			(frame.height, frame.width)
		} else {
			(frame.width, frame.height)
		};
		let mut along = 0.;
		let mut shown = 0;
		for row in list.given() {
			if along >= length {
				break;
			}
			let start = along;
			along += tree.compute_row(row, across, |measured, constraint| {
				measure(&nodes[&measured], constraint)
			});
			for (laid_out, mut frame) in tree.frames() {
				if laid_out == row {
					*if list.horizontal {
						&mut frame.x
					} else {
						&mut frame.y
					} += start;
				}
				if nodes[&laid_out].kind == NodeKind::List {
					pending.push(laid_out);
				}
				frames.insert(laid_out, frame);
			}
			shown += 1;
		}
		list.laid_out(shown, along >= length);
	}
}

/// The size of the content of `node`, which the layout measures: of its text, as
/// [`Look::lines`] breaks it at a whole number of pixels, as is the frame that it is drawn in.
fn measure(node: &Node, constraint: Size<Constraint>) -> Size<f32> {
	let wrap_width = match constraint.width {
		Constraint::Exactly(width) | Constraint::AtMost(width) => Some(width.floor()),
		Constraint::MinContent => Some(0.),
		Constraint::MaxContent => None,
	};
	let lines = node.look.lines(wrap_width);
	let width = match constraint.width {
		Constraint::Exactly(width) => width,
		Constraint::AtMost(_) | Constraint::MinContent | Constraint::MaxContent => {
			let widest = lines.iter().map(|line| node.look.width_of(line));
			widest.fold(0., f32::max).ceil()
		}
	};
	let height = match constraint.height {
		Constraint::Exactly(height) => height,
		Constraint::AtMost(_) | Constraint::MinContent | Constraint::MaxContent => {
			node.look.height_of(lines.len()).ceil()
		}
	};
	Size { width, height }
}
