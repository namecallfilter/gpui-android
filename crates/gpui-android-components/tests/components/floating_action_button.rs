//! A FAB or an extended FAB is drawn with Compose's tokens and the theme's colors, raised, in a box
//! at least 48 dp square that the app's style places, tells accessibility services its label or
//! its text, and runs its handler when it is clicked. An extended FAB's text wraps where its box is
//! narrower than it. An extended FAB that the app collapses is its icon in a container as wide as
//! it is tall, which it narrows to as its text fades, and grows back from as its text fades in when
//! the app expands it, on two values that the host moves with the theme's motion.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{NodeId, Role, Settled, TestApp};
use gpui::prelude::*;
use gpui::{App, ElementId, SharedString, Svg, bounds, div, point, px, size, svg};
use gpui_android_components::{ExtendedFloatingActionButton, FloatingActionButton};
use gpui_android_wire::{
	Batch, DefiniteLength, Length, Mapping, Op, Overflow, Prop, PropChange, PropId, Rgba, Timing,
	ValueId,
};

use crate::support::{self, ADD, Icons, Stops, animations, frames, shown_at, spring};

const DEFAULT_SPATIAL: Timing = spring(380., 0.8);

const FAST_SPATIAL: Timing = spring(800., 0.6);

const DEFAULT_EFFECTS: Timing = spring(1600., 1.);

const FAST_EFFECTS: Timing = spring(3800., 1.);

const TEXT: f32 = 50.;

type Make = fn(ElementId, SharedString) -> ExtendedFloatingActionButton;

fn container<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> (NodeId, &'nodes [Prop<'bytes>]) {
	let mut buttons = nodes
		.iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Button))));
	let (node, props) = buttons.next().expect("a node is a button");
	assert!(buttons.next().is_none(), "one node is a button");
	(*node, props)
}

fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || build().into_any_element());
	support::batch(&mut app)
}

fn add() -> Svg {
	svg().path("add.svg")
}

#[test]
fn a_fab_is_drawn_with_compose_s_tokens_6_dp_up_and_does_not_change_while_pressed() {
	let bytes = shown(|| FloatingActionButton::new("add", "Add", add()).on_click(|_, _, _| {}));
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	support::assert_sized(props, 56., 56.);
	let set = format!("{props:?}");
	for prop in [
		"TopLeftRadius(16.0), TopRightRadius(16.0), BottomRightRadius(16.0), BottomLeftRadius(16.0)",
		"Elevation(6.0)",
		"TouchTarget(48.0)",
		"AccessibilityLabel(\"Add\")",
	] {
		assert!(set.contains(prop), "{prop} in {set}");
	}
	for prop in [
		Prop::Background(Rgba(0xeadd_ffff)),
		Prop::Ripple(Some(Rgba(0x2100_5d1a))),
	] {
		assert!(props.contains(&prop), "{prop:?} in {set}");
	}
	assert!(
		!props
			.iter()
			.any(|prop| matches!(prop, Prop::Pressed(_) | Prop::Transitions(_))),
		"a FAB looks the same while it is pressed, but for its ripple: {set}"
	);
	let icon = nodes
		.values()
		.find(|props| props.contains(&Prop::SvgDocument(ADD)))
		.expect("a node shows the icon");
	assert!(
		icon.contains(&Prop::TextColor(Rgba(0x2100_5dff))),
		"the icon is in on_primary_container: {icon:?}"
	);
}

fn corners(fab: fn() -> FloatingActionButton) -> f32 {
	let bytes = shown(fab);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	props
		.iter()
		.find_map(|prop| match prop {
			Prop::TopLeftRadius(radius) => Some(*radius),
			_ => None,
		})
		.expect("the container is rounded")
}

#[test]
fn each_size_of_fab_takes_its_corners_from_the_theme_s_shapes() {
	assert_eq!(corners(|| FloatingActionButton::new("f", "F", add())), 16.);
	assert_eq!(
		corners(|| FloatingActionButton::small("f", "F", add())),
		12.
	);
	assert_eq!(
		corners(|| FloatingActionButton::medium("f", "F", add())),
		20.
	);
	assert_eq!(
		corners(|| FloatingActionButton::large("f", "F", add())),
		28.
	);
}

#[test]
fn each_size_of_fab_has_its_container_and_icon_in_the_middle_of_its_box() {
	assert_eq!(
		frames(&shown(|| FloatingActionButton::new("f", "F", add())), 0.),
		[[0., 0., 56., 56.], [0., 0., 56., 56.], [16., 16., 24., 24.]]
	);
	assert_eq!(
		frames(&shown(|| FloatingActionButton::small("f", "F", add())), 0.),
		[[0., 0., 48., 48.], [4., 4., 40., 40.], [8., 8., 24., 24.]]
	);
	assert_eq!(
		frames(&shown(|| FloatingActionButton::medium("f", "F", add())), 0.),
		[[0., 0., 80., 80.], [0., 0., 80., 80.], [26., 26., 28., 28.]]
	);
	assert_eq!(
		frames(&shown(|| FloatingActionButton::large("f", "F", add())), 0.),
		[[0., 0., 96., 96.], [0., 0., 96., 96.], [30., 30., 36., 36.]]
	);
	let placed = shown(|| {
		FloatingActionButton::new("f", "F", add())
			.w(px(100.))
			.mt(px(8.))
	});
	assert_eq!(frames(&placed, 0.), [
		[0., 8., 100., 56.],
		[22., 0., 56., 56.],
		[16., 16., 24., 24.],
	]);
}

#[test]
fn a_click_on_a_fab_runs_its_handler() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::with_assets(Icons);
	let counted = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		FloatingActionButton::small("add", "Add", add())
			.on_click(move |_, _, _| counted.set(counted.get() + 1))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (fab, _) = container(&support::props(&bytes));
	app.click(fab);
	assert_eq!(clicks.get(), 1);
}

#[test]
fn an_extended_fab_is_drawn_with_compose_s_tokens_6_dp_up_in_the_type_style_of_its_size() {
	let container = |build: fn() -> ExtendedFloatingActionButton| {
		let bytes = shown(build);
		let nodes = support::props(&bytes);
		let row = nodes
			.values()
			.find(|props| props.iter().any(|prop| matches!(prop, Prop::ColumnGap(_))))
			.expect("a node lays out the icon and the text in a row");
		let text = nodes
			.values()
			.find(|props| props.iter().any(|prop| matches!(prop, Prop::Text(_))))
			.expect("a node shows the text");
		format!("{:?} {row:?} {text:?}", container(&nodes).1)
	};
	let set = container(|| ExtendedFloatingActionButton::new("e", "Edit").icon(add()));
	for prop in [
		"MinHeight(Dp(56.0))",
		"PaddingRight(Dp(20.0))",
		"PaddingLeft(Dp(16.0))",
		"ColumnGap(Dp(12.0))",
		"TopLeftRadius(16.0), TopRightRadius(16.0), BottomRightRadius(16.0), BottomLeftRadius(16.0)",
		"Background(Rgba(0xeaddffff))",
		"Elevation(6.0)",
		"TouchTarget(48.0)",
		"Ripple(Some(Rgba(0x21005d1a)))",
		"AccessibilityRole(Some(Button))",
		"TextColor(Rgba(0x21005dff)), TextSize(14.0), FontWeight(500.0)",
	] {
		assert!(set.contains(prop), "{prop} in {set}");
	}
	for (build, size, corner) in [
		(
			(|| ExtendedFloatingActionButton::small("e", "Edit").icon(add())) as fn() -> _,
			"FontWeight(500.0), LineHeight(1.5)",
			"TopLeftRadius(16.0)",
		),
		(
			|| ExtendedFloatingActionButton::medium("e", "Edit").icon(add()),
			"TextSize(22.0), LineHeight(1.2727273)",
			"TopLeftRadius(20.0)",
		),
		(
			|| ExtendedFloatingActionButton::large("e", "Edit").icon(add()),
			"TextSize(24.0), LineHeight(1.3333334)",
			"TopLeftRadius(28.0)",
		),
	] {
		let set = container(build);
		assert!(
			set.contains(size) && set.contains(corner),
			"{size} and {corner} in {set}"
		);
	}
}

#[test]
fn each_size_of_extended_fab_lays_out_its_icon_and_text_with_compose_s_spaces() {
	for ((make, _), expanded) in COLLAPSED.into_iter().zip(EXPANDED) {
		let frames = frames(
			&shown(move || make("e".into(), "E".into()).icon(add())),
			TEXT,
		);
		assert_eq!(frames[..5], expanded);
		assert_eq!(frames[5], [0., 0., TEXT, 20.], "the text fills its room");
	}
}

#[test]
fn an_extended_fab_is_at_least_its_least_width_with_what_is_in_it_centered() {
	assert_eq!(
		frames(
			&shown(|| ExtendedFloatingActionButton::new("e", "E").icon(add())),
			0.
		)[..5],
		[
			[0., 0., 80., 56.],
			[0., 0., 80., 56.],
			[4., 16., 72., 24.],
			[16., 0., 24., 24.],
			[52., 2., 0., 20.]
		]
	);
	assert_eq!(
		frames(
			&shown(|| ExtendedFloatingActionButton::small("e", "E").icon(add())),
			0.
		)[..2],
		[[0., 0., 64., 56.], [0., 0., 64., 56.]]
	);
}

#[test]
fn the_box_and_the_container_of_an_extended_fab_in_a_narrower_parent_are_its_least_width_wide_or_as_wide_as_it_is_tall_collapsed()
 {
	let sizes: [(Make, f32, f32); 4] = [
		(ExtendedFloatingActionButton::new, 80., 56.),
		(ExtendedFloatingActionButton::small, 56., 56.),
		(ExtendedFloatingActionButton::medium, 80., 80.),
		(ExtendedFloatingActionButton::large, 96., 96.),
	];
	for (fab, least, collapsed) in sizes {
		for (expanded, least) in [(true, least), (false, collapsed)] {
			let frames = frames(
				&shown(move || {
					div()
						.w(px(40.))
						.child(fab("e".into(), "E".into()).icon(add()).expanded(expanded))
				}),
				0.,
			);
			assert_eq!(
				[frames[1][2], frames[2][2]],
				[least, least],
				"in a parent 40 dp wide, expanded {expanded}"
			);
		}
	}
}

#[test]
fn an_extended_fab_with_no_icon_is_its_text_padded_alike_at_its_sides_and_never_collapses() {
	let bytes = shown(|| ExtendedFloatingActionButton::new("e", "E"));
	let nodes = support::props(&bytes);
	let row = nodes
		.values()
		.find(|props| props.iter().any(|prop| matches!(prop, Prop::ColumnGap(_))))
		.expect("a node lays out the text in a row");
	for prop in [
		Prop::PaddingLeft(DefiniteLength::Dp(20.)),
		Prop::PaddingRight(DefiniteLength::Dp(20.)),
	] {
		assert!(row.contains(&prop), "{prop:?} in {row:?}");
	}
	let collapsed = shown(|| ExtendedFloatingActionButton::new("e", "E").expanded(false));
	assert_eq!(frames(&collapsed, TEXT), frames(&bytes, TEXT));
}

#[test]
fn an_extended_fab_s_text_takes_the_room_its_parent_leaves_it() {
	// The box, the container, its row, the icon and the text's room, with a text 80 dp wide in a
	// parent 100 dp wide, where the text's room is 28 dp wide.
	let in_column = shown(|| {
		div()
			.w(px(100.))
			.child(ExtendedFloatingActionButton::new("e", "E").icon(add()))
	});
	let wrapped = [
		[0., 0., 100., 56.],
		[0., 0., 100., 56.],
		[0., 16., 100., 24.],
		[16., 0., 24., 24.],
		[52., 2., 28., 20.],
	];
	assert_eq!(frames(&in_column, 80.)[1..6], wrapped);
	let in_row = shown(|| {
		div()
			.flex()
			.w(px(100.))
			.child(ExtendedFloatingActionButton::new("e", "E").icon(add()))
	});
	assert_eq!(frames(&in_row, 80.)[1..6], wrapped);
}

#[test]
fn a_click_on_an_extended_fab_runs_its_handler() {
	let clicks = Rc::new(Cell::new(0));
	let mut app = TestApp::with_assets(Icons);
	let counted = Rc::clone(&clicks);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		ExtendedFloatingActionButton::small("edit", "Edit")
			.icon(add())
			.on_click(move |_, _, _| counted.set(counted.get() + 1))
			.into_any_element()
	});
	let bytes = support::batch(&mut app);
	let (fab, _) = container(&support::props(&bytes));
	app.click(fab);
	assert_eq!(clicks.get(), 1);
}

type Animation = (ValueId, u32, f32, Timing);

struct Toggled {
	app: TestApp,
	batches: Vec<Vec<u8>>,
	expanded: Rc<Cell<bool>>,
}

impl Toggled {
	fn new(make: Make, expanded: bool) -> Self {
		let mut app = TestApp::with_assets(Icons);
		let shared = Rc::new(Cell::new(expanded));
		support::open(&mut app, {
			let expanded = Rc::clone(&shared);
			move || {
				make("e".into(), "E".into())
					.icon(add())
					.expanded(expanded.get())
					.into_any_element()
			}
		});
		let batches = app.take_batches();
		Self {
			app,
			batches,
			expanded: shared,
		}
	}

	fn laid_out(make: Make, expanded: bool) -> Self {
		let mut toggled = Self::new(make, expanded);
		toggled.report();
		toggled
	}

	fn report(&mut self) -> Vec<Animation> {
		let (_, text) = self.nodes();
		let frame = bounds(point(px(0.), px(0.)), size(px(TEXT), px(20.)));
		self.app.laid_out(text, frame);
		self.take()
	}

	fn set_expanded(&mut self, expanded: bool) -> Vec<Animation> {
		self.expanded.set(expanded);
		self.app.update(App::refresh_windows);
		self.take()
	}

	fn settle(&mut self, (value, token, target, _): Animation) {
		self.app
			.value_settled(value, token, Settled::Completed(target));
		self.take();
	}

	fn take(&mut self) -> Vec<Animation> {
		let batches = self.app.take_batches();
		let started = batches.iter().flat_map(|bytes| animations(bytes)).collect();
		self.batches.extend(batches);
		started
	}

	fn nodes(&self) -> (NodeId, NodeId) {
		let nodes = support::props(&self.batches[0]);
		let row = nodes
			.iter()
			.find(|(_, props)| props.iter().any(|prop| matches!(prop, Prop::ColumnGap(_))))
			.map(|(node, _)| *node)
			.expect("a node lays out the icon and the text in a row");
		let text = nodes
			.iter()
			.find(|(_, props)| props.contains(&Prop::ReportsLayout(true)))
			.map(|(node, _)| *node)
			.expect("the text tells the app its frame");
		(row, text)
	}

	fn bound(&self) -> HashMap<(NodeId, PropId), (ValueId, Stops<'_>)> {
		let mut bound = HashMap::new();
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				let Op::SetProps { node, props } = op else {
					continue;
				};
				for change in props {
					match change {
						PropChange::Bind(binding) => {
							let Mapping::Stops(stops) = binding.mapping else {
								panic!("an extended FAB binds props to stops: {binding:?}");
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

	fn frames(&self, at: f32) -> Vec<[f32; 4]> {
		let batches: Vec<&[u8]> = self.batches.iter().map(Vec::as_slice).collect();
		let shown = self
			.bound()
			.into_iter()
			.map(|((node, _), (_, stops))| (node, shown_at(&stops, at)));
		support::frames_shown(&batches, TEXT, shown)[..5].to_vec()
	}
}

type Frames = [[f32; 4]; 5];

const COLLAPSED: [(Make, Frames); 4] = [
	(ExtendedFloatingActionButton::new, [
		[0., 0., 56., 56.],
		[0., 0., 56., 56.],
		[0., 16., 56., 24.],
		[16., 0., 24., 24.],
		[52., 2., 50., 20.],
	]),
	(ExtendedFloatingActionButton::small, [
		[0., 0., 56., 56.],
		[0., 0., 56., 56.],
		[0., 16., 56., 24.],
		[16., 0., 24., 24.],
		[48., 2., 50., 20.],
	]),
	(ExtendedFloatingActionButton::medium, [
		[0., 0., 80., 80.],
		[0., 0., 80., 80.],
		[0., 26., 80., 28.],
		[26., 0., 28., 28.],
		[66., 4., 50., 20.],
	]),
	(ExtendedFloatingActionButton::large, [
		[0., 0., 96., 96.],
		[0., 0., 96., 96.],
		[0., 30., 96., 36.],
		[28., 0., 36., 36.],
		[80., 8., 50., 20.],
	]),
];

const EXPANDED: [Frames; 4] = [
	[
		[0., 0., 122., 56.],
		[0., 0., 122., 56.],
		[0., 16., 122., 24.],
		[16., 0., 24., 24.],
		[52., 2., 50., 20.],
	],
	[
		[0., 0., 114., 56.],
		[0., 0., 114., 56.],
		[0., 16., 114., 24.],
		[16., 0., 24., 24.],
		[48., 2., 50., 20.],
	],
	[
		[0., 0., 142., 80.],
		[0., 0., 142., 80.],
		[0., 26., 142., 28.],
		[26., 0., 28., 28.],
		[66., 4., 50., 20.],
	],
	[
		[0., 0., 158., 96.],
		[0., 0., 158., 96.],
		[0., 30., 158., 36.],
		[28., 0., 36., 36.],
		[80., 8., 50., 20.],
	],
];

#[test]
fn a_collapsed_extended_fab_is_its_icon_in_a_container_as_wide_as_it_is_tall_cut_at_its_end() {
	for (make, collapsed) in COLLAPSED {
		let bytes = shown(move || make("e".into(), "E".into()).icon(add()).expanded(false));
		assert_eq!(frames(&bytes, TEXT)[..5], collapsed);
		let nodes = support::props(&bytes);
		let (_, props) = container(&nodes);
		assert!(
			props.contains(&Prop::OverflowX(Overflow::Hidden)),
			"the container cuts the text: {props:?}"
		);
		let measured = nodes
			.values()
			.find(|props| props.contains(&Prop::ReportsLayout(true)))
			.expect("the text tells the app its frame");
		assert!(measured.contains(&Prop::Hidden(true)), "{measured:?}");
		let text = nodes
			.values()
			.find(|props| props.iter().any(|prop| matches!(prop, Prop::Text(_))))
			.expect("a node shows the text");
		assert!(
			text.contains(&Prop::TextWrap(false)),
			"the text is on one line: {text:?}"
		);
	}
}

#[test]
fn an_extended_fab_s_container_tells_accessibility_services_its_text_expanded_or_not() {
	for expanded in [true, false] {
		let bytes = shown(move || {
			ExtendedFloatingActionButton::new("e", "Edit")
				.icon(add())
				.expanded(expanded)
		});
		let nodes = support::props(&bytes);
		let (_, props) = container(&nodes);
		assert!(
			props.contains(&Prop::AccessibilityLabel("Edit")),
			"{props:?}"
		);
		let text = nodes
			.values()
			.find(|props| props.contains(&Prop::ReportsLayout(true)))
			.expect("the text tells the app its frame");
		assert!(
			text.contains(&Prop::AccessibilityHidden(true)),
			"services do not read the text again: {text:?}"
		);
	}
}

#[test]
fn a_baseline_extended_fab_collapses_and_expands_with_upstream_s_timings_laid_out_at_each_end_as_at_rest()
 {
	let mut toggled = Toggled::laid_out(ExtendedFloatingActionButton::new, true);
	let (row, text) = toggled.nodes();
	assert_eq!(toggled.frames(1.), EXPANDED[0]);

	let collapse = toggled.set_expanded(false);
	let [
		(width, _, 0., DEFAULT_SPATIAL),
		(alpha, _, 0., FAST_EFFECTS),
	] = collapse[..]
	else {
		panic!(
			"the width shrinks with default spatial and the text fades out with fast effects: {collapse:?}"
		);
	};
	let bound = toggled.bound();
	assert_eq!(
		bound[&(row, PropId::Width)],
		(width, vec![
			(-1., Prop::Width(Length::Dp(-10.))),
			(2., Prop::Width(Length::Dp(188.)))
		]),
		"the width goes from 56 to 122 dp as the value goes from 0 to 1, and on past either"
	);
	assert_eq!(
		bound[&(text, PropId::Opacity)],
		(alpha, vec![
			(0., Prop::Opacity(0.)),
			(1., Prop::Opacity(1.))
		])
	);
	assert_eq!(bound.len(), 2);
	assert_eq!(toggled.frames(1.), EXPANDED[0]);
	assert_eq!(toggled.frames(0.), COLLAPSED[0].1);
	assert!(
		toggled.frames(-0.0625)[1][2] < 56.,
		"a spring that carries the value past 0 narrows the container past its collapsed width"
	);
	assert_eq!(
		toggled.frames(-0.25)[1][2],
		48.,
		"but no narrower than the 48 dp of its box"
	);
	for animation in collapse {
		toggled.settle(animation);
	}
	assert!(toggled.bound().is_empty(), "nothing is bound at rest");
	assert_eq!(toggled.frames(0.), COLLAPSED[0].1);

	let expand = toggled.set_expanded(true);
	assert_eq!(expand, [
		(width, 2, 1., FAST_SPATIAL),
		(alpha, 2, 1., DEFAULT_EFFECTS)
	]);
	assert_eq!(toggled.frames(0.), COLLAPSED[0].1);
	assert_eq!(toggled.frames(1.), EXPANDED[0]);
	for animation in expand {
		toggled.settle(animation);
	}
	assert!(toggled.bound().is_empty());
	assert_eq!(toggled.frames(1.), EXPANDED[0]);
}

#[test]
fn a_small_medium_or_large_extended_fab_moves_with_fast_spatial_and_fast_effects_both_ways() {
	for ((make, collapsed), expanded) in COLLAPSED.into_iter().zip(EXPANDED).skip(1) {
		let mut toggled = Toggled::laid_out(make, false);
		let expand = toggled.set_expanded(true);
		let [(width, _, 1., FAST_SPATIAL), (alpha, _, 1., FAST_EFFECTS)] = expand[..] else {
			panic!("{expand:?}");
		};
		assert_eq!(toggled.frames(0.), collapsed);
		assert_eq!(toggled.frames(1.), expanded);
		assert_eq!(toggled.set_expanded(false), [
			(width, 2, 0., FAST_SPATIAL),
			(alpha, 2, 0., FAST_EFFECTS)
		]);
	}
}

#[test]
fn an_extended_fab_moved_back_before_it_gets_there_rests_only_once_both_values_of_its_last_move_do()
{
	let mut toggled = Toggled::laid_out(ExtendedFloatingActionButton::new, true);
	let collapse = toggled.set_expanded(false);
	let expand = toggled.set_expanded(true);
	// The collapse got to its end on the host before the host had the command to expand.
	for animation in collapse {
		toggled.settle(animation);
	}
	assert_eq!(toggled.bound().len(), 2, "the FAB still moves");
	toggled.settle(expand[0]);
	assert_eq!(
		toggled.bound().len(),
		2,
		"the FAB moves until its text is shown too"
	);
	toggled.settle(expand[1]);
	assert!(toggled.bound().is_empty());
	assert_eq!(toggled.frames(1.), EXPANDED[0]);
}

#[test]
fn an_extended_fab_goes_where_it_is_going_at_once_while_the_host_has_not_laid_out_its_text() {
	let mut toggled = Toggled::new(ExtendedFloatingActionButton::new, true);
	assert_eq!(toggled.set_expanded(false), []);
	assert!(toggled.bound().is_empty());
	assert_eq!(toggled.frames(0.), COLLAPSED[0].1);
	assert_eq!(
		toggled.report(),
		[],
		"the FAB does not move once the host lays out its text"
	);
	assert!(toggled.bound().is_empty());
	assert_eq!(toggled.frames(0.), COLLAPSED[0].1);
}

#[test]
fn an_extended_fab_in_a_wider_box_moves_its_row_in_the_middle_of_its_container() {
	fn wide(id: ElementId, text: SharedString) -> ExtendedFloatingActionButton {
		ExtendedFloatingActionButton::new(id, text).w(px(200.))
	}
	// The box, the container, its row, the icon and the text's room, with the row 122 dp wide
	// expanded and 56 dp wide collapsed.
	let expanded = [
		[0., 0., 200., 56.],
		[0., 0., 200., 56.],
		[39., 16., 122., 24.],
		[16., 0., 24., 24.],
		[52., 2., 50., 20.],
	];
	let collapsed = [
		[0., 0., 200., 56.],
		[0., 0., 200., 56.],
		[72., 16., 56., 24.],
		[16., 0., 24., 24.],
		[52., 2., 50., 20.],
	];
	let mut toggled = Toggled::laid_out(wide, true);
	assert_eq!(toggled.frames(1.), expanded);
	let collapse = toggled.set_expanded(false);
	assert_eq!(toggled.frames(1.), expanded);
	assert_eq!(toggled.frames(0.), collapsed);
	for animation in collapse {
		toggled.settle(animation);
	}
	assert_eq!(toggled.frames(0.), collapsed);
}
