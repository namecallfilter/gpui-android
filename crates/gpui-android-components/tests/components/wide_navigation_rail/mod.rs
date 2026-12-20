//! A wide navigation rail is 96 dp wide while it is collapsed, with each item's icon in a 56 by 32
//! dp indicator above its label, and as wide as its widest item and 20 dp, from 220 to 360 dp,
//! while it is expanded, with each item's icon and label in its indicator. At rest it is laid out
//! from its first frame as it is once the host has laid its labels out. As it moves between the
//! two, what moves is bound to one value that the host moves with the theme's default spatial
//! motion, which lays the rail out at each end as at rest and never narrower than collapsed or wider
//! than expanded. An item tells accessibility services it is a tab of the rail's selectable group,
//! with the label that shows.

mod modal;
mod shown;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui::android::{NodeId, Settled};
use gpui::prelude::*;
use gpui::{div, px, svg};
use gpui_android_components::{VerticalArrangement, WideNavigationRail, WideNavigationRailItem};
use gpui_android_wire::{Prop, PropId, Rgba, Timing, TimingKind, ValueId};

use self::shown::{Frame, Item, Shown};
use crate::support::{self, shown_at};

const DEFAULT_SPATIAL: Timing = Timing {
	kind: TimingKind::Spring,
	duration: 0.,
	x1: 0.,
	y1: 0.,
	x2: 0.,
	y2: 0.,
	stiffness: 380.,
	damping_ratio: 0.8,
	delay: 0.0,
};

const SURFACE: Rgba = Rgba(0xfef7_ffff);
const SECONDARY_CONTAINER: Rgba = Rgba(0xe8de_f8ff);
const ON_SECONDARY_CONTAINER: Rgba = Rgba(0x1d19_2bff);
const SECONDARY: Rgba = Rgba(0x625b_71ff);
const ON_SURFACE_VARIANT: Rgba = Rgba(0x4945_4fff);
/// On surface variant at the opacity of a disabled item.
const DIMMED: Rgba = Rgba(0x4945_4f61);
const COLLAPSED: [Frame; 9] = [
	[0., 0., 96., 800.],
	// The first item 44 dp down, 64 dp tall, with its indicator 6 dp down in its middle, the icon in
	// the indicator and the label 4 dp under it.
	[0., 44., 96., 64.],
	[20., 50., 56., 32.],
	[36., 54., 24., 24.],
	[0., 86., 96., 16.],
	// The second 4 dp under it, whose indicator is 0 wide.
	[0., 112., 96., 64.],
	[20., 118., 0., 32.],
	[36., 122., 24., 24.],
	[0., 154., 96., 16.],
];

const EXPANDED: [Frame; 9] = [
	[0., 0., 220., 800.],
	// The first item, 16 dp above and below its icon, with its indicator from 20 dp in to 16 dp
	// past its label, which is 8 dp past the icon.
	[0., 44., 124., 56.],
	[20., 44., 104., 56.],
	[36., 60., 24., 24.],
	[68., 64., 40., 16.],
	[0., 100., 124., 56.],
	[20., 100., 0., 56.],
	[36., 116., 24., 24.],
	[68., 120., 40., 16.],
];
fn rail(labels: &'static [&'static str]) -> impl Fn(bool) -> WideNavigationRail + 'static {
	move |expanded| {
		WideNavigationRail::new("rail")
			.expanded(expanded)
			.items(item_list(labels))
	}
}

fn item_list(labels: &'static [&'static str]) -> impl Iterator<Item = WideNavigationRailItem> {
	labels.iter().enumerate().map(|(index, &label)| {
		WideNavigationRailItem::new(label, label, svg().path("add.svg"), index == 0)
			.on_click(|_, _, _| {})
	})
}

#[test]
fn a_collapsed_rail_is_96_dp_wide_with_each_icon_in_a_56_by_32_dp_indicator_above_its_label() {
	let shown = Shown::new(rail(&["One", "Two"]), false, (40., 16.));
	assert_eq!(shown.drawn(0.), COLLAPSED);
}

#[test]
fn an_expanded_rail_is_as_wide_as_its_widest_item_and_20_dp_from_220_to_360_dp() {
	let shown = Shown::new(rail(&["One", "Two"]), true, (40., 16.));
	assert_eq!(shown.drawn(1.), EXPANDED);
	let wider = Shown::new(rail(&["One", "Two"]), true, (120., 16.));
	assert_eq!(
		wider.drawn(1.)[..2],
		[[0., 0., 224., 800.], [0., 44., 204., 56.]],
		"an item 204 dp wide makes the rail 224 dp wide"
	);
	let widest = Shown::new(rail(&["One", "Two"]), true, (400., 16.));
	assert_eq!(
		widest.drawn(1.)[..5],
		[
			[0., 0., 360., 800.],
			[0., 44., 340., 64.],
			[20., 44., 320., 64.],
			[36., 64., 24., 24.],
			[68., 60., 256., 32.],
		],
		"a label is at most as wide as fits a rail 360 dp wide, and breaks onto more lines past that"
	);
}

#[test]
fn an_expanded_rail_s_first_frame_is_as_it_is_once_its_labels_are_laid_out() {
	let mut shown = Shown::new(rail(&["One", "Two"]), true, (120., 16.));
	let first = shown.drawn(1.);
	assert_eq!(first[0], [0., 0., 224., 800.]);
	shown.report();
	assert_eq!(shown.drawn(1.), first);
	assert!(shown.bound().is_empty(), "nothing moves");
}

#[test]
fn a_rail_moves_with_default_spatial_and_is_laid_out_at_each_end_as_at_rest() {
	let mut shown = Shown::laid_out(rail(&["One", "Two"]), false, (40., 16.));
	shown.set_expanded(true);
	let (value, token, target, timing) = shown.animation();
	assert_eq!((token, target, timing), (1, 1., DEFAULT_SPATIAL));
	let bound = shown.bound();
	assert!(
		bound.values().all(|(bound_to, _)| *bound_to == value),
		"everything that moves is bound to the one value"
	);
	assert!(!shown.observes(), "the app is not told of each step");
	assert_eq!(shown.drawn(0.), COLLAPSED);
	assert_eq!(shown.drawn(1.), EXPANDED);
	assert_eq!(
		shown.drawn(0.6)[1][3],
		54.,
		"where the content gets as tall as the item's least height, 60% of the way, the item is as 		 tall as both, 54.4 dp, which the host rounds"
	);
	// Halfway, as upstream lays it out, the indicator is 20 dp past the icon and 10 dp above and
	// below it, in content 54 dp tall in the middle of an item 56 dp tall, the item is halfway from
	// 96 dp to 20 dp past the indicator, and the label beside the icon is on its way in from 20 dp
	// nearer it.
	assert_eq!(shown.drawn(0.5), [
		[0., 0., 158., 800.],
		[0., 44., 98., 56.],
		[20., 45., 80., 44.],
		[36., 58., 24., 24.],
		[29., 64., 40., 16.],
		[0., 102., 98., 56.],
		[20., 103., 0., 44.],
		[36., 116., 24., 24.],
		[29., 122., 40., 16.],
	]);

	shown.settle();
	assert!(shown.bound().is_empty(), "nothing is bound at rest");
	assert_eq!(shown.drawn(1.), EXPANDED);

	shown.set_expanded(false);
	assert_eq!(shown.animation(), (value, 2, 0., DEFAULT_SPATIAL));
	assert_eq!(shown.drawn(1.), EXPANDED);
	assert_eq!(shown.drawn(0.), COLLAPSED);
	shown.settle();
	assert!(shown.bound().is_empty());
	assert_eq!(shown.drawn(0.), COLLAPSED);
}

#[test]
fn a_moving_rail_widens_as_upstream_s_until_it_is_as_wide_as_expanded_and_never_past_either_end() {
	let mut shown = Shown::laid_out(rail(&["One", "Two"]), false, (120., 16.));
	shown.set_expanded(true);
	// Upstream's full range moves from 96 to 360 dp, which gets to 224 dp past a fraction of
	// 128 / 264 of the way.
	let widths: Vec<f32> = [-0.2, 0., 0.25, 0.6, 1., 1.2]
		.into_iter()
		.map(|at| shown.drawn(at)[0][2])
		.collect();
	assert_eq!(widths, [96., 96., 162., 224., 224., 224.]);
	assert!(
		shown.bound().values().all(|(_, stops)| {
			let (first, _) = stops[0];
			let (last, _) = stops[stops.len() - 1];
			(first, last) == (0., 1.)
		}),
		"the spring's overshoot past either end shows that end"
	);
}

#[test]
fn a_rail_is_never_wider_than_its_window_and_moves_to_where_it_rests_in_it() {
	let mut at_rest = Shown::new(rail(&["One"]), true, (300., 16.));
	at_rest.narrow(300.);
	let rest = at_rest.drawn(1.);
	assert_eq!(
		rest,
		[
			[0., 0., 300., 800.],
			[0., 44., 280., 64.],
			[20., 44., 260., 64.],
			[36., 64., 24., 24.],
			[68., 60., 196., 32.],
		],
		"a label breaks onto more lines where its item would be wider than the window"
	);
	let mut shown = Shown::new(rail(&["One"]), false, (300., 16.));
	shown.narrow(300.);
	shown.report();
	shown.set_expanded(true);
	// Upstream's full range gets to 300 dp past a fraction of 204 / 264 of the way.
	let widths: Vec<f32> = [0.5, 0.8, 1., 1.2]
		.into_iter()
		.map(|at| shown.drawn(at)[0][2])
		.collect();
	assert_eq!(widths, [228., 300., 300., 300.]);
	assert_eq!(shown.drawn(1.), rest);

	let mut at_rest = Shown::new(rail(&["One"]), true, (40., 16.));
	at_rest.narrow(200.);
	assert_eq!(
		at_rest.drawn(1.)[0],
		[0., 0., 200., 800.],
		"nor wider than a window narrower than an expanded rail's least width"
	);
	let mut shown = Shown::new(rail(&["One"]), false, (40., 16.));
	shown.narrow(200.);
	shown.report();
	shown.set_expanded(true);
	// Upstream's least width gets to 200 dp past a fraction of 104 / 124 of the way.
	let widths: Vec<f32> = [0.5, 0.84, 1.]
		.into_iter()
		.map(|at| shown.drawn(at)[0][2])
		.collect();
	assert_eq!(widths, [158., 200., 200.]);
}

#[test]
fn a_rail_moves_to_where_its_labels_are_laid_out_now() {
	let mut shown = Shown::laid_out(rail(&["One", "Two"]), false, (40., 16.));
	shown.text = (120., 16.);
	shown.report();
	shown.set_expanded(true);
	assert_eq!(shown.drawn(1.)[0], [0., 0., 224., 800.]);
}

#[test]
fn each_label_fades_out_before_halfway_and_the_other_in_after() {
	let mut shown = Shown::laid_out(rail(&["One"]), false, (40., 16.));
	shown.set_expanded(true);
	let opacities = |at: f32| -> Vec<Prop<'static>> {
		let mut opacities: Vec<(NodeId, Prop<'static>)> = shown
			.bound()
			.into_iter()
			.filter(|((_, prop), _)| *prop == PropId::Opacity)
			.map(|((node, _), (_, stops))| (node, shown_at(&stops, at)))
			.collect();
		opacities.sort_by_key(|(node, _)| *node);
		opacities.into_iter().map(|(_, opacity)| opacity).collect()
	};
	// The label under the icon, then the one beside it.
	assert_eq!(opacities(0.), [Prop::Opacity(1.), Prop::Opacity(0.)]);
	assert_eq!(opacities(0.25), [Prop::Opacity(0.25), Prop::Opacity(0.)]);
	assert_eq!(opacities(0.5), [Prop::Opacity(0.), Prop::Opacity(0.)]);
	assert_eq!(opacities(0.75), [Prop::Opacity(0.), Prop::Opacity(0.25)]);
	assert_eq!(opacities(1.), [Prop::Opacity(0.), Prop::Opacity(1.)]);
}

#[test]
fn a_rail_moved_back_before_it_gets_to_an_end_rests_only_where_its_last_move_gets_to() {
	let mut shown = Shown::laid_out(rail(&["One", "Two"]), false, (40., 16.));
	shown.set_expanded(true);
	let (value, ..) = shown.animation();
	shown.set_expanded(false);
	assert_eq!(shown.animation(), (value, 2, 0., DEFAULT_SPATIAL));
	// The expand got to its end on the host before the host had the command to collapse.
	shown.app.value_settled(value, 1, Settled::Completed(1.));
	shown.batches.extend(shown.app.take_batches());
	assert!(!shown.bound().is_empty(), "the rail still moves");
	shown.settle();
	assert!(shown.bound().is_empty());
	assert_eq!(shown.drawn(0.), COLLAPSED);

	shown.set_expanded(true);
	shown.set_expanded(false);
	shown.set_expanded(true);
	// The first of these got to its end before the host had the other two.
	shown.app.value_settled(value, 3, Settled::Completed(1.));
	shown.batches.extend(shown.app.take_batches());
	assert!(
		!shown.bound().is_empty(),
		"the rail still moves to where it was expanded again"
	);
	shown.settle();
	assert!(shown.bound().is_empty());
	assert_eq!(shown.drawn(1.), EXPANDED);
}

#[test]
fn a_rail_goes_where_it_is_going_at_once_while_the_host_has_not_laid_out_what_it_moves_by() {
	let mut shown = Shown::new(rail(&["One", "Two"]), false, (40., 16.));
	shown.set_expanded(true);
	assert!(
		shown.bound().is_empty(),
		"a rail expanded before its labels are laid out does not move"
	);
	assert_eq!(shown.drawn(1.), EXPANDED);
	shown.report();
	assert!(shown.bound().is_empty(), "nor once they are");
	assert_eq!(shown.drawn(1.), EXPANDED);

	let labels: &'static [&'static str] = &["One", "Two", "Three"];
	let items = Rc::new(Cell::new(2));
	let mut adding = Shown::laid_out(
		{
			let items = Rc::clone(&items);
			move |expanded| rail(&labels[..items.get()])(expanded)
		},
		false,
		(40., 16.),
	);
	adding.set_expanded(true);
	assert!(!adding.bound().is_empty(), "the rail moves");
	items.set(3);
	adding.set_expanded(true);
	assert!(
		adding.bound().is_empty(),
		"a rail that gets an item as it moves goes where it is going"
	);
	let expanded = Shown::new(rail(labels), true, (40., 16.)).drawn(1.);
	assert_eq!(adding.drawn(1.), expanded);
	adding.report();
	assert!(
		adding.bound().is_empty(),
		"and stays there once the item's labels are laid out"
	);
	assert_eq!(adding.drawn(1.), expanded);
}

#[test]
fn a_header_is_44_dp_down_with_the_items_40_dp_under_it_and_widens_the_expanded_rail() {
	let with_header = |width: f32| {
		move |expanded| rail(&["One", "Two"])(expanded).header(div().w(px(width)).h(px(56.)))
	};
	let collapsed = Shown::new(with_header(56.), false, (40., 16.));
	assert_eq!(collapsed.drawn(0.)[1], [0., 140., 96., 64.]);
	let expanded = Shown::new(with_header(56.), true, (40., 16.));
	assert_eq!(expanded.drawn(1.)[..2], [[0., 0., 220., 800.], [
		0., 140., 124., 56.
	]]);

	let mut wide = Shown::laid_out(with_header(300.), false, (40., 16.));
	wide.set_expanded(true);
	let at_rest = Shown::new(with_header(300.), true, (40., 16.)).drawn(1.);
	assert_eq!(at_rest[0], [0., 0., 300., 800.]);
	assert_eq!(
		wide.drawn(1.),
		at_rest,
		"the rail moves to its header's width"
	);
}

#[test]
fn a_rail_arranges_its_items_in_the_height_they_have() {
	let arranged = |arrangement: VerticalArrangement| {
		move |expanded| rail(&["One", "Two"])(expanded).arrangement(arrangement)
	};
	// Two items 64 dp tall and 4 dp apart.
	let first = |arrangement| Shown::new(arranged(arrangement), false, (40., 16.)).drawn(0.)[1][1];
	assert_eq!(
		first(VerticalArrangement::Center),
		334.,
		"in the middle of all of the rail"
	);
	assert_eq!(first(VerticalArrangement::Bottom), 668.);
	assert_eq!(first(VerticalArrangement::SpaceBetween), 44.);
}

#[test]
fn an_item_s_icon_and_label_are_in_the_tokens_colors_for_its_state() {
	let build = |expanded| {
		WideNavigationRail::new("rail").expanded(expanded).items(
			item_list(&["One", "Two", "Three"])
				.enumerate()
				.map(|(index, item)| item.disabled(index == 2)),
		)
	};
	let colors = |shown: &Shown| -> Vec<Rgba> {
		let mut colors: Vec<(NodeId, Rgba)> = shown
			.props()
			.into_iter()
			.filter_map(|(node, props)| {
				props.into_iter().find_map(|prop| match prop {
					Prop::TextColor(color) => Some((node, color)),
					_ => None,
				})
			})
			.collect();
		colors.sort_by_key(|(node, _)| *node);
		colors.into_iter().map(|(_, color)| color).collect()
	};
	// The icon, then the labels under it and beside it, of a selected, an unselected and a
	// disabled item.
	assert_eq!(colors(&Shown::new(build, false, (40., 16.))), [
		ON_SECONDARY_CONTAINER,
		SECONDARY,
		SECONDARY,
		ON_SURFACE_VARIANT,
		ON_SURFACE_VARIANT,
		ON_SURFACE_VARIANT,
		DIMMED,
		DIMMED,
		DIMMED,
	]);
	assert_eq!(
		colors(&Shown::new(build, true, (40., 16.)))[..3],
		[ON_SECONDARY_CONTAINER; 3],
		"a selected item's label beside its icon is in the icon's color"
	);
	let mut expanding = Shown::laid_out(build, false, (40., 16.));
	expanding.set_expanded(true);
	assert_eq!(
		colors(&expanding)[..3],
		[ON_SECONDARY_CONTAINER; 3],
		"an expanding rail's labels take their colors beside the icon as they start to move"
	);
	let shown = Shown::new(build, false, (40., 16.));
	let props = shown.props();
	assert!(
		props
			.values()
			.any(|props| props.contains(&Prop::Background(SURFACE))),
		"the rail is on the surface color"
	);
	let (_, items) = shown.nodes();
	assert!(props[&items[0].pill].contains(&Prop::Background(SECONDARY_CONTAINER)));
	let label_moves = format!(
		"Transitions([Transition {{ prop: TextColor, timing: {:?} }}])",
		Timing {
			stiffness: 1600.,
			damping_ratio: 1.,
			..DEFAULT_SPATIAL
		}
	);
	let children = support::children(shown.ops());
	for label in [items[0].under, items[0].beside] {
		let text = &props[&children[&label][0]];
		assert!(
			text.iter().any(|prop| format!("{prop:?}") == label_moves),
			"a label's color moves with the theme's default effects motion: {text:?}"
		);
	}
}

#[test]
fn an_item_is_a_tab_of_the_rail_s_group_read_with_the_label_that_shows() {
	let clicks = Rc::new(Cell::new(0));
	let mut shown = Shown::laid_out(
		{
			let clicks = Rc::clone(&clicks);
			move |expanded| {
				let item = |id: &'static str, selected: bool| {
					let clicks = Rc::clone(&clicks);
					WideNavigationRailItem::new(id, id, svg().path("add.svg"), selected)
						.on_click(move |_, _, _| clicks.set(clicks.get() + 1))
				};
				WideNavigationRail::new("rail").expanded(expanded).items([
					item("one", false),
					item("two", true),
					item("three", false).disabled(true),
				])
			}
		},
		false,
		(40., 16.),
	);
	let (_, items) = shown.nodes();
	let props = shown.props();
	assert!(props[&items[0].tab].contains(&Prop::Selected(Some(false))));
	assert!(props[&items[1].tab].contains(&Prop::Selected(Some(true))));
	let groups: Vec<NodeId> = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::SelectableGroup(true)))
		.map(|(node, _)| *node)
		.collect();
	let [group] = groups[..] else {
		panic!("the rail is one selectable group: {groups:?}");
	};
	let tabs: Vec<NodeId> = items.iter().map(|item| item.tab).collect();
	assert_eq!(
		support::children(shown.ops())[&group],
		tabs,
		"whose items are the items"
	);

	let read = |shown: &Shown, item: &Item| {
		let props = shown.props();
		let children = support::children(shown.ops());
		let reads = |label: NodeId| {
			let (boxed, _) = children
				.iter()
				.find(|(_, children)| children.contains(&label))
				.expect("the label is in a box");
			!props
				.get(boxed)
				.is_some_and(|props| props.contains(&Prop::AccessibilityHidden(true)))
		};
		(reads(item.under), reads(item.beside))
	};
	assert_eq!(
		read(&shown, &items[0]),
		(true, false),
		"a collapsed rail's label under the icon"
	);
	shown.set_expanded(true);
	assert_eq!(
		read(&shown, &items[0]),
		(false, true),
		"an expanding rail's label beside it"
	);
	shown.settle();
	assert_eq!(
		read(&shown, &items[0]),
		(false, true),
		"an expanded rail's label beside it"
	);

	shown.app.click(items[0].tab);
	assert_eq!(clicks.get(), 1);
	assert!(
		!shown.props()[&items[2].tab].contains(&Prop::Clickable(true)),
		"a disabled item takes no clicks"
	);
}

#[test]
fn two_rails_with_items_of_the_same_ids_move_by_the_sizes_of_their_own_labels() {
	let rails = |expanded| {
		let rail = |id: &'static str| {
			WideNavigationRail::new(id)
				.expanded(expanded)
				.items(item_list(&["One", "Two"]))
		};
		div().flex().child(rail("left")).child(rail("right"))
	};
	let mut shown = Shown::new(rails, false, (40., 16.));
	let listening = shown.listening();
	shown.report_nodes(&listening[..listening.len() / 2]);
	shown.set_expanded(true);
	let moving: HashSet<ValueId> = shown.bound().values().map(|(value, _)| *value).collect();
	assert_eq!(
		moving.len(),
		1,
		"only the left rail, whose labels the host has laid out, moves"
	);
}
