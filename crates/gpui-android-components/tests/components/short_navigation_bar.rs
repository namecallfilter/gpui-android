//! A short navigation bar shares its width among its items, is at least 64 dp tall and is padded
//! by the safe area at its sides and bottom. Each item has its icon in a 56 by 32 dp indicator above
//! its label, or in a 40 dp tall one before it. The selected item's indicator fills its place and
//! is opaque, the others are 0 wide and clear, and each moves there with the theme's default
//! spatial motion. A press on an item ripples in its indicator's place. An item tells
//! accessibility services it is a tab of the bar's selectable group and whether it is selected,
//! and tells the app when it is clicked unless it is disabled.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::android::{Environment, NodeId, Role, Sides, TestApp};
use gpui::prelude::*;
use gpui::{App, div, px, svg};
use gpui_android_components::{ShortNavigationBar, ShortNavigationBarItem};
use gpui_android_layout::{Insets, LayoutTree, Size};
use gpui_android_wire::{Batch, Prop, Rgba};

use crate::support::{self, Icons};

const WIDTH: f32 = 360.;

const SURFACE_CONTAINER: Rgba = Rgba(0xf3ed_f7ff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);
const ON_SECONDARY_CONTAINER: Rgba = Rgba(0x1d19_2bff);
const SECONDARY: Rgba = Rgba(0x625b_71ff);
const ON_SURFACE_VARIANT: Rgba = Rgba(0x4945_4fff);
/// On surface variant at the opacity of a disabled item.
const DIMMED: Rgba = Rgba(0x4945_4f61);
/// On surface at the opacity of a pressed state layer.
const RIPPLE: Rgba = Rgba(0x1d1b_201a);

struct Shown {
	app: TestApp,
	batches: Vec<Vec<u8>>,
	safe_area: Insets,
}

impl Shown {
	fn new(build: impl Fn() -> ShortNavigationBar + 'static) -> Self {
		Self::in_environment(build, Environment::default())
	}

	fn in_environment(
		build: impl Fn() -> ShortNavigationBar + 'static, environment: Environment,
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		support::open(&mut app, move || {
			div().w(px(WIDTH)).child(build()).into_any_element()
		});
		let safe_area = Insets {
			top: environment.safe_area.top.into(),
			right: environment.safe_area.right.into(),
			bottom: environment.safe_area.bottom.into(),
			left: environment.safe_area.left.into(),
		};
		app.environment_changed(environment);
		let batches = app.take_batches();
		Self {
			app,
			batches,
			safe_area,
		}
	}

	fn props(&self) -> Vec<(NodeId, Vec<Prop<'_>>)> {
		let mut nodes: BTreeMap<NodeId, Vec<Prop<'_>>> = BTreeMap::new();
		for bytes in &self.batches {
			for (node, props) in support::props(bytes) {
				let set = nodes.entry(node).or_default();
				for prop in props {
					set.retain(|kept| kept.id() != prop.id());
					set.push(prop);
				}
			}
		}
		nodes.into_iter().collect()
	}

	fn frames(&self, text: (f32, f32)) -> Vec<[f32; 4]> {
		let mut tree = LayoutTree::new(1.);
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			tree.apply(&batch)
				.expect("the engine sends a well-formed tree");
		}
		tree.set_safe_area(self.safe_area);
		let screen = Size {
			width: Some(400.),
			height: Some(800.),
		};
		tree.compute(screen, |_, _| Size {
			width: text.0,
			height: text.1,
		});
		let mut frames: Vec<_> = tree.frames().collect();
		frames.sort_by_key(|(node, _)| *node);
		frames
			.into_iter()
			.skip(1)
			.map(|(_, frame)| [frame.x, frame.y, frame.width, frame.height])
			.collect()
	}
}

fn items(
	labels: &'static [&'static str], selected: usize,
) -> impl Iterator<Item = ShortNavigationBarItem> {
	labels.iter().enumerate().map(move |(index, &label)| {
		ShortNavigationBarItem::new(label, label, svg().path("add.svg"), index == selected)
			.on_click(|_, _, _| {})
	})
}

fn of<'a>(props: &'a [(NodeId, Vec<Prop<'a>>)], node: NodeId) -> &'a [Prop<'a>] {
	&props
		.iter()
		.find(|(found, _)| *found == node)
		.expect("the node has props")
		.1
}

fn tabs(props: &[(NodeId, Vec<Prop<'_>>)]) -> Vec<NodeId> {
	let tab = Prop::AccessibilityRole(Some(Role::Tab));
	props
		.iter()
		.filter(|(_, props)| props.contains(&tab))
		.map(|(node, _)| *node)
		.collect()
}

fn spring(props: &[&str]) -> String {
	let each: Vec<String> = props
		.iter()
		.map(|prop| {
			format!(
				"Transition {{ prop: {prop}, timing: Timing {{ kind: Spring, duration: 0.0, x1: \
				 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 380.0, damping_ratio: 0.8, delay: 0.0 }} }}"
			)
		})
		.collect();
	format!("Transitions([{}])", each.join(", "))
}

#[test]
fn a_bar_shares_its_width_among_its_items_each_with_its_icon_in_a_56_by_32_dp_indicator_above_its_label()
 {
	let shown = Shown::new(|| ShortNavigationBar::new().items(items(&["One", "Two", "Three"], 0)));
	let frames = shown.frames((30., 16.));
	// The bar, the box padded by the safe area and the row of items, 64 dp tall.
	assert_eq!(frames[1..4], [[0., 0., 360., 64.]; 3]);
	assert_eq!(frames[4..11], [
		// The first item, and its indicator's place 6 dp from its top, in its middle.
		[0., 0., 120., 64.],
		[32., 6., 56., 32.],
		// The selected indicator fills its place.
		[0., 0., 56., 32.],
		[0., 0., 56., 32.],
		// The icon in the middle of the indicator, and the ripple over all of it.
		[16., 4., 24., 24.],
		[0., 0., 56., 32.],
		// The label 4 dp under the indicator.
		[45., 42., 30., 16.],
	]);
	assert_eq!(frames[12], [120., 0., 120., 64.]);
	assert_eq!(
		frames[15],
		[28., 0., 0., 32.],
		"an unselected indicator is 0 wide in its middle"
	);
	assert_eq!(frames[20], [240., 0., 120., 64.]);
}

#[test]
fn an_item_takes_its_share_of_the_bar_where_that_is_less_than_48_dp() {
	let shown = Shown::new(|| {
		ShortNavigationBar::new().items(items(&["1", "2", "3", "4", "5", "6", "7", "8"], 0))
	});
	let frames = shown.frames((30., 16.));
	assert_eq!(
		frames[60],
		[315., 0., 45., 64.],
		"the last of eight items in 360 dp"
	);
}

#[test]
fn a_bar_is_as_tall_as_its_tallest_item_where_that_is_more_than_64_dp() {
	let shown = Shown::new(|| ShortNavigationBar::new().items(items(&["One", "Two"], 0)));
	// A label of two lines makes each item 6, 32, 4, 32 and 6 dp tall.
	let frames = shown.frames((30., 32.));
	assert_eq!(frames[3], [0., 0., 360., 80.]);
	assert_eq!(frames[12], [180., 0., 180., 80.]);
}

#[test]
fn an_item_with_its_icon_at_its_start_has_its_icon_and_label_in_a_40_dp_indicator() {
	let shown = Shown::new(|| {
		ShortNavigationBar::new()
			.items(items(&["One", "Two"], 0).map(ShortNavigationBarItem::icon_at_start))
	});
	let frames = shown.frames((30., 16.));
	assert_eq!(frames[4..11], [
		[0., 0., 180., 64.],
		// 16 dp, the icon, 4 dp, the label and 16 dp, in the item's middle.
		[45., 12., 90., 40.],
		[0., 0., 90., 40.],
		[0., 0., 90., 40.],
		[16., 8., 24., 24.],
		[44., 12., 30., 16.],
		[0., 0., 30., 16.],
	]);
	assert_eq!(
		frames[11],
		[0., 0., 90., 40.],
		"the ripple is over all of the indicator"
	);
}

#[test]
fn a_bar_is_padded_by_the_safe_area_at_its_sides_and_bottom() {
	let shown = Shown::in_environment(|| ShortNavigationBar::new().items(items(&["One"], 0)), {
		let mut environment = Environment::default();
		environment.safe_area = gpui::Edges {
			top: px(24.),
			right: px(20.),
			bottom: px(48.),
			left: px(10.),
		};
		environment
	});
	let frames = shown.frames((30., 16.));
	assert_eq!(frames[1], [0., 0., 360., 112.]);
	assert_eq!(frames[3], [10., 0., 330., 64.]);
}

#[test]
fn the_selected_item_s_indicator_fills_its_place_and_the_others_shrink_and_fade_with_default_spatial()
 {
	let selected = Rc::new(Cell::new(0));
	let mut shown = Shown::new({
		let selected = Rc::clone(&selected);
		move || {
			let items = ["One", "Two"]
				.into_iter()
				.enumerate()
				.map(|(index, label)| {
					let selected = Rc::clone(&selected);
					ShortNavigationBarItem::new(
						label,
						label,
						svg().path("add.svg"),
						index == selected.get(),
					)
					.on_click(move |_, _, _| selected.set(index))
				});
			ShortNavigationBar::new().items(items)
		}
	});
	let indicator = Prop::Background(SECONDARY_CONTAINER);
	let props = shown.props();
	let (indicators, shown_props): (Vec<NodeId>, Vec<Vec<String>>) = props
		.iter()
		.filter(|(_, props)| props.contains(&indicator))
		.map(|(node, props)| {
			let moving = props
				.iter()
				.filter(|prop| {
					matches!(
						prop,
						Prop::Width(_) | Prop::Opacity(_) | Prop::Transitions(_)
					)
				})
				.map(|prop| format!("{prop:?}"))
				.collect();
			(*node, moving)
		})
		.unzip();
	let moving = spring(&["Opacity", "Width", "Height"]);
	assert_eq!(shown_props, [
		vec!["Width(Fraction(1.0))".to_owned(), moving.clone()],
		vec![
			"Width(Dp(0.0))".to_owned(),
			"Opacity(0.0)".to_owned(),
			moving
		],
	]);

	let items = tabs(&props);
	let [first, second] = [indicators[0], indicators[1]];
	shown.app.click(items[1]);
	shown.app.update(App::refresh_windows);
	let ops = support::ops(&mut shown.app);
	assert!(
		ops.contains(&format!(
			"SetProps {{ node: {first:?}, props: [Set(Width(Dp(0.0))), Set(Opacity(0.0))] }}"
		)),
		"{ops:#?}"
	);
	assert!(
		ops.contains(&format!(
			"SetProps {{ node: {second:?}, props: [Set(Width(Fraction(1.0))), Reset(Opacity)] }}"
		)),
		"{ops:#?}"
	);
}

#[test]
fn an_item_s_icon_and_label_are_in_the_tokens_colors_for_its_state() {
	let colors = |shown: &Shown| -> Vec<Rgba> {
		shown
			.props()
			.into_iter()
			.flat_map(|(_, props)| props)
			.filter_map(|prop| match prop {
				Prop::TextColor(color) => Some(color),
				_ => None,
			})
			.collect()
	};
	let top = Shown::new(|| {
		ShortNavigationBar::new().items(
			items(&["One", "Two", "Three"], 0)
				.enumerate()
				.map(|(index, item)| item.disabled(index == 2)),
		)
	});
	// The icon, then the label, of a selected, an unselected and a disabled item.
	assert_eq!(colors(&top), [
		ON_SECONDARY_CONTAINER,
		SECONDARY,
		ON_SURFACE_VARIANT,
		ON_SURFACE_VARIANT,
		DIMMED,
		DIMMED,
	]);
	let start = Shown::new(|| {
		ShortNavigationBar::new()
			.items(items(&["One"], 0).map(ShortNavigationBarItem::icon_at_start))
	});
	assert_eq!(
		colors(&start),
		[ON_SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER],
		"a selected item's label beside its icon is in the icon's color"
	);
	assert!(
		top.props()
			.iter()
			.any(|(_, props)| props.contains(&Prop::Background(SURFACE_CONTAINER))),
		"the bar is on the surface container color"
	);
}

#[test]
fn an_item_is_a_tab_of_the_bar_s_group_that_ripples_in_its_indicator_and_a_disabled_one_takes_no_clicks()
 {
	let clicks = Rc::new(Cell::new(0));
	let mut shown = Shown::new({
		let clicks = Rc::clone(&clicks);
		move || {
			let item = |id: &'static str, selected: bool| {
				let clicks = Rc::clone(&clicks);
				ShortNavigationBarItem::new(id, id, svg().path("add.svg"), selected)
					.on_click(move |_, _, _| clicks.set(clicks.get() + 1))
			};
			ShortNavigationBar::new().items([
				item("one", false),
				item("two", true),
				item("three", false).disabled(true),
			])
		}
	});
	let props = shown.props();
	let items = tabs(&props);
	assert_eq!(items.len(), 3);
	assert!(of(&props, items[0]).contains(&Prop::Selected(Some(false))));
	assert!(of(&props, items[1]).contains(&Prop::Selected(Some(true))));
	let groups: Vec<NodeId> = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::SelectableGroup(true)))
		.map(|(node, _)| *node)
		.collect();
	let [group] = groups.as_slice() else {
		panic!("the bar is one selectable group: {groups:?}");
	};
	let ops = shown.batches.iter().flat_map(|bytes| {
		Batch::parse(bytes)
			.expect("the engine writes well-formed batches")
			.ops()
	});
	let children = support::children(ops);
	assert_eq!(children[group], items, "whose items are the items");

	// An item is pressed and its indicator shows the ripple, which is no click target of its own.
	assert!(of(&props, items[0]).contains(&Prop::Clickable(true)));
	let ripples: Vec<&[Prop<'_>]> = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::Ripple(Some(RIPPLE))))
		.map(|(_, props)| props.as_slice())
		.collect();
	assert_eq!(ripples.len(), 2, "each enabled item's indicator ripples");
	assert!(
		ripples
			.iter()
			.all(|props| !props.contains(&Prop::Clickable(true))),
		"{ripples:?}"
	);
	let disabled = of(&props, items[2]);
	assert!(disabled.contains(&Prop::Disabled(true)));
	assert!(
		!disabled
			.iter()
			.any(|prop| matches!(prop, Prop::Clickable(_) | Prop::Ripple(_))),
		"a disabled item is not pressed and takes no clicks: {disabled:?}"
	);

	shown.app.click(items[1]);
	shown.app.click(items[0]);
	assert_eq!(
		clicks.get(),
		2,
		"an item is clicked whether or not it is selected"
	);
}

#[test]
fn the_app_s_safe_area_sides_pad_the_bar_s_items_in_place_of_its_left_right_and_bottom() {
	let shown = |bar: fn() -> ShortNavigationBar| {
		let mut app = TestApp::with_assets(Icons);
		support::open(&mut app, move || bar().into_any_element());
		support::batch(&mut app)
	};
	let bytes = shown(|| ShortNavigationBar::new().items(items(&["One", "Two"], 0)));
	assert_eq!(support::safe_area_paddings(&bytes), [Sides::RIGHT
		| Sides::BOTTOM
		| Sides::LEFT]);
	let bytes = shown(|| {
		ShortNavigationBar::new()
			.items(items(&["One", "Two"], 0))
			.safe_area_sides(Sides::NONE)
	});
	assert_eq!(support::safe_area_paddings(&bytes), []);
}
