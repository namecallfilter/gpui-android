//! A docked toolbar spreads its icon buttons across a row 64 dp tall, or spaces them 32 dp apart in
//! its middle, and collapses its height by the value it exits by. A floating toolbar shows its
//! icon buttons 8 dp in from its edges, at least 64 dp thick, and takes the touches on it. Its
//! leading and trailing items grow in and shrink out along its axis with the theme's
//! `fast_spatial` as it expands and collapses, and are hidden while it is collapsed. With a FAB,
//! its row narrows to nothing toward the FAB as it collapses, and the FAB grows from 56 dp to 80.
//! Either toolbar gives its standard icon buttons its content color, and a floating toolbar moves
//! one dp out of the window for each that its exit value moves. While touch exploration is on, a
//! floating toolbar is expanded whatever the app says, and neither toolbar follows its exit value.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{
	AccessibleElement, DrivenValue, Environment, NodeId, Role, Settled, Sides, TestApp,
};
use gpui::prelude::*;
use gpui::{AnyElement, App, Axis, Edges, Entity, bounds, div, point, px, size, svg};
use gpui_android_components::{
	BarAction, ColorScheme, FlexibleBottomAppBar, FloatingActionButton, FloatingToolbar,
	FloatingToolbarExitDirection, IconButton, IconButtonColors,
};
use gpui_android_wire::{
	AlignContent, Batch, DefiniteLength, Length, Prop, PropId, Rgba, Timing, ValueId,
};

use crate::support::{self, Icons, Stops, animations, shown_at, spring};

const SURFACE_CONTAINER: Rgba = Rgba(0xf3ed_f7ff);
const ON_SURFACE: Rgba = Rgba(0x1d1b_20ff);
const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const ON_PRIMARY: Rgba = Rgba(0xffff_ffff);
const PRIMARY_CONTAINER: Rgba = Rgba(0xeadd_ffff);
const ON_PRIMARY_CONTAINER: Rgba = Rgba(0x2100_5dff);
const TERTIARY_CONTAINER: Rgba = Rgba(0xffd8_e4ff);

const FAST_SPATIAL: Timing = spring(800., 0.6);

type Animation = (ValueId, u32, f32, Timing);

fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || {
		div().flex().w(px(400.)).child(build()).into_any_element()
	});
	support::batch(&mut app)
}

fn icon(label: &'static str) -> IconButton {
	IconButton::standard(label, label, svg().path("add.svg"))
}

fn fab() -> FloatingActionButton {
	FloatingActionButton::large("fab", "Compose", svg().path("add.svg"))
}

fn buttons(bytes: &[u8]) -> Vec<NodeId> {
	let mut buttons: Vec<NodeId> = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::AccessibilityRole(Some(Role::Button))))
		.map(|(node, _)| node)
		.collect();
	buttons.sort_unstable();
	buttons
}

fn parent(bytes: &[u8], node: NodeId) -> NodeId {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	support::children(batch.ops())
		.into_iter()
		.find(|(_, children)| children.contains(&node))
		.map(|(parent, _)| parent)
		.expect("the node is in another")
}

fn boxes(bytes: &[u8]) -> Vec<NodeId> {
	buttons(bytes)
		.into_iter()
		.map(|button| parent(bytes, button))
		.collect()
}

fn with_prop(bytes: &[u8], prop: &Prop<'_>) -> NodeId {
	let nodes: Vec<NodeId> = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(prop))
		.map(|(node, _)| node)
		.collect();
	assert_eq!(nodes.len(), 1, "one node has {prop:?}");
	nodes[0]
}

fn icon_colors(bytes: &[u8]) -> Vec<Rgba> {
	let props = support::props(bytes);
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let children = support::children(batch.ops());
	let color = |node: &NodeId| {
		props.get(node)?.iter().find_map(|prop| match prop {
			Prop::TextColor(color) => Some(*color),
			_ => None,
		})
	};
	buttons(bytes)
		.into_iter()
		.map(|button| {
			let mut nodes = vec![button];
			while let Some(node) = nodes.pop() {
				if node != button
					&& let Some(color) = color(&node)
				{
					return color;
				}
				nodes.extend(children.get(&node).into_iter().flatten().rev());
			}
			panic!("a button has an icon with a color")
		})
		.collect()
}

#[test]
fn a_docked_toolbar_spreads_its_items_across_a_row_64_dp_tall_16_dp_in_from_its_ends() {
	let bytes = shown(|| FlexibleBottomAppBar::new().items([icon("A"), icon("B"), icon("C")]));
	let frames = support::node_frames(&[&bytes], 0., []);
	let lefts: Vec<f32> = boxes(&bytes)
		.iter()
		.map(|button| frames[button][0])
		.collect();
	assert_eq!(lefts, [16., 176., 336.]);
	let bar = with_prop(&bytes, &Prop::Background(SURFACE_CONTAINER));
	assert_eq!(frames[&bar], [0., 0., 400., 64.]);
}

#[test]
fn a_docked_toolbar_with_fixed_spacing_puts_its_items_32_dp_apart_in_its_middle() {
	let bytes = shown(|| {
		FlexibleBottomAppBar::new()
			.fixed_spacing()
			.items([icon("A"), icon("B"), icon("C")])
	});
	let frames = support::node_frames(&[&bytes], 0., []);
	let lefts: Vec<f32> = boxes(&bytes)
		.iter()
		.map(|button| frames[button][0])
		.collect();
	assert_eq!(lefts, [96., 176., 256.]);
}

#[test]
fn a_toolbar_gives_its_standard_icon_buttons_its_content_color_and_its_filled_ones_theirs() {
	let items = || {
		[
			icon("A"),
			IconButton::filled("B", "B", svg().path("add.svg")),
		]
	};
	let standard = shown(move || FlexibleBottomAppBar::new().items(items()));
	assert_eq!(icon_colors(&standard), [ON_SURFACE, ON_PRIMARY]);
	let vibrant = shown(move || FlexibleBottomAppBar::new().vibrant().items(items()));
	with_prop(&vibrant, &Prop::Background(PRIMARY_CONTAINER));
	with_prop(&vibrant, &Prop::Background(PRIMARY));
	assert_eq!(icon_colors(&vibrant), [ON_PRIMARY_CONTAINER, ON_PRIMARY]);
	let floating = shown(move || {
		FloatingToolbar::horizontal("toolbar")
			.vibrant()
			.items(items())
	});
	with_prop(&floating, &Prop::Background(PRIMARY_CONTAINER));
	assert_eq!(icon_colors(&floating), [ON_PRIMARY_CONTAINER, ON_PRIMARY]);
}

#[test]
fn a_docked_toolbar_collapses_by_its_exit_value_down_to_no_height_with_the_safe_area_under_it() {
	for (sides, height) in [
		(Sides::RIGHT | Sides::BOTTOM | Sides::LEFT, 88.),
		(Sides::LEFT, 64.),
	] {
		let mut app = TestApp::with_assets(Icons);
		let value = app.update(|cx| cx.new(|cx| DrivenValue::free(0., cx)));
		support::open(&mut app, move || {
			FlexibleBottomAppBar::new()
				.exit_always(&value)
				.item(icon("A"))
				.safe_area_sides(sides)
				.into_any_element()
		});
		app.environment_changed({
			let mut environment = Environment::default();
			environment.safe_area = Edges {
				bottom: px(24.),
				..Edges::default()
			};
			environment
		});
		let batches = app.take_batches();
		let bound = support::bound(&batches);
		let heights: Vec<&Stops<'_>> = bound
			.iter()
			.filter(|((_, prop), _)| *prop == PropId::Height)
			.map(|(_, (_, stops))| stops)
			.collect();
		assert_eq!(
			heights,
			[&vec![
				(0., Prop::Height(Length::Dp(height))),
				(height, Prop::Height(Length::Dp(0.))),
			]],
			"the safe area under the bar counts only where it pads the bar: {sides:?}"
		);
	}
}

fn exits_while_exploring(
	prop: PropId, make: impl Fn(&Entity<DrivenValue>) -> AnyElement + 'static,
) -> [bool; 3] {
	let mut app = TestApp::with_assets(Icons);
	let value = app.update(|cx| cx.new(|cx| DrivenValue::free(0., cx)));
	support::open(&mut app, move || make(&value));
	let mut batches = app.take_batches();
	[false, true, false].map(|on| {
		app.environment_changed({
			let mut environment = Environment::default();
			environment.touch_exploration_enabled = on;
			environment
		});
		batches.extend(app.take_batches());
		support::bound(&batches)
			.into_keys()
			.any(|(_, bound)| bound == prop)
	})
}

#[test]
fn a_docked_toolbar_stays_all_the_way_in_while_touch_exploration_is_on() {
	let bound = exits_while_exploring(PropId::Height, |value| {
		FlexibleBottomAppBar::new()
			.exit_always(value)
			.item(icon("A"))
			.into_any_element()
	});
	assert_eq!(bound, [true, false, true]);
}

#[test]
fn a_floating_toolbar_is_its_items_8_dp_in_from_its_edges_and_takes_the_touches_on_it() {
	let items = || [icon("A"), icon("B"), icon("C")];
	let bytes = shown(move || FloatingToolbar::horizontal("toolbar").items(items()));
	let toolbar = with_prop(&bytes, &Prop::Occlude(true));
	let frames = support::node_frames(&[&bytes], 0., []);
	assert_eq!(frames[&toolbar], [0., 0., 160., 64.]);
	with_prop(&bytes, &Prop::Background(SURFACE_CONTAINER));
	let bytes = shown(move || FloatingToolbar::vertical("toolbar").items(items()));
	let toolbar = with_prop(&bytes, &Prop::Occlude(true));
	let frames = support::node_frames(&[&bytes], 0., []);
	assert_eq!(frames[&toolbar], [0., 0., 64., 160.]);
}

#[test]
fn a_floating_toolbar_moves_a_dp_out_of_the_window_toward_its_exit_for_each_its_value_moves() {
	for (direction, prop, sign) in [
		(FloatingToolbarExitDirection::Bottom, PropId::TranslateY, 1.),
		(FloatingToolbarExitDirection::Top, PropId::TranslateY, -1.),
		(FloatingToolbarExitDirection::Start, PropId::TranslateX, -1.),
		(FloatingToolbarExitDirection::End, PropId::TranslateX, 1.),
	] {
		for with_fab in [false, true] {
			let mut app = TestApp::with_assets(Icons);
			let value = app.update(|cx| cx.new(|cx| DrivenValue::free(0., cx)));
			support::open(&mut app, move || {
				let toolbar = FloatingToolbar::horizontal("toolbar")
					.exit_always(&value, direction)
					.item(icon("A"));
				let toolbar = if with_fab {
					toolbar.fab(fab())
				} else {
					toolbar
				};
				toolbar.into_any_element()
			});
			let batches = app.take_batches();
			let bound = support::bound(&batches);
			let moves: Vec<&Stops<'_>> = bound
				.iter()
				.filter(|((_, bound), _)| *bound == prop)
				.map(|(_, (_, stops))| stops)
				.collect();
			let translate = |dp: f32| match prop {
				PropId::TranslateY => Prop::TranslateY(DefiniteLength::Dp(dp)),
				_ => Prop::TranslateX(DefiniteLength::Dp(dp)),
			};
			let [stops] = moves[..] else {
				panic!("one prop moves the toolbar {direction:?}, with a FAB: {with_fab}");
			};
			for at in [0., 37., 5000.] {
				assert_eq!(
					shown_at(stops, at),
					translate(sign * at),
					"{direction:?} at {at}, with a FAB: {with_fab}"
				);
			}
		}
	}
}

#[test]
fn a_floating_toolbar_stays_where_it_is_laid_out_while_touch_exploration_is_on() {
	for with_fab in [false, true] {
		let bound = exits_while_exploring(PropId::TranslateY, move |value| {
			let toolbar = FloatingToolbar::horizontal("toolbar")
				.exit_always(value, FloatingToolbarExitDirection::Bottom)
				.item(icon("A"));
			let toolbar = if with_fab {
				toolbar.fab(fab())
			} else {
				toolbar
			};
			toolbar.into_any_element()
		});
		assert_eq!(bound, [true, false, true], "with a FAB: {with_fab}");
	}
}

struct Toggled {
	app: TestApp,
	batches: Vec<Vec<u8>>,
	expanded: Rc<Cell<bool>>,
}

type Make = fn(bool) -> FloatingToolbar;

impl Toggled {
	fn new<E: IntoElement>(make: impl Fn(bool) -> E + 'static, expanded: bool) -> Self {
		let mut app = TestApp::with_assets(Icons);
		let shared = Rc::new(Cell::new(expanded));
		support::open(&mut app, {
			let expanded = Rc::clone(&shared);
			move || make(expanded.get()).into_any_element()
		});
		let batches = app.take_batches();
		let mut toggled = Self {
			app,
			batches,
			expanded: shared,
		};
		toggled.report(0.);
		toggled
	}

	fn report(&mut self, at: f32) {
		let frames = self.frames(at);
		for node in self.reporting() {
			let [x, y, width, height] = frames[&node];
			let frame = bounds(point(px(x), px(y)), size(px(width), px(height)));
			self.app.laid_out(node, frame);
		}
		self.take();
	}

	fn holders(&self) -> Vec<NodeId> {
		self.reporting()
			.into_iter()
			.map(|node| parent(&self.batches[0], node))
			.collect()
	}

	fn reporting(&self) -> Vec<NodeId> {
		let mut nodes: Vec<NodeId> = support::props(&self.batches[0])
			.into_iter()
			.filter(|(_, props)| props.contains(&Prop::ReportsLayout(true)))
			.map(|(node, _)| node)
			.collect();
		nodes.sort_unstable();
		nodes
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

	fn bound(&self) -> HashMap<(NodeId, PropId), (ValueId, Stops<'_>)> {
		support::bound(&self.batches)
	}

	fn frames(&self, at: f32) -> HashMap<NodeId, [f32; 4]> {
		let batches: Vec<&[u8]> = self.batches.iter().map(Vec::as_slice).collect();
		let shown = self
			.bound()
			.into_iter()
			.map(|((node, _), (_, stops))| (node, shown_at(&stops, at)));
		support::node_frames(&batches, 0., shown)
	}

	fn last(&self, node: NodeId, prop: PropId) -> Option<Prop<'_>> {
		self.batches.iter().rev().find_map(|bytes| {
			support::props(bytes)
				.remove(&node)?
				.into_iter()
				.find(|set| set.id() == prop)
		})
	}
}

fn with_ends(expanded: bool) -> FloatingToolbar {
	FloatingToolbar::horizontal("toolbar")
		.expanded(expanded)
		.leading_items([icon("Leading")])
		.item(icon("Main"))
		.trailing_items([icon("Trailing")])
}

#[test]
fn a_collapsed_floating_toolbar_hides_its_leading_and_trailing_items_in_no_room() {
	let toggled = Toggled::new(with_ends, false);
	let toolbar = with_prop(&toggled.batches[0], &Prop::Occlude(true));
	let frames = toggled.frames(0.);
	assert_eq!(frames[&toolbar], [0., 0., 64., 64.]);
	let [leading, trailing] = toggled.reporting()[..] else {
		panic!("the leading and trailing items tell the app their frame");
	};
	assert_eq!(
		toggled.last(leading, PropId::Hidden),
		Some(Prop::Hidden(true))
	);
	assert_eq!(
		toggled.last(trailing, PropId::Hidden),
		Some(Prop::Hidden(true))
	);
}

#[test]
fn a_floating_toolbar_grows_its_leading_and_trailing_items_in_with_fast_spatial_and_shrinks_them_out()
 {
	let mut toggled = Toggled::new(with_ends, false);
	let animations = toggled.set_expanded(true);
	let [expand] = animations[..] else {
		panic!("one value moves the toolbar: {animations:?}");
	};
	assert_eq!((expand.2, expand.3), (1., FAST_SPATIAL));
	let toolbar = with_prop(&toggled.batches[0], &Prop::Occlude(true));
	let widths: Vec<[f32; 4]> = [0., 0.5, 1.]
		.into_iter()
		.map(|at| toggled.frames(at)[&toolbar])
		.collect();
	assert_eq!(widths, [[0., 0., 64., 64.], [0., 0., 112., 64.], [
		0., 0., 160., 64.
	]]);
	toggled.settle(expand);
	assert!(
		toggled.bound().is_empty(),
		"an expanded toolbar rests unbound"
	);
	assert_eq!(toggled.frames(0.)[&toolbar], [0., 0., 160., 64.]);
	let animations = toggled.set_expanded(false);
	let [collapse] = animations[..] else {
		panic!("one value moves the toolbar: {animations:?}");
	};
	assert_eq!((collapse.2, collapse.3), (0., FAST_SPATIAL));
	assert_eq!(toggled.frames(0.5)[&toolbar], [0., 0., 112., 64.]);
}

fn with_leading_once(leading: &Rc<Cell<bool>>) -> impl Fn(bool) -> FloatingToolbar + 'static {
	let leading = Rc::clone(leading);
	move |expanded| {
		let toolbar = FloatingToolbar::horizontal("toolbar")
			.expanded(expanded)
			.item(icon("Main"))
			.trailing_items([icon("Trailing")]);
		if leading.get() {
			toolbar.leading_items([icon("Leading")])
		} else {
			toolbar
		}
	}
}

#[test]
fn a_floating_toolbar_that_jumps_in_the_middle_of_a_move_rests_where_it_jumps_to() {
	let leading = Rc::new(Cell::new(false));
	let mut toggled = Toggled::new(with_leading_once(&leading), false);
	let [_] = toggled.set_expanded(true)[..] else {
		panic!("one value expands the toolbar");
	};
	assert!(
		!toggled.bound().is_empty(),
		"the trailing part grows with the value"
	);
	// A leading item that the host has yet to lay out has the toolbar go where it is going at once.
	leading.set(true);
	let animations = toggled.set_expanded(false);
	assert!(animations.is_empty(), "no value moves: {animations:?}");
	assert!(
		toggled.bound().is_empty(),
		"the toolbar rests collapsed, unbound"
	);
}

#[test]
fn a_floating_toolbar_that_jumps_to_where_it_is_moving_rests_there() {
	let leading = Rc::new(Cell::new(false));
	let mut toggled = Toggled::new(with_leading_once(&leading), false);
	let [_] = toggled.set_expanded(true)[..] else {
		panic!("one value expands the toolbar");
	};
	// A leading item that the host has yet to lay out has the toolbar go where it is going at once.
	leading.set(true);
	let animations = toggled.set_expanded(true);
	assert!(animations.is_empty(), "no value moves: {animations:?}");
	assert!(
		toggled.bound().is_empty(),
		"the toolbar rests expanded, unbound"
	);
}

#[test]
fn a_floating_toolbar_that_the_app_collapses_is_expanded_while_touch_exploration_is_on() {
	let explore = |toggled: &mut Toggled, on: bool| {
		toggled.app.environment_changed({
			let mut environment = Environment::default();
			environment.touch_exploration_enabled = on;
			environment
		});
		toggled.take()
	};
	let mut toggled = Toggled::new(with_ends, false);
	let toolbar = with_prop(&toggled.batches[0], &Prop::Occlude(true));
	let animations = explore(&mut toggled, true);
	let [expand] = animations[..] else {
		panic!("one value expands the toolbar: {animations:?}");
	};
	assert_eq!((expand.2, expand.3), (1., FAST_SPATIAL));
	toggled.settle(expand);
	assert_eq!(toggled.frames(0.)[&toolbar], [0., 0., 160., 64.]);
	for expanded in [true, false] {
		let animations = toggled.set_expanded(expanded);
		assert!(
			animations.is_empty(),
			"the toolbar stays expanded where the app says {expanded}: {animations:?}"
		);
	}
	let animations = explore(&mut toggled, false);
	let [collapse] = animations[..] else {
		panic!("one value collapses the toolbar as the app says: {animations:?}");
	};
	assert_eq!(collapse.2, 0.);
}

fn with_ends_vertical(expanded: bool) -> FloatingToolbar {
	FloatingToolbar::vertical("toolbar")
		.expanded(expanded)
		.leading_items([icon("Leading")])
		.item(icon("Main"))
		.trailing_items([icon("Trailing")])
}

#[test]
fn a_floating_toolbar_s_moving_parts_keep_their_items_at_the_side_upstream_moves_them_from() {
	let side = |side| Some(Prop::JustifyContent(Some(side)));
	for (make, expanding, collapsing) in [
		(
			with_ends as Make,
			[AlignContent::Start, AlignContent::End],
			[AlignContent::End, AlignContent::Start],
		),
		(
			with_ends_vertical,
			[AlignContent::End, AlignContent::Start],
			[AlignContent::End, AlignContent::Start],
		),
	] {
		let mut toggled = Toggled::new(make, false);
		let parts = toggled.holders();
		for (expanded, want) in [(true, expanding), (false, collapsing)] {
			let [moving] = toggled.set_expanded(expanded)[..] else {
				panic!("one value moves the toolbar");
			};
			let sides: Vec<_> = parts
				.iter()
				.map(|part| toggled.last(*part, PropId::JustifyContent))
				.collect();
			assert_eq!(sides, want.map(side), "expanding: {expanded}");
			toggled.settle(moving);
		}
	}
}

fn with_fab(expanded: bool) -> FloatingToolbar {
	FloatingToolbar::horizontal("toolbar")
		.expanded(expanded)
		.items([icon("A"), icon("B")])
		.fab(fab())
}

#[test]
fn an_expanded_floating_toolbar_with_a_fab_has_its_row_beside_its_fab_56_dp_square() {
	let toggled = Toggled::new(with_fab, true);
	let bytes = &toggled.batches[0];
	let toolbar = with_prop(bytes, &Prop::Occlude(true));
	let fab = with_prop(bytes, &Prop::Background(PRIMARY_CONTAINER));
	let frames = toggled.frames(1.);
	// The row is 2 items, 48 dp each, and 8 dp at each end: 112 dp. The gap and the FAB take 64.
	assert_eq!(frames[&toolbar], [0., 8., 112., 64.]);
	assert_eq!(frames[&fab], [0., 12., 56., 56.]);
	assert_eq!(
		toggled.last(toolbar, PropId::Elevation),
		Some(Prop::Elevation(1.))
	);
	assert_eq!(
		toggled.last(fab, PropId::Elevation),
		Some(Prop::Elevation(3.))
	);
}

#[test]
fn a_collapsed_floating_toolbar_with_a_fab_hides_its_row_and_shows_its_fab_80_dp_square() {
	let toggled = Toggled::new(with_fab, false);
	let bytes = &toggled.batches[0];
	let toolbar = with_prop(bytes, &Prop::Occlude(true));
	let fab = with_prop(bytes, &Prop::Background(PRIMARY_CONTAINER));
	let [row] = toggled.reporting()[..] else {
		panic!("the row tells the app its frame");
	};
	assert_eq!(toggled.last(row, PropId::Hidden), Some(Prop::Hidden(true)));
	let frames = toggled.frames(0.);
	assert_eq!(frames[&toolbar][2], 0.);
	assert_eq!(frames[&fab], [0., 0., 80., 80.]);
	let holder = parent(bytes, toolbar);
	assert_eq!(
		frames[&holder],
		[0., 0., 176., 80.],
		"the box keeps the room of the row, the gap and the expanded FAB"
	);
	assert_eq!(
		toggled.last(toolbar, PropId::Elevation),
		None,
		"the toolbar is not raised"
	);
}

#[test]
fn a_floating_toolbar_with_a_fab_narrows_its_row_toward_the_fab_as_the_fab_grows() {
	let mut toggled = Toggled::new(with_fab, true);
	toggled.set_expanded(false);
	let bytes = &toggled.batches[0];
	let toolbar = with_prop(bytes, &Prop::Occlude(true));
	let fab = with_prop(bytes, &Prop::Background(PRIMARY_CONTAINER));
	let half = toggled.frames(0.5);
	assert_eq!(half[&toolbar], [56., 8., 56., 64.]);
	assert_eq!(half[&fab], [0., 6., 68., 68.]);
}

#[test]
fn a_vibrant_floating_toolbar_s_fab_is_in_the_tertiary_container_color() {
	let bytes = shown(|| {
		FloatingToolbar::horizontal("toolbar")
			.vibrant()
			.item(icon("A"))
			.fab(fab())
	});
	with_prop(&bytes, &Prop::Background(TERTIARY_CONTAINER));
}

fn with_fab_vertical(expanded: bool) -> FloatingToolbar {
	FloatingToolbar::vertical("toolbar")
		.expanded(expanded)
		.items([icon("A"), icon("B")])
		.fab(fab())
}

fn with_fab_at_start(expanded: bool) -> FloatingToolbar {
	with_fab(expanded).fab_at_start()
}

#[test]
fn a_vertical_floating_toolbar_with_a_fab_shortens_its_column_toward_the_fab_under_it() {
	let mut toggled = Toggled::new(with_fab_vertical, true);
	let bytes = &toggled.batches[0];
	let toolbar = with_prop(bytes, &Prop::Occlude(true));
	let fab = with_prop(bytes, &Prop::Background(PRIMARY_CONTAINER));
	assert_eq!(toggled.frames(1.)[&toolbar], [8., 0., 64., 112.]);
	toggled.set_expanded(false);
	let half = toggled.frames(0.5);
	assert_eq!(half[&toolbar], [8., 56., 64., 56.]);
	assert_eq!(half[&fab], [6., 0., 68., 68.]);
}

#[test]
fn a_floating_toolbar_with_its_fab_at_its_start_narrows_its_row_toward_the_fab() {
	let mut toggled = Toggled::new(with_fab_at_start, true);
	let toolbar = with_prop(&toggled.batches[0], &Prop::Occlude(true));
	assert_eq!(toggled.frames(1.)[&toolbar], [64., 8., 112., 64.]);
	toggled.set_expanded(false);
	assert_eq!(toggled.frames(0.5)[&toolbar], [64., 8., 56., 64.]);
}

#[test]
fn a_floating_toolbar_with_a_fab_keeps_its_row_s_length_when_the_host_lays_it_out_as_it_moves() {
	for (make, along) in [(with_fab as Make, 2), (with_fab_vertical, 3)] {
		let mut toggled = Toggled::new(make, true);
		let toolbar = with_prop(&toggled.batches[0], &Prop::Occlude(true));
		toggled.set_expanded(false);
		toggled.report(0.5);
		assert_eq!(toggled.frames(1.)[&toolbar][along], 112.);
	}
}

#[test]
fn a_floating_toolbar_with_a_fab_takes_the_room_it_rests_in_before_the_host_lays_its_row_out() {
	let vertical_at_start: Make = |expanded| with_fab_vertical(expanded).fab_at_start();
	let made = [
		(with_fab as Make, Axis::Horizontal),
		(with_fab_vertical, Axis::Vertical),
		(with_fab_at_start, Axis::Horizontal),
		(vertical_at_start, Axis::Vertical),
	];
	for (make, axis) in made {
		for room in [Room::Own, Room::Stretched, Room::Sized] {
			for expanded in [true, false] {
				let toggled = Toggled::new(move |expanded| room.of(make(expanded), axis), expanded);
				let first = &toggled.batches[0];
				let toolbar = with_prop(first, &Prop::Occlude(true));
				let holder = parent(first, toolbar);
				let around = parent(first, holder);
				let before = support::node_frames(&[first], 0., []);
				let after = toggled.frames(0.);
				let context = format!("expanded: {expanded}, room: {room:?}");
				for node in [holder, around] {
					assert_eq!(before[&node], after[&node], "{context}");
				}
				let (held, given) = (after[&holder], after[&around]);
				let (along, across) = match axis {
					Axis::Horizontal => (2, 3),
					Axis::Vertical => (3, 2),
				};
				assert_eq!([held[along], held[across]], Room::Own.size(), "{context}");
				assert_eq!([given[along], given[across]], room.size(), "{context}");
				for (at, length) in [(0, 2), (1, 3)] {
					assert_eq!(
						given[length] - held[length],
						2. * held[at],
						"the toolbar is in the middle of its room: {context}"
					);
				}
				let hidden = support::props(first)[&toolbar].contains(&Prop::Hidden(true));
				assert_eq!(
					hidden, !expanded,
					"the collapsed toolbar is hidden until then"
				);
			}
		}
	}
}

#[derive(Clone, Copy, Debug)]
enum Room {
	Own,
	Stretched,
	Sized,
}

impl Room {
	fn size(self) -> [f32; 2] {
		match self {
			// The row is 112 dp long, the gap and the expanded FAB 64, and the collapsed FAB 80.
			Self::Own => [176., 80.],
			Self::Stretched => [400., 80.],
			Self::Sized => [300., 120.],
		}
	}

	fn of(self, toolbar: FloatingToolbar, axis: Axis) -> AnyElement {
		let [length, thickness] = self.size().map(px);
		match (self, axis) {
			(Self::Own, _) => toolbar.into_any_element(),
			(Self::Stretched, Axis::Horizontal) => div()
				.flex()
				.flex_col()
				.w(length)
				.child(toolbar)
				.into_any_element(),
			(Self::Stretched, Axis::Vertical) => div()
				.flex()
				.flex_row()
				.h(length)
				.child(toolbar)
				.into_any_element(),
			(Self::Sized, Axis::Horizontal) => toolbar.w(length).h(thickness).into_any_element(),
			(Self::Sized, Axis::Vertical) => toolbar.h(length).w(thickness).into_any_element(),
		}
	}
}

#[test]
fn a_toolbar_gives_a_disabled_icon_button_its_content_color_dimmed_and_an_outlined_one_its_content_color()
 {
	let bytes = shown(|| {
		FlexibleBottomAppBar::new().vibrant().items([
			icon("A").disabled(true),
			IconButton::outlined("B", "B", svg().path("add.svg")),
		])
	});
	assert_eq!(icon_colors(&bytes), [
		Rgba(0x2100_5d61),
		ON_PRIMARY_CONTAINER
	]);
}

#[test]
fn a_toolbar_lays_a_custom_item_out_down_its_middle_among_its_items_in_its_content_color() {
	let custom = || {
		BarAction::custom(
			div()
				.size(px(32.))
				.test_tag("custom")
				.child(svg().path("add.svg").size(px(24.))),
		)
	};
	let svg_colors = |bytes: &[u8]| {
		let mut svgs: Vec<(NodeId, Vec<Prop<'_>>)> = support::props(bytes)
			.into_iter()
			.filter(|(_, props)| props.contains(&Prop::SvgDocument(support::ADD)))
			.collect();
		svgs.sort_by_key(|(node, _)| *node);
		svgs.into_iter()
			.map(|(_, props)| {
				props.into_iter().find_map(|prop| match prop {
					Prop::TextColor(color) => Some(color),
					_ => None,
				})
			})
			.collect::<Vec<_>>()
	};
	let docked = shown(move || {
		FlexibleBottomAppBar::new()
			.vibrant()
			.items([icon("A").into(), custom(), icon("C").into()])
	});
	let frames = support::node_frames(&[&docked], 0., []);
	let custom_box = parent(&docked, with_prop(&docked, &Prop::TestTag("custom")));
	// The items are 48, 32 and 48 dp wide, with 120 dp between them in the 368 dp inside the ends.
	assert_eq!(frames[&custom_box], [184., 16., 32., 32.]);
	assert_eq!(svg_colors(&docked), [Some(ON_PRIMARY_CONTAINER); 3]);
	let floating = shown(move || {
		FloatingToolbar::horizontal("toolbar")
			.item(icon("A"))
			.item(custom())
	});
	assert_eq!(svg_colors(&floating), [Some(ON_SURFACE); 2]);
}

#[test]
fn the_app_s_safe_area_sides_pad_a_flexible_bottom_app_bar_in_place_of_its_left_right_and_bottom() {
	let bytes = shown(|| FlexibleBottomAppBar::new().item(icon("A")));
	assert_eq!(support::safe_area_paddings(&bytes), [Sides::RIGHT
		| Sides::BOTTOM
		| Sides::LEFT]);
	let bytes = shown(|| {
		FlexibleBottomAppBar::new()
			.item(icon("A"))
			.safe_area_sides(Sides::LEFT)
	});
	assert_eq!(support::safe_area_paddings(&bytes), [Sides::LEFT]);
}

#[test]
fn a_bar_leaves_an_icon_button_with_colors_of_its_own_in_them() {
	let bytes = shown(|| {
		FlexibleBottomAppBar::new().item(icon("A").colors(IconButtonColors {
			content: support::red(),
			..IconButtonColors::standard(&ColorScheme::light())
		}))
	});
	assert_eq!(icon_colors(&bytes), [support::RED]);
}
