//! A window that shows one component in Material's baseline colors, and what it sends the host.

use std::borrow::Cow;
use std::collections::HashMap;

use gpui::android::{Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{
	AnyElement, AssetSource, Hsla, Result, SharedString, Window, WindowOptions, div, px, rgb, size,
};
use gpui_android_components::{ColorScheme, Colors, Theme};
use gpui_android_layout::{Constraint, Frame, Insets, LayoutTree, Size};
use gpui_android_wire::{
	Batch, Binding, Brush, Command, DefiniteLength, DisplayList, Length, Mapping, NodeKind, Op,
	Prop, PropChange, PropId, Rgba, Sides, Timing, TimingKind, ValueId,
};

struct Screen {
	build: Box<dyn Fn() -> AnyElement>,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().flex().flex_col().items_start().child((self.build)())
	}
}

pub fn open(app: &mut TestApp, build: impl Fn() -> AnyElement + 'static) {
	app.update(|cx| {
		let colors = Colors::custom(ColorScheme::light(), ColorScheme::dark());
		Theme::set(
			Theme {
				colors,
				..Theme::default()
			},
			cx,
		);
		cx.open_window(WindowOptions::default(), |_, cx| {
			cx.new(|_| Screen {
				build: Box::new(build),
			})
		})
		.expect("the app has no window yet");
	});
}

pub fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::new();
	open(&mut app, move || build().into_any_element());
	batch(&mut app)
}

pub fn with_role(bytes: &[u8], role: Role) -> (NodeId, Vec<Prop<'_>>) {
	let mut nodes = props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(role))));
	let node = nodes
		.next()
		.unwrap_or_else(|| panic!("no node is a {role:?}"));
	assert!(nodes.next().is_none(), "one node is a {role:?}");
	node
}

pub fn ops(app: &mut TestApp) -> Vec<String> {
	let ops = |bytes: &Vec<u8>| -> Vec<String> {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch.ops().map(|op| format!("{op:?}")).collect()
	};
	app.take_batches().iter().flat_map(ops).collect()
}

pub fn props(bytes: &[u8]) -> HashMap<NodeId, Vec<Prop<'_>>> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut nodes = HashMap::new();
	for op in batch.ops() {
		if let Op::SetProps { node, props } = op {
			let set = props.filter_map(|change| match change {
				PropChange::Set(prop) => Some(prop),
				_ => None,
			});
			nodes.insert(node, set.collect());
		}
	}
	nodes
}

pub fn children<'a>(ops: impl IntoIterator<Item = Op<'a>>) -> HashMap<NodeId, Vec<NodeId>> {
	let mut nodes = HashMap::new();
	for op in ops {
		if let Op::SetChildren { node, children } = op {
			nodes.insert(node, children.collect());
		}
	}
	nodes
}

/// What `build` sends the host: the batch that adds it, and the one that draws its first canvas
/// once the host lays the canvas out `size` dp wide and tall.
pub fn sent<E: IntoElement>(
	build: impl Fn() -> E + 'static, size: (f32, f32),
) -> (Vec<u8>, Vec<u8>) {
	let mut app = TestApp::new();
	open(&mut app, move || build().into_any_element());
	let added = batch(&mut app);
	let parsed = Batch::parse(&added).expect("the engine writes well-formed batches");
	let mut canvases = parsed.ops().filter_map(|op| match op {
		Op::Create {
			node,
			kind: NodeKind::Canvas,
		} => Some(node),
		_ => None,
	});
	let canvas = canvases.next().expect("a node is a canvas");
	app.canvas_size(canvas, size.0, size.1);
	(added, batch(&mut app))
}

pub fn indicator(bytes: &[u8]) -> Vec<Prop<'_>> {
	let mut indicators = props(bytes)
		.into_values()
		.filter(|props| props.contains(&Prop::AccessibilityRole(Some(Role::ProgressIndicator))));
	let props = indicators.next().expect("a node is a progress indicator");
	assert!(
		indicators.next().is_none(),
		"one node is a progress indicator"
	);
	props
}

pub fn assert_sized(props: &[Prop<'_>], width: f32, height: f32) {
	for prop in [
		Prop::Width(Length::Dp(width)),
		Prop::Height(Length::Dp(height)),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
}

pub fn bindings(bytes: &[u8]) -> Vec<(NodeId, Binding<'_>)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut bindings = Vec::new();
	for op in batch.ops() {
		if let Op::SetProps { node, props } = op {
			bindings.extend(props.filter_map(|change| match change {
				PropChange::Bind(binding) => Some((node, binding)),
				_ => None,
			}));
		}
	}
	bindings
}

pub const fn spring(stiffness: f32, damping_ratio: f32) -> Timing {
	Timing {
		kind: TimingKind::Spring,
		duration: 0.,
		x1: 0.,
		y1: 0.,
		x2: 0.,
		y2: 0.,
		stiffness,
		damping_ratio,
		delay: 0.,
	}
}

pub fn animations(bytes: &[u8]) -> Vec<(ValueId, u32, f32, Timing)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let animations = batch.ops().filter_map(|op| match op {
		Op::AnimateValue {
			value,
			token,
			target,
			timing,
		} => Some((value, token, target, timing)),
		_ => None,
	});
	animations.collect()
}

/// A color that the tests give components in place of the theme's, which the host gets as [`RED`].
pub fn red() -> Hsla {
	rgb(0x00ff_0000).into()
}

pub const RED: Rgba = Rgba(0xff00_00ff);

/// A color that the tests give components in place of the theme's, which the host gets as
/// [`BLUE`].
pub fn blue() -> Hsla {
	rgb(0x0000_00ff).into()
}

pub const BLUE: Rgba = Rgba(0x0000_ffff);

/// The display list of the one canvas in `bytes`.
pub fn display_list(bytes: &[u8]) -> DisplayList<'_> {
	let mut lists = props(bytes)
		.into_values()
		.flatten()
		.filter_map(|prop| match prop {
			Prop::DisplayList(list) => Some(list),
			_ => None,
		});
	let list = lists.next().expect("a node is a canvas");
	assert!(lists.next().is_none(), "one node is a canvas");
	list
}

/// The sides at which each node in `bytes` that the safe area pads is padded.
pub fn safe_area_paddings(bytes: &[u8]) -> Vec<Sides> {
	let paddings = props(bytes)
		.into_values()
		.flatten()
		.filter_map(|prop| match prop {
			Prop::SafeAreaPadding(sides) => Some(sides),
			_ => None,
		});
	paddings.collect()
}

/// The colors of the solid strokes and fills that `list` draws, in order.
pub fn paints(list: &DisplayList<'_>) -> Vec<Rgba> {
	let paints = list.commands().map(|command| match command {
		Command::Stroke {
			brush: Brush::Solid(color),
			..
		}
		| Command::Fill {
			brush: Brush::Solid(color),
			..
		} => color,
		_ => panic!("a solid stroke or fill: {command:?}"),
	});
	paints.collect()
}

pub fn batch(app: &mut TestApp) -> Vec<u8> {
	let mut batches = app.take_batches();
	assert_eq!(batches.len(), 1, "expected one batch");
	batches.remove(0)
}

pub fn frames(bytes: &[u8], text_width: f32) -> Vec<[f32; 4]> {
	frames_shown(&[bytes], text_width, [])
}

pub fn frames_shown<'a>(
	batches: &[&[u8]], text_width: f32, shown: impl IntoIterator<Item = (NodeId, Prop<'a>)>,
) -> Vec<[f32; 4]> {
	let frames = laid_out(batches, text_width, &screen(), shown);
	frames.into_iter().map(|(_, frame)| frame).collect()
}

pub fn node_frames<'a>(
	batches: &[&[u8]], text_width: f32, shown: impl IntoIterator<Item = (NodeId, Prop<'a>)>,
) -> HashMap<NodeId, [f32; 4]> {
	laid_out(batches, text_width, &screen(), shown)
		.into_iter()
		.collect()
}

fn screen() -> Environment {
	let mut environment = Environment::default();
	environment.viewport_size = size(px(400.), px(800.));
	environment
}

pub fn frames_in(bytes: &[u8], text_width: f32, environment: &Environment) -> Vec<[f32; 4]> {
	let frames = laid_out(&[bytes], text_width, environment, []);
	frames.into_iter().map(|(_, frame)| frame).collect()
}

fn laid_out<'a>(
	batches: &[&[u8]], text_width: f32, environment: &Environment,
	shown: impl IntoIterator<Item = (NodeId, Prop<'a>)>,
) -> Vec<(NodeId, [f32; 4])> {
	let mut tree = LayoutTree::new(1.);
	for bytes in batches {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		tree.apply(&batch)
			.expect("the engine sends a well-formed tree");
	}
	for (node, prop) in shown {
		tree.show(node, prop);
	}
	let safe_area = &environment.safe_area;
	tree.set_safe_area(Insets {
		top: safe_area.top.into(),
		right: safe_area.right.into(),
		bottom: safe_area.bottom.into(),
		left: safe_area.left.into(),
	});
	let screen = Size {
		width: Some(environment.viewport_size.width.into()),
		height: Some(environment.viewport_size.height.into()),
	};
	lay_out(&mut tree, screen, |_, _| Size {
		width: text_width,
		height: 20.,
	});
	let mut frames: Vec<(NodeId, Frame)> = tree.frames().collect();
	frames.sort_by_key(|(node, _)| *node);
	let frame =
		|(node, frame): (NodeId, Frame)| (node, [frame.x, frame.y, frame.width, frame.height]);
	frames.into_iter().skip(1).map(frame).collect()
}

/// The frame of each node that `batches`, sent in that order, show, as `[x, y, width, height]` in
/// the window, on a screen of the size of `environment`'s viewport, whose edges its safe area
/// covers and whose bottom its keyboard covers, where every text is `text_width` dp wide and 20 dp
/// tall.
pub fn window_frames(
	batches: &[Vec<u8>], text_width: f32, environment: &Environment,
) -> HashMap<NodeId, [f32; 4]> {
	let mut tree = LayoutTree::new(1.);
	let mut parents = HashMap::new();
	let mut overlays = Vec::new();
	for bytes in batches {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		tree.apply(&batch)
			.expect("the engine sends a well-formed tree");
		for op in batch.ops() {
			match op {
				Op::SetChildren { node, children } => {
					parents.extend(children.map(|child| (child, node)));
				}
				Op::Create {
					node,
					kind: NodeKind::Overlay,
				} => overlays.push(node),
				_ => {}
			}
		}
	}
	let safe_area = &environment.safe_area;
	tree.set_safe_area(Insets {
		top: safe_area.top.into(),
		right: safe_area.right.into(),
		bottom: safe_area.bottom.into(),
		left: safe_area.left.into(),
	});
	tree.set_keyboard(environment.window_insets.ime.bottom.into());
	let screen = Size {
		width: Some(environment.viewport_size.width.into()),
		height: Some(environment.viewport_size.height.into()),
	};
	lay_out(&mut tree, screen, |_, _| Size {
		width: text_width,
		height: 20.,
	});
	let own: HashMap<NodeId, Frame> = tree.frames().collect();
	own.iter()
		.map(|(&node, frame)| {
			let (mut x, mut y) = (frame.x, frame.y);
			let mut at = node;
			while let Some(parent) = parents
				.get(&at)
				.filter(|_| !overlays.contains(&at))
				.and_then(|parent| own.get_key_value(parent))
			{
				x += parent.1.x;
				y += parent.1.y;
				at = *parent.0;
			}
			(node, [x, y, frame.width, frame.height])
		})
		.collect()
}

pub fn live_props(batches: &[Vec<u8>]) -> HashMap<NodeId, Vec<Prop<'_>>> {
	let mut nodes: HashMap<NodeId, Vec<Prop<'_>>> = HashMap::new();
	for bytes in batches {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			match op {
				Op::Create { node, .. } => {
					nodes.insert(node, Vec::new());
				}
				Op::Delete { node } => {
					nodes.remove(&node);
				}
				Op::SetProps { node, props } => {
					let set = nodes.entry(node).or_default();
					for change in props {
						match change {
							PropChange::Set(prop) => {
								set.retain(|kept| kept.id() != prop.id());
								set.push(prop);
							}
							PropChange::Reset(id) => set.retain(|kept| kept.id() != id),
							PropChange::Bind(_) => {}
						}
					}
				}
				_ => {}
			}
		}
	}
	nodes
}

pub fn live_with(batches: &[Vec<u8>], prop: &Prop<'_>) -> Vec<NodeId> {
	let mut nodes: Vec<NodeId> = live_props(batches)
		.into_iter()
		.filter(|(_, props)| props.contains(prop))
		.map(|(node, _)| node)
		.collect();
	nodes.sort();
	nodes
}

pub fn tagged(batches: &[Vec<u8>], tag: &str) -> NodeId {
	let nodes = live_with(batches, &Prop::TestTag(tag));
	let [node] = nodes[..] else {
		panic!("one node is tagged {tag}: {nodes:?}");
	};
	node
}

/// Lays `tree` out in `screen`, with each text, native view and text input as large as `measure`
/// says, as a host does: it first shows each prop that stopped following a frame at its own value,
/// then lays the tree out, shows each prop that takes its length from a frame at that length, and
/// lays the tree out again if one did. Returns those props, by node, in the order they were shown.
///
/// # Panics
///
/// Panics if the second layout gives a width another length, which the layout tree's rule for
/// widths that follow frames does not let happen.
pub fn lay_out(
	tree: &mut LayoutTree, screen: Size<Option<f32>>,
	measure: impl Fn(NodeId, Size<Constraint>) -> Size<f32>,
) -> Vec<(NodeId, Prop<'static>)> {
	let mut shown = Vec::new();
	tree.unfollow_frame_lengths(|node, prop| shown.push((node, prop)));
	for &(node, prop) in &shown {
		tree.show(node, prop);
	}
	let own = shown.len();
	tree.compute(screen, &measure);
	tree.resolve_frame_lengths(|node, prop| shown.push((node, prop)));
	let first = shown.len();
	for &(node, prop) in &shown[own..] {
		tree.show(node, prop);
	}
	if first > own {
		tree.compute(screen, &measure);
		tree.resolve_frame_lengths(|node, prop| shown.push((node, prop)));
		let second = &shown[first..];
		assert!(
			second.iter().all(|(_, prop)| prop.id() != PropId::Width),
			"the second layout moves no frame that a width follows, but it shows {second:?}"
		);
		for &(node, prop) in second {
			tree.show(node, prop);
		}
	}
	shown
}

pub fn bound(batches: &[Vec<u8>]) -> HashMap<(NodeId, PropId), (ValueId, Stops<'_>)> {
	let mut bound = HashMap::new();
	for bytes in batches {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				match change {
					PropChange::Bind(binding) => {
						let Mapping::Stops(stops) = binding.mapping else {
							panic!("a component binds props to stops: {binding:?}");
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

pub const ADD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>"#;

pub struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "add.svg").then_some(Cow::Borrowed(ADD.as_bytes())))
	}

	fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
		Ok(vec![])
	}
}

pub type Stops<'bytes> = Vec<(f32, Prop<'bytes>)>;

/// What a host shows of a prop bound through `stops` while its value is at `at`: linear between
/// the stops and clamped outside them.
pub fn shown_at(stops: &[(f32, Prop<'_>)], at: f32) -> Prop<'static> {
	let number = |prop: Prop<'_>| match prop {
		Prop::Width(Length::Dp(dp))
		| Prop::Height(Length::Dp(dp))
		| Prop::MarginTop(Length::Dp(dp))
		| Prop::MarginLeft(Length::Dp(dp))
		| Prop::RowGap(DefiniteLength::Dp(dp))
		| Prop::TranslateX(DefiniteLength::Dp(dp))
		| Prop::TranslateY(DefiniteLength::Dp(dp))
		| Prop::Opacity(dp) => dp,
		other => panic!("no component binds a prop such as {other:?}"),
	};
	let after = stops.partition_point(|(stop, _)| *stop <= at);
	let shown = if after == 0 {
		number(stops[0].1)
	} else if after == stops.len() {
		number(stops[after - 1].1)
	} else {
		let (start, from) = stops[after - 1];
		let (end, to) = stops[after];
		let (from, to) = (number(from), number(to));
		from + (to - from) * (at - start) / (end - start)
	};
	match stops[0].1 {
		Prop::Width(_) => Prop::Width(Length::Dp(shown)),
		Prop::Height(_) => Prop::Height(Length::Dp(shown)),
		Prop::MarginTop(_) => Prop::MarginTop(Length::Dp(shown)),
		Prop::MarginLeft(_) => Prop::MarginLeft(Length::Dp(shown)),
		Prop::RowGap(_) => Prop::RowGap(DefiniteLength::Dp(shown)),
		Prop::TranslateX(_) => Prop::TranslateX(DefiniteLength::Dp(shown)),
		Prop::TranslateY(_) => Prop::TranslateY(DefiniteLength::Dp(shown)),
		_ => Prop::Opacity(shown),
	}
}
