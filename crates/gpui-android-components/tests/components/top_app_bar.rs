//! A top app bar lies over the top of what it is in, takes every touch that starts on it and is
//! as tall as its kind and its subtitle make it under the safe area. A one-row bar takes its
//! scrolled color over the first dp that the content scrolls. A medium or large bar collapses its
//! lower row as its scroll says, fading its title from the lower row into the top row, and
//! accessibility services read it as one label of its title and subtitle. The app hears nothing of
//! the scrolls that move a bar. A centered title is centered across the bar as far as the icons
//! leave room.

use std::collections::HashMap;
use std::iter;

use gpui::android::{Environment, NodeId, Sides, TestApp};
use gpui::prelude::*;
use gpui::{
	Context, Edges, Entity, ListAlignment, ListState, ScrollHandle, div, list, px, size, svg,
};
use gpui_android_components::{
	BarAction, IconButton, Theme, TopAppBar, TopAppBarScroll, TypeStyle, Typography,
};
use gpui_android_wire::{
	Axis, Batch, Binding, DefiniteLength, Length, Mapping, Op, Prop, Rgba, ValueId, ValueSource,
};

use crate::support::{self, Icons};

const SURFACE: Rgba = Rgba(0xfef7_ffff);
const SURFACE_CONTAINER: Rgba = Rgba(0xf3ed_f7ff);

const TITLE: &str = "Inbox";

type Make = fn() -> TopAppBar;

const STATUS_BAR: f32 = 24.;

fn open(app: &mut TestApp, handle: &ScrollHandle, bar: impl Fn() -> TopAppBar + 'static) {
	let handle = handle.clone();
	support::open(app, move || {
		div()
			.relative()
			.w(px(400.))
			.h(px(800.))
			.child(
				div()
					.id("page")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&handle),
			)
			.child(bar())
			.into_any_element()
	});
}

fn shown(
	scroll: impl FnOnce(&ScrollHandle, &mut Context<TopAppBarScroll>) -> TopAppBarScroll,
	bar: impl Fn(&Entity<TopAppBarScroll>) -> TopAppBar + 'static,
) -> (TestApp, Vec<u8>, Vec<Vec<u8>>) {
	let mut app = TestApp::with_assets(Icons);
	let handle = ScrollHandle::new();
	let scroll = app.update(|cx| cx.new(|cx| scroll(&handle, cx)));
	open(&mut app, &handle, move || bar(&scroll));
	let mut batches = app.take_batches();
	let bytes = batches.remove(0);
	(app, bytes, batches)
}

fn shown_in_list(
	scroll: impl FnOnce(&ListState, &mut Context<TopAppBarScroll>) -> TopAppBarScroll,
	bar: impl Fn(&Entity<TopAppBarScroll>) -> TopAppBar + 'static,
) -> (Vec<u8>, Vec<Vec<u8>>) {
	let mut app = TestApp::with_assets(Icons);
	let messages = ListState::new(20, ListAlignment::Top, px(0.));
	let scroll = app.update(|cx| cx.new(|cx| scroll(&messages, cx)));
	support::open(&mut app, move || {
		div()
			.relative()
			.w(px(400.))
			.h(px(800.))
			.child(
				list(messages.clone(), |_, _, _| {
					div().h(px(40.)).into_any_element()
				})
				.size_full(),
			)
			.child(bar(&scroll))
			.into_any_element()
	});
	let mut batches = app.take_batches();
	let bytes = batches.remove(0);
	(bytes, batches)
}

fn moves(bytes: &[u8], values: &[ValueId]) -> bool {
	support::props(bytes).values().flatten().any(
		|prop| matches!(prop, Prop::ScrollValues(moved) if moved.iter().eq(values.iter().copied())),
	)
}

fn back() -> IconButton {
	IconButton::standard("back", "Back", svg().path("add.svg"))
}

fn search() -> IconButton {
	IconButton::standard("search", "Search", svg().path("add.svg"))
}

fn bar_node(bytes: &[u8]) -> NodeId {
	let props = support::props(bytes);
	let mut bars = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::Occlude(true)));
	let (node, _) = bars.next().expect("a node occludes");
	assert!(bars.next().is_none(), "one node occludes");
	*node
}

fn titles(bytes: &[u8]) -> Vec<NodeId> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let parents: HashMap<NodeId, NodeId> = support::children(batch.ops())
		.into_iter()
		.flat_map(|(parent, children)| children.into_iter().map(move |child| (child, parent)))
		.collect();
	let mut texts: Vec<NodeId> = support::props(bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::Text(TITLE)))
		.map(|(node, _)| node)
		.collect();
	texts.sort();
	texts
		.into_iter()
		.map(|text| parents[&parents[&text]])
		.collect()
}

#[derive(Debug, PartialEq)]
struct BoundProp<'a> {
	value: ValueId,
	source: ValueSource,
	stops: support::Stops<'a>,
}

fn bound<'a>(bytes: &'a [u8], node: NodeId, prop: Prop<'_>) -> BoundProp<'a> {
	let bindings: Vec<Binding<'a>> = support::bindings(bytes)
		.into_iter()
		.filter(|(bound, binding)| *bound == node && binding.prop() == prop.id())
		.map(|(_, binding)| binding)
		.collect();
	let [binding] = &bindings[..] else {
		panic!("the prop is bound once: {bindings:?}");
	};
	let Mapping::Stops(stops) = binding.mapping else {
		panic!("the prop is bound through stops: {binding:?}");
	};
	let (_, source) = created(bytes)
		.into_iter()
		.find(|(value, _)| *value == binding.value)
		.expect("the batch creates the value that it binds the prop to");
	BoundProp {
		value: binding.value,
		source,
		stops: stops.iter().collect(),
	}
}

fn collapsing_row(bytes: &[u8]) -> NodeId {
	let (row, _) = support::bindings(bytes)
		.into_iter()
		.find(|(_, binding)| binding.prop() == Prop::Height(Length::Auto).id())
		.expect("a row's height is bound");
	row
}

fn created(bytes: &[u8]) -> Vec<(ValueId, ValueSource)> {
	Batch::parse(bytes)
		.expect("the engine writes well-formed batches")
		.ops()
		.filter_map(|op| match op {
			Op::CreateValue { value, source, .. } => Some((value, source)),
			_ => None,
		})
		.collect()
}

const OFFSET: ValueSource = ValueSource::ScrollOffset {
	axis: Axis::Vertical,
};

fn movement(max: f32) -> ValueSource {
	ValueSource::ScrollMovement {
		axis: Axis::Vertical,
		min: 0.,
		max,
	}
}

fn bottom_padding(bytes: &[u8]) -> f32 {
	let padded: Vec<f32> = support::props(bytes)
		.into_values()
		.flatten()
		.filter_map(|prop| match prop {
			Prop::PaddingBottom(DefiniteLength::Dp(dp)) if dp > 0. => Some(dp),
			_ => None,
		})
		.collect();
	let [padded] = padded[..] else {
		panic!("the lower row alone pads its bottom: {padded:?}");
	};
	padded
}

fn frame(bytes: &[u8], node: NodeId, text_width: f32) -> [f32; 4] {
	let screen = {
		let mut environment = Environment::default();
		environment.viewport_size = size(px(400.), px(800.));
		environment.safe_area = Edges {
			top: px(STATUS_BAR),
			..Edges::default()
		};
		environment
	};
	let frames = support::frames_in(bytes, text_width, &screen);
	frames[usize::try_from(node.0).expect("a node id fits a usize") - 1]
}

#[test]
fn each_bar_lies_over_the_top_as_tall_under_the_safe_area_as_its_kind_and_its_subtitle_make_it() {
	type Kind = fn(&'static str) -> TopAppBar;
	let kinds: [(Kind, bool, f32); 6] = [
		(|title| TopAppBar::small(title), false, 64.),
		(|title| TopAppBar::small(title), true, 64.),
		(|title| TopAppBar::medium(title), false, 112.),
		(|title| TopAppBar::medium(title), true, 136.),
		(|title| TopAppBar::large(title), false, 120.),
		(|title| TopAppBar::large(title), true, 152.),
	];
	for (kind, subtitled, height) in kinds {
		let make = move || {
			let bar = kind(TITLE).navigation_icon(back()).action(search());
			if subtitled { bar.subtitle("Mail") } else { bar }
		};
		assert_eq!(make().expanded_height(), px(height));
		let mut app = TestApp::with_assets(Icons);
		open(&mut app, &ScrollHandle::new(), make);
		let bytes = support::batch(&mut app);
		let bar = bar_node(&bytes);
		assert_eq!(
			frame(&bytes, bar, 100.),
			[0., 0., 400., STATUS_BAR + height],
			"a bar {height} dp tall"
		);
	}
}

#[test]
fn a_one_row_bar_takes_its_scrolled_color_over_the_first_dp_that_the_content_scrolls() {
	let (_, bytes, _) = shown(TopAppBarScroll::pinned, |scroll| {
		TopAppBar::small(TITLE).scroll(scroll)
	});
	let color = bound(&bytes, bar_node(&bytes), Prop::Background(SURFACE));
	assert_eq!(color.source, OFFSET);
	assert_eq!(color.stops, [
		(0., Prop::Background(SURFACE)),
		(1., Prop::Background(SURFACE_CONTAINER))
	]);
}

#[test]
fn a_pinned_bar_with_two_rows_keeps_its_color_and_its_lower_title() {
	let (_, bytes, _) = shown(TopAppBarScroll::pinned, |scroll| {
		TopAppBar::large(TITLE).scroll(scroll)
	});
	assert!(support::bindings(&bytes).is_empty(), "nothing is bound");
	let props = support::props(&bytes);
	assert!(props[&bar_node(&bytes)].contains(&Prop::Background(SURFACE)));
	let [top, lower] = titles(&bytes)[..] else {
		panic!("the bar has two titles");
	};
	assert!(props[&top].contains(&Prop::Opacity(0.)));
	assert!(
		!props[&lower]
			.iter()
			.any(|prop| matches!(prop, Prop::Opacity(_)))
	);
}

#[test]
fn a_bar_with_two_rows_collapses_its_lower_row_as_far_as_the_content_is_scrolled_from_its_top() {
	let (_, bytes, _) = shown(TopAppBarScroll::exit_until_collapsed, |scroll| {
		TopAppBar::medium(TITLE)
			.navigation_icon(back())
			.scroll(scroll)
	});
	let bar = bar_node(&bytes);
	let color = bound(&bytes, bar, Prop::Background(SURFACE));
	assert_eq!(color.source, OFFSET);
	assert_eq!(color.stops.first(), Some(&(0., Prop::Background(SURFACE))));
	assert_eq!(
		color.stops.last(),
		Some(&(48., Prop::Background(SURFACE_CONTAINER)))
	);
	// How far a color is from the surface color to the surface container color, by its channels.
	let changed = |color: Rgba| {
		let channels = |Rgba(color): Rgba| color.to_be_bytes().map(f32::from);
		let [from, to, at] = [SURFACE, SURFACE_CONTAINER, color].map(channels);
		let distance =
			|a: [f32; 4], b: [f32; 4]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>();
		distance(from, at) / distance(from, to)
	};
	let before_half = color
		.stops
		.iter()
		.rev()
		.find_map(|&(at, prop)| match prop {
			Prop::Background(color) if at <= 24. => Some(changed(color)),
			_ => None,
		})
		.expect("a stop is before half way");
	assert!(
		before_half < 0.3,
		"the bar has taken under 0.3 of its scrolled color by half way, as FastOutLinearInEasing \
		 has it, not {before_half}"
	);
	let [top, lower] = titles(&bytes)[..] else {
		panic!("the bar has two titles");
	};
	let lower_title = bound(&bytes, lower, Prop::Opacity(1.));
	let top_title = bound(&bytes, top, Prop::Opacity(1.));
	assert_eq!([lower_title.source, top_title.source], [OFFSET, OFFSET]);
	let [lower_title, top_title] = [lower_title.stops, top_title.stops];
	assert_eq!(support::shown_at(&lower_title, 24.), Prop::Opacity(0.5));
	assert_eq!(support::shown_at(&lower_title, 100.), Prop::Opacity(0.));
	assert_eq!(top_title.first(), Some(&(0., Prop::Opacity(0.))));
	assert_eq!(top_title.last(), Some(&(48., Prop::Opacity(1.))));
	let Prop::Opacity(half) = support::shown_at(&top_title, 24.) else {
		panic!("the top title's opacity is bound");
	};
	assert!(
		(0.03..0.06).contains(&half),
		"the top title is barely in at half way, as TopTitleAlphaEasing has it, not {half}"
	);
	let row = collapsing_row(&bytes);
	let height = bound(&bytes, row, Prop::Height(Length::Auto));
	assert_eq!(height.source, OFFSET);
	let at_half = support::shown_at(&height.stops, 24.);
	assert_eq!(at_half, Prop::Height(Length::Dp(24.)));
	let frames = support::frames_shown(&[&bytes], 100., [(row, at_half)]);
	let index = |node: NodeId| usize::try_from(node.0).expect("a node id fits a usize") - 1;
	assert_eq!(frames[index(bar)][3], 64. + 24.);
	let collapsed = support::frames_shown(&[&bytes], 100., [(
		row,
		support::shown_at(&height.stops, 500.),
	)]);
	assert_eq!(collapsed[index(bar)][3], 64.);
}

#[test]
fn a_lower_title_has_its_last_baseline_as_far_above_the_bar_s_bottom_as_its_kind_says_where_it_fits()
 {
	/// How far above its baseline and below it Roboto, Android's sans serif font, reaches, in parts
	/// of its size: its `hhea` ascender and descender, 1900 and 500 units of 2048.
	const ASCENT: f32 = 1900. / 2048.;
	const DESCENT: f32 = 500. / 2048.;
	// In the theme's styles no title fits under its row's top with its last baseline 24 dp, or 28
	// dp, above the row's bottom, so each is at the top: the row less the lines' heights above its
	// bottom.
	let at_the_top: [(Make, f32); 4] = [
		(|| TopAppBar::medium(TITLE), 48. - 36.),
		(
			|| TopAppBar::medium(TITLE).subtitle("Mail"),
			72. - 36. - 20.,
		),
		(|| TopAppBar::large(TITLE), 56. - 44.),
		(|| TopAppBar::large(TITLE).subtitle("Mail"), 88. - 44. - 24.),
	];
	for (make, padding) in at_the_top {
		let mut app = TestApp::with_assets(Icons);
		open(&mut app, &ScrollHandle::new(), make);
		assert_eq!(bottom_padding(&support::batch(&mut app)), padding);
	}
	let mut app = TestApp::with_assets(Icons);
	open(&mut app, &ScrollHandle::new(), || TopAppBar::medium(TITLE));
	support::batch(&mut app);
	app.update(|cx| {
		use gpui::ReadGlobal;
		let theme = Theme::global(cx).clone();
		let headline_medium = TypeStyle {
			size: px(16.),
			line_height: px(20.),
			..theme.typography.headline_medium
		};
		let typography = Typography {
			headline_medium,
			..theme.typography
		};
		Theme::set(
			Theme {
				typography,
				..theme
			},
			cx,
		);
	});
	// The host lays a line out with half of its leading above the font and half below.
	let below = 20. / 2. + 16. * (DESCENT - ASCENT) / 2.;
	let padding = bottom_padding(&support::batch(&mut app));
	assert!(
		(padding - (24. - below)).abs() < 1e-4,
		"a title that fits has its baseline 24 dp above the bar's bottom, not {}",
		padding + below
	);
}

#[test]
fn accessibility_services_read_a_bar_with_two_rows_as_one_label_of_its_title_and_subtitle() {
	let cases: [(Make, &str); 2] = [
		(|| TopAppBar::large(TITLE).subtitle("Mail"), "Inbox, Mail"),
		(|| TopAppBar::medium(TITLE), "Inbox"),
	];
	for (make, label) in cases {
		let (_, bytes, _) = shown(TopAppBarScroll::exit_until_collapsed, move |scroll| {
			make().scroll(scroll)
		});
		let props = support::props(&bytes);
		assert!(
			props[&bar_node(&bytes)].contains(&Prop::AccessibilityLabel(label)),
			"the bar is labelled {label}"
		);
		for title in titles(&bytes) {
			assert!(
				props[&title].contains(&Prop::AccessibilityHidden(true)),
				"services read neither row's title"
			);
		}
	}
	let (_, bytes, _) = shown(TopAppBarScroll::enter_always, |scroll| {
		TopAppBar::small(TITLE).scroll(scroll)
	});
	let props = support::props(&bytes);
	let [title] = titles(&bytes)[..] else {
		panic!("a small bar has one title");
	};
	assert!(!props[&title].contains(&Prop::AccessibilityHidden(true)));
	assert!(
		!props[&bar_node(&bytes)]
			.iter()
			.any(|prop| matches!(prop, Prop::AccessibilityLabel(_))),
		"services read a small bar's one title"
	);
}

#[test]
fn the_app_hears_nothing_of_the_scrolls_that_move_a_bar() {
	type PageScroll = fn(&ScrollHandle, &mut Context<TopAppBarScroll>) -> TopAppBarScroll;
	type ListScroll = fn(&ListState, &mut Context<TopAppBarScroll>) -> TopAppBarScroll;
	let page_scrolls: [PageScroll; 3] = [
		TopAppBarScroll::pinned,
		TopAppBarScroll::enter_always,
		TopAppBarScroll::exit_until_collapsed,
	];
	let list_scrolls: [ListScroll; 3] = [
		TopAppBarScroll::pinned_in_list,
		TopAppBarScroll::enter_always_in_list,
		TopAppBarScroll::exit_until_collapsed_in_list,
	];
	let kinds: [Make; 2] = [
		|| TopAppBar::small(TITLE),
		|| TopAppBar::large(TITLE).subtitle("Mail"),
	];
	for make in kinds {
		let bar = move |scroll: &Entity<TopAppBarScroll>| make().scroll(scroll);
		let over_pages = page_scrolls.map(|scroll| {
			let (_, bytes, later) = shown(scroll, bar);
			(bytes, later)
		});
		let over_lists = list_scrolls.map(|scroll| shown_in_list(scroll, bar));
		for (bytes, later) in over_pages.into_iter().chain(over_lists) {
			for batch in iter::once(&bytes).chain(&later) {
				let observed = Batch::parse(batch)
					.expect("the engine writes well-formed batches")
					.ops()
					.any(|op| matches!(op, Op::ObserveValue { .. }));
				assert!(!observed, "the app observes no value");
			}
		}
	}
}

#[test]
fn a_bar_that_enters_always_collapses_by_a_value_that_the_scrolls_move_as_far_as_it_collapses() {
	let (_, bytes, later) = shown(TopAppBarScroll::enter_always, |scroll| {
		TopAppBar::small(TITLE).scroll(scroll)
	});
	let color = bound(&bytes, bar_node(&bytes), Prop::Background(SURFACE));
	assert_eq!(color.source, OFFSET);
	assert_eq!(
		color.stops.last(),
		Some(&(1., Prop::Background(SURFACE_CONTAINER)))
	);
	let row = bound(&bytes, collapsing_row(&bytes), Prop::Height(Length::Auto));
	assert_eq!(row.source, movement(64.));
	assert_eq!(row.stops, [
		(0., Prop::Height(Length::Dp(64.))),
		(64., Prop::Height(Length::Dp(0.)))
	]);
	assert!(
		later
			.iter()
			.any(|bytes| moves(bytes, &[color.value, row.value])),
		"the page moves the value the bar makes on its first render once it is made"
	);
	let (_, bytes, _) = shown(TopAppBarScroll::enter_always, |scroll| {
		TopAppBar::large(TITLE).subtitle("Mail").scroll(scroll)
	});
	let row = bound(&bytes, collapsing_row(&bytes), Prop::Height(Length::Auto));
	assert_eq!(row.source, movement(88.));
}

#[test]
fn bars_that_enter_always_by_one_scroll_share_one_value_for_each_distance_they_collapse_by() {
	let mut app = TestApp::with_assets(Icons);
	let handle = ScrollHandle::new();
	let scroll = app.update(|cx| cx.new(|cx| TopAppBarScroll::enter_always(&handle, cx)));
	support::open(&mut app, move || {
		div()
			.relative()
			.w(px(400.))
			.h(px(800.))
			.child(
				div()
					.id("page")
					.size_full()
					.overflow_y_scroll()
					.track_scroll(&handle),
			)
			.children([
				TopAppBar::small(TITLE).scroll(&scroll),
				TopAppBar::small(TITLE).scroll(&scroll),
				TopAppBar::large(TITLE).scroll(&scroll),
			])
			.into_any_element()
	});
	let batches = app.take_batches();
	assert!(batches.len() > 1, "the app renders the bars again");
	let movements: Vec<ValueSource> = batches
		.iter()
		.flat_map(|bytes| created(bytes))
		.map(|(_, source)| source)
		.filter(|source| *source != OFFSET)
		.collect();
	assert_eq!(movements, [movement(64.), movement(56.)]);
}

#[test]
fn a_bar_over_a_list_follows_how_far_the_list_is_scrolled_from_its_top() {
	let (bytes, _) = shown_in_list(TopAppBarScroll::pinned_in_list, |scroll| {
		TopAppBar::small(TITLE).scroll(scroll)
	});
	let color = bound(&bytes, bar_node(&bytes), Prop::Background(SURFACE));
	assert_eq!(color.source, OFFSET);
	assert!(moves(&bytes, &[color.value]), "the list moves the value");

	let (bytes, later) = shown_in_list(TopAppBarScroll::enter_always_in_list, |scroll| {
		TopAppBar::small(TITLE).scroll(scroll)
	});
	let color = bound(&bytes, bar_node(&bytes), Prop::Background(SURFACE));
	assert_eq!(color.source, OFFSET);
	let row = bound(&bytes, collapsing_row(&bytes), Prop::Height(Length::Auto));
	assert_eq!(row.source, movement(64.));
	assert!(
		later
			.iter()
			.any(|bytes| moves(bytes, &[color.value, row.value])),
		"the list moves both values once the bar has made the one it collapses by"
	);

	let (bytes, _) = shown_in_list(TopAppBarScroll::exit_until_collapsed_in_list, |scroll| {
		TopAppBar::medium(TITLE).scroll(scroll)
	});
	let row = bound(&bytes, collapsing_row(&bytes), Prop::Height(Length::Auto));
	assert_eq!(row.source, OFFSET);
	let color = bound(&bytes, bar_node(&bytes), Prop::Background(SURFACE));
	assert_eq!(color.value, row.value);
	assert!(moves(&bytes, &[row.value]), "the list moves the value");
}

#[test]
fn the_navigation_icon_and_the_title_are_in_the_on_surface_color_and_actions_and_subtitle_in_its_variant()
 {
	const ON_SURFACE: Rgba = Rgba(0x1d1b_20ff);
	const ON_SURFACE_VARIANT: Rgba = Rgba(0x4945_4fff);
	let mut app = TestApp::with_assets(Icons);
	open(&mut app, &ScrollHandle::new(), || {
		TopAppBar::small(TITLE)
			.subtitle("Mail")
			.navigation_icon(back())
			.actions([search(), search()])
	});
	let bytes = support::batch(&mut app);
	let props = support::props(&bytes);
	let color = |props: &[Prop<'_>]| {
		props.iter().find_map(|prop| match prop {
			Prop::TextColor(color) => Some(*color),
			_ => None,
		})
	};
	let mut icons: Vec<(NodeId, Option<Rgba>)> = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::SvgDocument(support::ADD)))
		.map(|(node, props)| (*node, color(props)))
		.collect();
	icons.sort_by_key(|(node, _)| *node);
	assert_eq!(
		icons
			.into_iter()
			.map(|(_, color)| color)
			.collect::<Vec<_>>(),
		[
			Some(ON_SURFACE),
			Some(ON_SURFACE_VARIANT),
			Some(ON_SURFACE_VARIANT)
		],
		"the navigation icon, then the two actions"
	);
	let text = |text: &str| {
		props
			.values()
			.find(|props| props.contains(&Prop::Text(text)))
			.and_then(|props| color(props))
	};
	assert_eq!([text(TITLE), text("Mail")], [
		Some(ON_SURFACE),
		Some(ON_SURFACE_VARIANT)
	]);
}

#[test]
fn a_centered_title_is_centered_across_the_bar_as_far_as_the_icons_leave_room() {
	fn title_x(bar: impl Fn() -> TopAppBar + 'static, text_width: f32) -> f32 {
		let mut app = TestApp::with_assets(Icons);
		open(&mut app, &ScrollHandle::new(), bar);
		let bytes = support::batch(&mut app);
		frame(&bytes, titles(&bytes)[0], text_width)[0]
	}
	let start = || {
		TopAppBar::small(TITLE)
			.navigation_icon(back())
			.action(search())
	};
	assert_eq!(title_x(start, 100.), 52., "after the navigation icon");
	assert_eq!(
		title_x(|| TopAppBar::small(TITLE), 100.),
		12.,
		"after the title inset"
	);
	let centered = move || start().centered();
	// The title with its padding is 108 dp wide, in the middle of 400.
	assert_eq!(title_x(centered, 100.), 146.);
	// One 300 dp wide does not fit between the icons, which are 52 dp wide at each end.
	assert_eq!(title_x(centered, 300.), 52.);
	// One 208 dp wide with its padding ends 4 dp into two actions in the middle, so it moves left.
	let two = move || centered().action(search());
	assert_eq!(title_x(two, 200.), 92.);
}

#[test]
fn custom_icons_and_title_take_the_colors_of_those_they_replace_and_the_bar_its_title_as_its_label()
{
	const ON_SURFACE: Rgba = Rgba(0x1d1b_20ff);
	const ON_SURFACE_VARIANT: Rgba = Rgba(0x4945_4fff);
	let custom = || BarAction::custom(svg().path("add.svg").size(px(24.)));
	let (_, bytes, _) = shown(TopAppBarScroll::exit_until_collapsed, move |scroll| {
		TopAppBar::medium(TITLE)
			.navigation_icon(custom())
			.action(custom())
			.title_content(|| "Custom")
			.scroll(scroll)
	});
	let props = support::props(&bytes);
	let color = |props: &Vec<Prop<'_>>| {
		props.iter().find_map(|prop| match prop {
			Prop::TextColor(color) => Some(*color),
			_ => None,
		})
	};
	let mut icons: Vec<(NodeId, Option<Rgba>)> = props
		.iter()
		.filter(|(_, props)| props.contains(&Prop::SvgDocument(support::ADD)))
		.map(|(node, props)| (*node, color(props)))
		.collect();
	icons.sort_by_key(|(node, _)| *node);
	let icons: Vec<Option<Rgba>> = icons.into_iter().map(|(_, color)| color).collect();
	assert_eq!(icons, [Some(ON_SURFACE), Some(ON_SURFACE_VARIANT)]);
	let titles: Vec<Option<Rgba>> = props
		.values()
		.filter(|props| props.contains(&Prop::Text("Custom")))
		.map(color)
		.collect();
	assert_eq!(titles, [Some(ON_SURFACE); 2], "the content is in both rows");
	assert!(
		!props
			.values()
			.any(|props| props.contains(&Prop::Text(TITLE))),
		"the title's text is not drawn"
	);
	assert!(props[&bar_node(&bytes)].contains(&Prop::AccessibilityLabel(TITLE)));
}

#[test]
fn the_app_s_safe_area_sides_pad_the_bar_s_rows_in_place_of_its_top_left_and_right() {
	let bytes = support::shown(|| TopAppBar::small(TITLE));
	assert_eq!(support::safe_area_paddings(&bytes), [Sides::TOP
		| Sides::RIGHT
		| Sides::LEFT]);
	let bytes = support::shown(|| TopAppBar::medium(TITLE).safe_area_sides(Sides::LEFT));
	assert_eq!(support::safe_area_paddings(&bytes), [Sides::LEFT]);
}
