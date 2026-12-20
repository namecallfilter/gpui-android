//! A fixed tab row shares its width among its tabs and is as tall as its tallest, with Compose's
//! geometry for each kind of tab, and a scrollable row places them 52 dp from its ends, each at
//! least 90 dp wide, and glides to have the selected tab in its middle. A row draws a divider along
//! its bottom and an indicator over it, under the selected tab, which slides to a tab that becomes
//! selected with the theme's default spatial motion, as wide as a primary tab's content from the
//! first frame. A tab is in its row's content color unless the app gives it colors of its
//! own, tells accessibility services it is a tab of the row's selectable group and whether it is
//! selected, and tells the app when it is clicked unless it is disabled.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::android::{Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{App, bounds, div, point, px, rgb, size, svg};
use gpui_android_components::{Tab, TabRow};
use gpui_android_layout::{LayoutTree, Size};
use gpui_android_wire::{Batch, DefiniteLength, FrameId, Length, Op, Prop, PropChange, Rgba};

use crate::support::{self, Icons};

const WIDTH: f32 = 360.;

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const ON_SURFACE: Rgba = Rgba(0x1d1b_20ff);

struct Shown {
	app: TestApp,
	batches: Vec<Vec<u8>>,
}

impl Shown {
	fn new<E: IntoElement>(build: impl Fn() -> E + 'static) -> Self {
		Self::in_environment(build, Environment::default())
	}

	fn in_environment<E: IntoElement>(
		build: impl Fn() -> E + 'static, environment: Environment,
	) -> Self {
		let mut app = TestApp::with_assets(Icons);
		support::open(&mut app, move || {
			div().w(px(WIDTH)).child(build()).into_any_element()
		});
		app.environment_changed(environment);
		let batches = app.take_batches();
		Self { app, batches }
	}

	fn take(&mut self) {
		self.batches.extend(self.app.take_batches());
	}

	fn props(&self) -> Vec<(NodeId, Vec<Prop<'_>>)> {
		let mut nodes: BTreeMap<NodeId, Vec<Prop<'_>>> = BTreeMap::new();
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				let Op::SetProps { node, props } = op else {
					continue;
				};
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
		}
		nodes.into_iter().collect()
	}

	fn with(&self, prop: &Prop<'_>) -> Vec<(NodeId, Vec<Prop<'_>>)> {
		self.props()
			.into_iter()
			.filter(|(_, props)| props.contains(prop))
			.collect()
	}

	fn tabs(&self) -> Vec<NodeId> {
		let tab = Prop::AccessibilityRole(Some(Role::Tab));
		self.with(&tab).into_iter().map(|(node, _)| node).collect()
	}

	fn children(&self, node: NodeId) -> Vec<NodeId> {
		let ops = self.batches.iter().flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		});
		support::children(ops)
			.remove(&node)
			.expect("the batches put children in the node")
	}

	fn reporting(&self) -> Vec<NodeId> {
		let reporting = self.with(&Prop::ReportsLayout(true));
		reporting.into_iter().map(|(node, _)| node).collect()
	}

	fn lay_out(&mut self, node: NodeId, width: f32) {
		let frame = bounds(point(px(0.), px(0.)), size(px(width), px(48.)));
		self.app.laid_out(node, frame);
		self.take();
	}

	fn lay_out_scrollable(&mut self, viewport: f32, tabs: &[f32]) -> NodeId {
		let reporting = self.reporting();
		let (&scroller, rest) = reporting
			.split_first()
			.expect("the row's box that scrolls reports its layout");
		self.lay_out(scroller, viewport);
		assert_eq!(rest.len(), tabs.len(), "each tab reports its layout");
		for (&tab, &width) in rest.iter().zip(tabs) {
			self.lay_out(tab, width);
		}
		scroller
	}

	fn glides(&self) -> Vec<(NodeId, f32)> {
		let ops = self.batches.iter().flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		});
		ops.filter_map(|op| match op {
			Op::AnimateScrollTo {
				node, x, timing, ..
			} => {
				assert_eq!(
					(timing.stiffness, timing.damping_ratio),
					(380., 0.8),
					"the row glides with the theme's default spatial motion"
				);
				Some((node, x))
			}
			_ => None,
		})
		.collect()
	}

	fn frames(&self, text: (f32, f32)) -> Vec<[f32; 4]> {
		self.laid_out(text).0
	}

	fn laid_out(&self, text: (f32, f32)) -> (Vec<[f32; 4]>, Vec<(NodeId, Prop<'static>)>) {
		let mut tree = LayoutTree::new(1.);
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			tree.apply(&batch)
				.expect("the engine sends a well-formed tree");
		}
		let screen = Size {
			width: Some(400.),
			height: Some(800.),
		};
		let lengths = support::lay_out(&mut tree, screen, |_, _| Size {
			width: text.0,
			height: text.1,
		});
		let mut frames: Vec<_> = tree.frames().collect();
		frames.sort_by_key(|(node, _)| *node);
		let frames = frames
			.into_iter()
			.skip(1)
			.map(|(_, frame)| [frame.x, frame.y, frame.width, frame.height])
			.collect();
		(frames, lengths)
	}

	fn followed(&self, node: NodeId) -> FrameId {
		let props = self.props();
		let (_, props) = props
			.iter()
			.find(|(each, _)| *each == node)
			.expect("the batches set props of the node");
		let lengths = props.iter().find_map(|prop| match prop {
			Prop::FrameLengths(lengths) => lengths.iter().next(),
			_ => None,
		});
		lengths
			.expect("a prop of the node takes its length from a frame")
			.frame
	}

	fn tracking(&self, frame: FrameId) -> Vec<NodeId> {
		self.with(&Prop::TrackedFrame(Some(frame)))
			.into_iter()
			.map(|(node, _)| node)
			.collect()
	}
}

fn tabs(labels: &'static [&'static str]) -> impl Iterator<Item = Tab> {
	labels
		.iter()
		.map(|&label| Tab::new(label, label).on_click(|_, _, _| {}))
}

#[test]
fn a_row_shares_its_width_among_its_tabs_and_centers_each_tab_s_text_in_it_48_dp_tall() {
	let shown = Shown::new(|| TabRow::primary("row", 0).tabs(tabs(&["One", "Two", "Three"])));
	assert_eq!(shown.frames((30., 20.)), [
		[0., 0., 360., 48.],
		// The row and the box it lays its tabs out in, then each tab, its content and its text.
		[0., 0., 360., 48.],
		[0., 0., 360., 48.],
		[0., 0., 120., 48.],
		[45., 0., 30., 48.],
		[0., 14., 30., 20.],
		[120., 0., 120., 48.],
		[45., 0., 30., 48.],
		[0., 14., 30., 20.],
		[240., 0., 120., 48.],
		[45., 0., 30., 48.],
		[0., 14., 30., 20.],
		// The divider, the indicator's place under the first tab, and its bar as wide as the tab's
		// content in the place's middle.
		[0., 47., 360., 1.],
		[0., 45., 120., 3.],
		[45., 0., 30., 3.],
	]);
}

#[test]
fn a_tab_with_an_icon_is_72_dp_tall_with_the_icon_above_its_text_where_upstream_s_baselines_put_them()
 {
	let shown = Shown::new(|| {
		TabRow::secondary("row", 0)
			.tab(Tab::new("one", "One").icon(svg().path("add.svg")))
			.tab(Tab::new("two", "Two"))
	});
	let frames = shown.frames((30., 20.));
	// The tab, its content, its icon 11 dp from its top and its text 12 dp above its bottom.
	assert_eq!(frames[3..7], [
		[0., 0., 180., 72.],
		[75., 0., 30., 72.],
		[3., 11., 24., 24.],
		[0., 40., 30., 20.],
	]);
	// The other tab is as tall, with its content in its middle.
	assert_eq!(frames[7..9], [[180., 0., 180., 72.], [75., 12., 30., 48.]]);
}

#[test]
fn a_tab_with_an_icon_grows_with_the_font_scale_as_upstream_s_does() {
	let shown = Shown::in_environment(
		|| TabRow::primary("row", 0).tab(Tab::new("one", "One").icon(svg().path("add.svg"))),
		{
			let mut environment = Environment::default();
			environment.font_scale = 2.;
			environment
		},
	);
	// Its line is 40 dp tall: the tab is as tall as the icon, the text and 40 dp, with its text
	// 6.6 dp above its bottom and the icon 10.4 dp above that.
	assert_eq!(shown.frames((30., 40.))[3..7], [
		[0., 0., 360., 104.],
		[165., 0., 30., 104.],
		[3., 23., 24., 24.],
		[0., 57., 30., 40.],
	]);
}

#[test]
fn a_leading_icon_tab_is_48_dp_tall_with_its_icon_8_dp_before_its_text_in_its_middle() {
	let shown = Shown::new(|| {
		TabRow::primary("row", 0).tab(Tab::leading_icon("one", "One", svg().path("add.svg")))
	});
	assert_eq!(shown.frames((30., 20.))[3..7], [
		[0., 0., 360., 48.],
		[149., 12., 62., 24.],
		[0., 0., 24., 24.],
		[32., 2., 30., 20.],
	]);
}

#[test]
fn a_primary_row_s_indicator_is_as_wide_as_the_selected_tab_s_content_from_the_first_frame() {
	let selected = Rc::new(Cell::new(0));
	let mut shown = Shown::new({
		let selected = Rc::clone(&selected);
		move || {
			let tabs = ["One", "Two", "Three"]
				.into_iter()
				.enumerate()
				.map(|(index, label)| {
					let selected = Rc::clone(&selected);
					Tab::new(label, label).on_click(move |_, _, _| selected.set(index))
				});
			TabRow::primary("row", selected.get()).tabs(tabs)
		}
	});
	let indicator = shown.with(&Prop::TranslateX(DefiniteLength::Fraction(0.)));
	let (_, indicator) = indicator
		.first()
		.expect("the indicator is under the first tab");
	assert!(indicator.contains(&Prop::Width(Length::Fraction(1. / 3.))));
	// The indicator is 3 dp tall, with rounded ends, under the middle of the first tab, as wide as
	// its content and at least 24 dp.
	let frames = shown.frames((30., 20.));
	assert_eq!(frames[13..], [[0., 45., 120., 3.], [45., 0., 30., 3.]]);
	assert_eq!(shown.frames((10., 20.))[14], [48., 0., 24., 3.]);
	let bars = shown.with(&Prop::Background(PRIMARY));
	let (bar, props) = bars.last().expect("the indicator is in the primary color");
	assert!(props.contains(&Prop::TopLeftRadius(1.5)), "{props:?}");
	let followed = shown.followed(*bar);
	let first = shown.children(shown.tabs()[0])[0];
	assert_eq!(
		shown.tracking(followed),
		[first],
		"the bar follows the first tab's content"
	);

	// It slides to the third tab, and its bar follows that tab's content.
	shown.app.click(shown.tabs()[2]);
	shown.app.update(App::refresh_windows);
	shown.take();
	let props = shown.props();
	let (_, indicator) = &props[props.len() - 2];
	assert!(indicator.contains(&Prop::TranslateX(DefiniteLength::Fraction(2.))));
	assert_eq!(
		transitions(indicator),
		spring(&["TranslateX", "TranslateY"])
	);
	let (_, bar) = &props[props.len() - 1];
	assert_eq!(transitions(bar), spring(&["Width", "Height"]));
	let third = shown.children(shown.tabs()[2])[0];
	assert_eq!(
		shown.tracking(followed),
		[third],
		"the bar follows the third tab's content"
	);
}

fn transitions(props: &[Prop<'_>]) -> String {
	let mut transitions = props.iter().filter_map(|prop| match prop {
		Prop::Transitions(transitions) => Some(format!("{transitions:?}")),
		_ => None,
	});
	transitions.next().expect("the node has transitions")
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
	format!("[{}]", each.join(", "))
}

#[test]
fn a_secondary_row_s_indicator_is_as_wide_as_the_selected_tab_and_under_it_at_once() {
	let shown = Shown::new(|| TabRow::secondary("row", 1).tabs(tabs(&["One", "Two", "Three"])));
	assert!(
		shown.with(&Prop::ReportsLayout(true)).is_empty(),
		"a secondary row needs no layout"
	);
	let props = shown.props();
	let (_, indicator) = props.last().expect("the row has an indicator");
	for prop in [
		Prop::Background(PRIMARY),
		Prop::Width(Length::Fraction(1. / 3.)),
		Prop::TranslateX(DefiniteLength::Fraction(1.)),
	] {
		assert!(
			indicator.contains(&prop),
			"{prop:?} is not in {indicator:?}"
		);
	}
	assert_eq!(shown.frames((30., 20.))[13], [0., 45., 120., 3.]);
}

#[test]
fn the_app_s_padding_insets_the_row_s_tabs_divider_and_indicator_together() {
	let shown = Shown::new(|| {
		TabRow::secondary("row", 0)
			.px(px(30.))
			.tabs(tabs(&["One", "Two", "Three"]))
	});
	let frames = shown.frames((30., 20.));
	assert_eq!(frames[1..4], [[0., 0., 360., 48.], [30., 0., 300., 48.], [
		0., 0., 100., 48.
	]]);
	// The divider, and the indicator under the first tab.
	assert_eq!(frames[12..], [[0., 47., 300., 1.], [0., 45., 100., 3.]]);
}

#[test]
fn a_row_with_no_tab_at_its_selected_place_selects_none_and_shows_no_indicator() {
	let shown = Shown::new(|| TabRow::secondary("row", 2).tabs(tabs(&["One", "Two"])));
	let selected = shown.with(&Prop::Selected(Some(true)));
	assert!(selected.is_empty(), "no tab is selected: {selected:?}");
	let indicators = shown.with(&Prop::Background(PRIMARY));
	assert!(
		indicators.is_empty(),
		"no indicator is shown: {indicators:?}"
	);
}

#[test]
fn a_tab_is_in_its_row_s_content_color_unless_the_app_gives_it_colors_of_its_own() {
	let texts = |shown: &Shown| -> Vec<Rgba> {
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
	let primary = Shown::new(|| TabRow::primary("row", 0).tabs(tabs(&["One", "Two"])));
	assert_eq!(texts(&primary), [PRIMARY, PRIMARY]);
	let secondary = Shown::new(|| TabRow::secondary("row", 0).tabs(tabs(&["One", "Two"])));
	assert_eq!(texts(&secondary), [ON_SURFACE, ON_SURFACE]);
	// A tab without an unselected color is in its selected one either way, and ripples in it.
	let red = Rgba(0xff00_00ff);
	let blue = Rgba(0x0000_ffff);
	let colored = Shown::new(|| {
		TabRow::primary("row", 1).tabs(tabs(&["One", "Two"]).map(|tab| {
			tab.icon(svg().path("add.svg"))
				.selected_content_color(rgb(0xff_0000))
				.unselected_content_color(rgb(0x00_00ff))
		}))
	});
	assert_eq!(texts(&colored), [blue, blue, red, red]);
	let ripples = colored.with(&Prop::Ripple(Some(Rgba(0xff00_001a))));
	assert_eq!(ripples.len(), 2, "each tab ripples in its selected color");
	let only_selected = Shown::new(|| {
		TabRow::primary("row", 1)
			.tabs(tabs(&["One", "Two"]).map(|tab| tab.selected_content_color(rgb(0xff_0000))))
	});
	assert_eq!(texts(&only_selected), [red, red]);
}

#[test]
fn a_tab_is_a_tab_of_its_row_s_group_to_accessibility_services_and_a_disabled_one_takes_no_clicks()
{
	let clicks = Rc::new(Cell::new(0));
	let mut shown = Shown::new({
		let clicks = Rc::clone(&clicks);
		move || {
			let tab = |id: &'static str| {
				let clicks = Rc::clone(&clicks);
				Tab::new(id, id).on_click(move |_, _, _| clicks.set(clicks.get() + 1))
			};
			TabRow::primary("row", 1).tabs([tab("one"), tab("two"), tab("three").disabled(true)])
		}
	});
	let props = shown.props();
	let tabs = shown.tabs();
	assert_eq!(tabs.len(), 3);
	let of = |tab: NodeId| {
		&props
			.iter()
			.find(|(node, _)| *node == tab)
			.expect("a tab")
			.1
	};
	assert!(
		of(tabs[0]).contains(&Prop::Selected(Some(false))),
		"a tab that is not selected can be"
	);
	assert!(of(tabs[1]).contains(&Prop::Selected(Some(true))));
	let groups = shown.with(&Prop::SelectableGroup(true));
	let [(group, _)] = groups.as_slice() else {
		panic!("the row is one selectable group: {groups:?}");
	};
	let items: Vec<NodeId> = shown
		.children(*group)
		.into_iter()
		.filter(|node| tabs.contains(node))
		.collect();
	assert_eq!(items, tabs, "whose items are the tabs");
	let disabled = of(tabs[2]);
	assert!(disabled.contains(&Prop::Disabled(true)));
	assert!(
		!disabled
			.iter()
			.any(|prop| matches!(prop, Prop::Clickable(_) | Prop::Ripple(_))),
		"a disabled tab is not pressed and takes no clicks: {disabled:?}"
	);

	shown.app.click(tabs[1]);
	shown.app.click(tabs[0]);
	assert_eq!(
		clicks.get(),
		2,
		"a tab is clicked whether or not it is selected"
	);
}

#[test]
fn two_primary_rows_with_tabs_of_the_same_ids_follow_the_content_of_their_own_tabs() {
	let shown = Shown::new(|| {
		div()
			.child(TabRow::primary("first", 0).tabs(tabs(&["One", "Two"])))
			.child(TabRow::primary("second", 0).tabs(tabs(&["One", "Two"])))
	});
	let bars = shown.with(&Prop::Background(PRIMARY));
	let followed: Vec<FrameId> = bars.iter().map(|(bar, _)| shown.followed(*bar)).collect();
	let tabs = shown.tabs();
	for (frame, tab) in followed.iter().zip([tabs[0], tabs[2]]) {
		assert_eq!(
			shown.tracking(*frame),
			[shown.children(tab)[0]],
			"each row's bar follows the content of its own selected tab"
		);
	}
	assert_ne!(followed[0], followed[1]);
}

#[test]
fn a_scrollable_row_places_its_tabs_52_dp_from_its_start_each_as_wide_as_its_content_and_16_dp_each_side_and_at_least_90_dp()
 {
	let shown = Shown::new(|| TabRow::primary_scrollable("row", 0).tabs(tabs(&["One", "Two"])));
	assert_eq!(shown.frames((30., 20.)), [
		[0., 0., 360., 48.],
		// The row, the box with the divider over which the tabs scroll, then each tab, its content and
		// its text.
		[0., 0., 360., 48.],
		[0., 0., 360., 48.],
		[0., 47., 360., 1.],
		[0., 0., 360., 48.],
		[52., 0., 90., 48.],
		[30., 0., 30., 48.],
		[0., 14., 30., 20.],
		[142., 0., 90., 48.],
		[30., 0., 30., 48.],
		[0., 14., 30., 20.],
		// The indicator, as wide as the first tab, and its bar.
		[0., 45., 90., 3.],
		[30., 0., 30., 3.],
	]);
	let wide = shown.frames((100., 20.));
	assert_eq!(wide[5], [52., 0., 132., 48.]);
	assert_eq!(wide[8], [184., 0., 132., 48.]);
}

#[test]
fn a_scrollable_row_glides_to_have_the_selected_tab_in_its_middle_once_laid_out_and_whenever_another_is_selected()
 {
	let selected = Rc::new(Cell::new(3));
	let mut shown = Shown::new({
		let selected = Rc::clone(&selected);
		move || {
			let tabs =
				["1", "2", "3", "4", "5", "6"]
					.into_iter()
					.enumerate()
					.map(|(index, label)| {
						let selected = Rc::clone(&selected);
						Tab::new(label, label).on_click(move |_, _, _| selected.set(index))
					});
			TabRow::secondary_scrollable("row", selected.get()).tabs(tabs)
		}
	});
	assert_eq!(
		shown.glides(),
		[],
		"the row waits for the host to lay it out"
	);

	let scroller = shown.lay_out_scrollable(360., &[90.; 6]);
	// The fourth tab's middle is 52 + 3 * 90 + 45 = 367 dp from the row's start, 187 dp past the
	// middle of the row.
	assert_eq!(shown.glides(), [(scroller, 187.)]);
	shown.app.update(App::refresh_windows);
	shown.take();
	assert_eq!(
		shown.glides().len(),
		1,
		"the row glides once for each tab selected"
	);

	// The host says the row is where it glided, and then says nothing more: the row glides to each
	// tab selected whatever the host last said, as a glide can be on its way elsewhere. The host
	// holds the row within its ends.
	shown.app.scroll(scroller, 187., 0.);
	for (tab, offset) in [(5, 367.), (3, 187.), (0, -83.)] {
		shown.app.click(shown.tabs()[tab]);
		shown.app.update(App::refresh_windows);
		shown.take();
		assert_eq!(shown.glides().last(), Some(&(scroller, offset)));
	}
	assert_eq!(shown.glides().len(), 4);
}

#[test]
fn a_scrollable_row_that_takes_another_s_place_has_views_of_its_own_for_the_host_to_lay_out() {
	let which = Rc::new(Cell::new("one"));
	let mut shown = Shown::new({
		let which = Rc::clone(&which);
		move || TabRow::secondary_scrollable(which.get(), 0).tabs(tabs(&["One", "Two"]))
	});
	let before = shown.reporting();

	which.set("two");
	shown.batches.clear();
	shown.app.update(App::refresh_windows);
	shown.take();
	let after = shown.reporting();
	assert_eq!(
		after.len(),
		3,
		"the box that scrolls and each tab report their layout"
	);
	assert!(
		after.iter().all(|node| !before.contains(node)),
		"{after:?} are new, not {before:?}"
	);
}

#[test]
fn a_tab_added_after_the_selected_one_keeps_the_indicator_under_that_one() {
	let count = Rc::new(Cell::new(2));
	let mut shown = Shown::new({
		let count = Rc::clone(&count);
		move || {
			TabRow::secondary_scrollable("row", 1)
				.tabs(tabs(&["One", "Two", "Three"]).take(count.get()))
		}
	});
	let scroller = shown.lay_out_scrollable(360., &[90.; 2]);
	assert_eq!(
		shown.children(scroller).len(),
		3,
		"the two tabs and the indicator"
	);

	count.set(3);
	shown.app.update(App::refresh_windows);
	shown.take();
	assert_eq!(
		shown.children(scroller).len(),
		4,
		"the three tabs and the indicator"
	);
}

#[test]
fn a_scrollable_row_s_indicator_is_under_the_selected_tab_from_the_first_frame() {
	let primary =
		Shown::new(|| TabRow::primary_scrollable("row", 1).tabs(tabs(&["One", "Two", "Three"])));
	let (frames, lengths) = primary.laid_out((88., 20.));
	// The indicator is as wide as the second tab, which starts 52 + 120 dp into the row, and its
	// bar as wide as the tab's content in its middle, with rounded ends.
	assert_eq!(frames[frames.len() - 2..], [[0., 45., 120., 3.], [
		16., 0., 88., 3.
	]]);
	let props = primary.props();
	let (indicator, props) = &props[props.len() - 2];
	assert!(lengths.contains(&(*indicator, Prop::TranslateX(DefiniteLength::Dp(172.)))));
	assert_eq!(
		transitions(props),
		spring(&["TranslateX", "TranslateY", "Width", "Height"])
	);
	let bars = primary.with(&Prop::Background(PRIMARY));
	let (bar_node, bar) = bars.last().expect("the indicator is in the primary color");
	assert!(bar.contains(&Prop::TopLeftRadius(1.5)), "{bar:?}");
	let second = primary.tabs()[1];
	assert_eq!(
		primary.tracking(primary.followed(*indicator)),
		[second],
		"the indicator follows the selected tab"
	);
	assert_eq!(
		primary.tracking(primary.followed(*bar_node)),
		[primary.children(second)[0]],
		"the bar follows the selected tab's content"
	);

	let secondary =
		Shown::new(|| TabRow::secondary_scrollable("row", 1).tabs(tabs(&["One", "Two", "Three"])));
	let (frames, lengths) = secondary.laid_out((30., 20.));
	assert_eq!(frames.last(), Some(&[0., 45., 90., 3.]));
	let props = secondary.props();
	let (indicator, props) = props.last().expect("the row has an indicator");
	assert!(lengths.contains(&(*indicator, Prop::TranslateX(DefiniteLength::Dp(142.)))));
	assert!(props.contains(&Prop::Background(PRIMARY)), "{props:?}");
}
