//! A window that shows a wide navigation rail, and lays it out as the host does, with each bound
//! prop at what its value gives at any number.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{Environment, NodeId, Role, Settled, TestApp};
use gpui::prelude::*;
use gpui::{App, bounds, div, point, px, size};
use gpui_android_components::WideNavigationRail;
use gpui_android_layout::{Constraint, LayoutTree, Size};
use gpui_android_wire::{Batch, Mapping, Op, Prop, PropChange, PropId, Timing, ValueId};

use crate::support::{self, Icons, Stops, shown_at};

const WINDOW: (f32, f32) = (600., 800.);

pub(super) type Frame = [f32; 4];

pub(super) struct Shown {
	pub(super) app: TestApp,
	pub(super) batches: Vec<Vec<u8>>,
	expanded: Rc<Cell<bool>>,
	pub(super) text: (f32, f32),
	width: f32,
}

pub(super) struct Item {
	pub(super) tab: NodeId,
	pub(super) pill: NodeId,
	pub(super) icon: NodeId,
	pub(super) under: NodeId,
	pub(super) beside: NodeId,
}

impl Shown {
	pub(super) fn new<E: IntoElement>(
		build: impl Fn(bool) -> E + 'static, expanded: bool, text: (f32, f32),
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		let shared = Rc::new(Cell::new(expanded));
		support::open(&mut app, {
			let expanded = Rc::clone(&shared);
			move || {
				div()
					.h(px(WINDOW.1))
					.child(build(expanded.get()))
					.into_any_element()
			}
		});
		app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(WINDOW.0), px(WINDOW.1));
			environment
		});
		let batches = app.take_batches();
		Self {
			app,
			batches,
			expanded: shared,
			text,
			width: WINDOW.0,
		}
	}

	pub(super) fn narrow(&mut self, width: f32) {
		self.width = width;
		self.app.environment_changed({
			let mut environment = Environment::default();
			environment.viewport_size = size(px(width), px(WINDOW.1));
			environment
		});
		self.batches.extend(self.app.take_batches());
	}

	pub(super) fn laid_out(
		build: impl Fn(bool) -> WideNavigationRail + 'static, expanded: bool, text: (f32, f32),
	) -> Self {
		let mut shown = Self::new(build, expanded, text);
		shown.report();
		shown
	}

	pub(super) fn report(&mut self) {
		let listening = self.listening();
		self.report_nodes(&listening);
	}

	pub(super) fn listening(&self) -> Vec<NodeId> {
		let mut listening: Vec<NodeId> = self
			.props()
			.into_iter()
			.filter(|(_, props)| props.contains(&Prop::ReportsLayout(true)))
			.map(|(node, _)| node)
			.collect();
		listening.sort();
		listening
	}

	pub(super) fn report_nodes(&mut self, nodes: &[NodeId]) {
		let at = if self.expanded.get() { 1. } else { 0. };
		let layout = self.layout(at);
		for &node in nodes {
			let [x, y, width, height] = layout[&node];
			self.app.laid_out(
				node,
				bounds(point(px(x), px(y)), size(px(width), px(height))),
			);
		}
		self.batches.extend(self.app.take_batches());
	}

	pub(super) fn set_expanded(&mut self, expanded: bool) {
		self.expanded.set(expanded);
		self.app.update(App::refresh_windows);
		self.batches.extend(self.app.take_batches());
	}

	pub(super) fn settle(&mut self) {
		let (value, token, target, _) = self.animation();
		self.app
			.value_settled(value, token, Settled::Completed(target));
		self.batches.extend(self.app.take_batches());
	}

	pub(super) fn ops(&self) -> impl Iterator<Item = Op<'_>> {
		self.batches.iter().flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
	}

	pub(super) fn props(&self) -> HashMap<NodeId, Vec<Prop<'_>>> {
		let mut nodes: HashMap<NodeId, Vec<Prop<'_>>> = HashMap::new();
		for op in self.ops() {
			if let Op::SetProps { node, props } = op {
				let set = nodes.entry(node).or_default();
				for change in props {
					match change {
						PropChange::Set(prop) => {
							set.retain(|kept| kept.id() != prop.id());
							set.push(prop);
						}
						PropChange::Reset(prop) => set.retain(|kept| kept.id() != prop),
						PropChange::Bind(_) => {}
					}
				}
			}
		}
		nodes
	}

	pub(super) fn bound(&self) -> HashMap<(NodeId, PropId), (ValueId, Stops<'_>)> {
		let mut bound = HashMap::new();
		for op in self.ops() {
			if let Op::SetProps { node, props } = op {
				for change in props {
					match change {
						PropChange::Bind(binding) => {
							let Mapping::Stops(stops) = binding.mapping else {
								panic!("a rail binds props to stops: {binding:?}");
							};
							bound.insert(
								(node, stops.prop()),
								(binding.value, stops.iter().collect()),
							);
						}
						PropChange::Set(prop) => {
							bound.remove(&(node, prop.id()));
						}
						PropChange::Reset(prop) => {
							bound.remove(&(node, prop));
						}
					}
				}
			}
		}
		bound
	}

	pub(super) fn animation(&self) -> (ValueId, u32, f32, Timing) {
		self.ops()
			.filter_map(|op| match op {
				Op::AnimateValue {
					value,
					token,
					target,
					timing,
				} => Some((value, token, target, timing)),
				_ => None,
			})
			.last()
			.expect("the rail has moved its value")
	}

	pub(super) fn observes(&self) -> bool {
		self.ops()
			.filter_map(|op| match op {
				Op::ObserveValue { observed, .. } => Some(observed),
				_ => None,
			})
			.last()
			.unwrap_or(false)
	}

	pub(super) fn layout(&self, at: f32) -> HashMap<NodeId, Frame> {
		let mut tree = LayoutTree::new(1.);
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			tree.apply(&batch)
				.expect("the engine sends a well-formed tree");
		}
		for ((node, _), (_, stops)) in self.bound() {
			tree.show(node, shown_at(&stops, at));
		}
		let screen = Size {
			width: Some(self.width),
			height: Some(WINDOW.1),
		};
		let (width, height) = self.text;
		tree.compute(screen, |_, room| wrapped(width, height, room.width));
		tree.frames()
			.map(|(node, frame)| (node, [frame.x, frame.y, frame.width, frame.height]))
			.collect()
	}

	pub(super) fn frames(&self, at: f32) -> HashMap<NodeId, Frame> {
		let layout = self.layout(at);
		let mut parents = HashMap::new();
		for (parent, children) in support::children(self.ops()) {
			for child in children {
				parents.insert(child, parent);
			}
		}
		layout
			.iter()
			.map(|(&node, &frame)| {
				let mut frame = frame;
				let mut next = parents.get(&node);
				while let Some(parent) = next {
					frame[0] += layout[parent][0];
					frame[1] += layout[parent][1];
					next = parents.get(parent);
				}
				(node, frame)
			})
			.collect()
	}

	pub(super) fn nodes(&self) -> (NodeId, Vec<Item>) {
		let children = support::children(self.ops());
		let mut tabs: Vec<NodeId> = self
			.props()
			.into_iter()
			.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Tab))))
			.map(|(node, _)| node)
			.collect();
		tabs.sort();
		let parent = |node: NodeId| {
			children
				.iter()
				.find(|(_, children)| children.contains(&node))
				.map(|(parent, _)| *parent)
				.expect("the node is in the window")
		};
		let rail = parent(parent(tabs[0]));
		let first = |node: NodeId| children[&node][0];
		let items = tabs
			.into_iter()
			.map(|tab| {
				let ([indicator, icon, under, beside] | [indicator, icon, under, beside, _]) =
					children[&first(tab)][..]
				else {
					panic!("an item's content is its indicator, icon, labels and optional ripple");
				};
				Item {
					tab,
					pill: first(first(indicator)),
					icon: first(icon),
					under: first(under),
					beside: first(beside),
				}
			})
			.collect();
		(rail, items)
	}

	pub(super) fn drawn(&self, at: f32) -> Vec<Frame> {
		let frames = self.frames(at);
		let (rail, items) = self.nodes();
		let mut drawn = vec![frames[&rail]];
		for item in items {
			let label = if at < 0.5 { item.under } else { item.beside };
			drawn.extend([item.tab, item.pill, item.icon, label].map(|node| frames[&node]));
		}
		drawn
	}
}

/// The size of a text that is `width` by `height` dp on one line, which breaks into two lines in
/// less room than that, and in two halves for its least width.
fn wrapped(width: f32, height: f32, room: Constraint) -> Size<f32> {
	let room = match room {
		Constraint::Exactly(room) | Constraint::AtMost(room) => room,
		Constraint::MinContent => width / 2.,
		Constraint::MaxContent => width,
	};
	if room >= width {
		Size { width, height }
	} else {
		Size {
			width: room.max(width / 2.),
			height: 2. * height,
		}
	}
}
