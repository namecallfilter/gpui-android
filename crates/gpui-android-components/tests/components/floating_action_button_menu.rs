//! A FAB menu is its items over its button with Compose's spaces, its items at the side it is given.
//! Its items appear one after another from the bottom as a value the host moves with the theme's
//! slow effects motion passes them while the menu is expanded, each growing from that side as it
//! fades in, and go the same way, from the top, when it is not, leaving once they are all gone. An
//! item is its icon and its text in a pill in the primary container color, and runs its handler
//! when it is clicked.
//!
//! A toggleable FAB moves from its unchecked look, a square of its size in the primary container
//! color, to its checked one, a 56 dp circle in the primary color, on a value the host moves with
//! the theme's fast spatial motion, swapping its icons halfway. It is told its label and whether it
//! is checked, and tells the app the state it is to have when it is clicked.

use std::cell::Cell;
use std::rc::Rc;

use gpui::android::{NodeId, Settled, TestApp};
use gpui::prelude::*;
use gpui::{App, Svg, div, px, svg};
use gpui_android_components::{
	FloatingActionButtonMenu, FloatingActionButtonMenuItem, HorizontalAlignment,
	ToggleFloatingActionButton,
};
use gpui_android_wire::{
	Batch, DefiniteLength, Length, Mapping, Op, Prop, PropChange, PropId, Rgba, Timing, Toggled,
	ValueId, ValueSource,
};

use crate::support::{self, ADD, Icons, Stops, animations, frames, spring};

const PRIMARY: Rgba = Rgba(0x6750_a4ff);
const ON_PRIMARY: Rgba = Rgba(0xffff_ffff);
const PRIMARY_CONTAINER: Rgba = Rgba(0xeadd_ffff);
const ON_PRIMARY_CONTAINER: Rgba = Rgba(0x2100_5dff);
/// `OnPrimaryContainer` at 10%.
const RIPPLE: Rgba = Rgba(0x2100_5d1a);

const SLOW_EFFECTS: Timing = spring(800., 1.);

const FAST_SPATIAL: Timing = spring(800., 0.6);

fn add() -> Svg {
	svg().path("add.svg")
}

fn item(text: &'static str) -> FloatingActionButtonMenuItem {
	FloatingActionButtonMenuItem::new(text, text, add())
}

fn menu(expanded: bool, alignment: HorizontalAlignment) -> FloatingActionButtonMenu {
	FloatingActionButtonMenu::new("menu", expanded, div().size(px(56.)))
		.horizontal_alignment(alignment)
		.items(["Share", "Edit", "Delete"].map(item))
}

fn opened<E: IntoElement>(build: impl Fn() -> E + 'static) -> TestApp {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || build().into_any_element());
	app
}

fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	support::batch(&mut opened(build))
}

fn created(bytes: &[u8]) -> Vec<(ValueId, f32, ValueSource)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let created = batch.ops().filter_map(|op| match op {
		Op::CreateValue {
			value,
			number,
			source,
		} => Some((value, number, source)),
		_ => None,
	});
	created.collect()
}

fn observed(bytes: &[u8]) -> Vec<(ValueId, bool)> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let observed = batch.ops().filter_map(|op| match op {
		Op::ObserveValue { value, observed } => Some((value, observed)),
		_ => None,
	});
	observed.collect()
}

fn hides(bytes: &[u8]) -> Vec<bool> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut hides = Vec::new();
	for op in batch.ops() {
		if let Op::SetProps { props, .. } = op {
			hides.extend(props.filter_map(|change| match change {
				PropChange::Set(Prop::Hidden(hidden)) => Some(hidden),
				PropChange::Reset(PropId::Hidden) => Some(false),
				_ => None,
			}));
		}
	}
	hides
}

fn made(bytes: &[u8]) -> (usize, usize) {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let created = batch
		.ops()
		.filter(|op| matches!(op, Op::Create { .. }))
		.count();
	(created, deleted(bytes))
}

fn deleted(bytes: &[u8]) -> usize {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	batch
		.ops()
		.filter(|op| matches!(op, Op::Delete { .. }))
		.count()
}

type Make = fn(&'static str, &'static str, bool, Svg, Svg) -> ToggleFloatingActionButton;

fn stops(bytes: &[u8]) -> Vec<(NodeId, Stops<'_>)> {
	let mut bound: Vec<(NodeId, Stops<'_>)> = support::bindings(bytes)
		.into_iter()
		.map(|(node, binding)| {
			let Mapping::Stops(stops) = binding.mapping else {
				panic!("each prop is bound through stops: {binding:?}");
			};
			(node, stops.iter().collect())
		})
		.collect();
	bound.sort_by_key(|(node, _)| *node);
	bound
}

fn item_stops(bytes: &[u8]) -> Vec<Vec<Stops<'_>>> {
	let mut nodes: Vec<(NodeId, Vec<Stops<'_>>)> = Vec::new();
	for (node, stops) in stops(bytes) {
		match nodes.last_mut() {
			Some((last, bound)) if *last == node => bound.push(stops),
			_ => nodes.push((node, vec![stops])),
		}
	}
	let bound: Vec<Vec<Stops<'_>>> = nodes.into_iter().map(|(_, bound)| bound).collect();
	let (items, _) = bound.as_chunks::<3>();
	items.iter().map(|item| item.concat()).collect()
}

fn across(fraction: f32) -> Prop<'static> {
	Prop::TranslateX(DefiniteLength::Fraction(fraction))
}

#[test]
fn an_expanded_menu_is_its_items_over_its_button_at_its_end_with_compose_s_spaces() {
	let bytes = shown(|| menu(true, HorizontalAlignment::End));
	// An item is 24 dp, its icon, 8 dp, its text, 40 dp wide here, and 24 dp across.
	let item = |y: f32| {
		[
			[0., y, 120., 56.],
			[0., 0., 120., 56.],
			[0., 0., 120., 56.],
			[24., 16., 24., 24.],
			[56., 18., 40., 20.],
		]
	};
	let mut expected = vec![[0., 0., 152., 256.], [0., 0., 152., 256.], [
		16., 0., 120., 176.,
	]];
	expected.extend([0., 60., 120.].into_iter().flat_map(item));
	expected.push([80., 184., 56., 56.]);
	assert_eq!(frames(&bytes, 40.), expected);
}

#[test]
fn a_menu_s_button_is_at_the_side_of_its_items_it_is_given() {
	let placed = |alignment| frames(&shown(move || menu(true, alignment)), 40.)[18][0];
	assert_eq!(placed(HorizontalAlignment::Start), 16.);
	assert_eq!(placed(HorizontalAlignment::Center), 48.);
	assert_eq!(placed(HorizontalAlignment::End), 80.);
}

#[test]
fn a_menu_that_is_not_expanded_shows_its_button_alone_as_wide_as_its_items_in_the_app_s_style() {
	let bytes = shown(|| menu(false, HorizontalAlignment::End).mt(px(8.)));
	let frames = frames(&bytes, 40.);
	assert_eq!(frames[..3], [[0., 8., 152., 72.], [0., 0., 152., 72.], [
		16., 0., 120., 0.
	]]);
	assert_eq!(frames[18], [80., 0., 56., 56.]);
	assert_eq!(hides(&bytes), [true], "the items' column is hidden");
}

#[test]
fn an_item_is_its_icon_and_its_text_in_a_pill_in_the_primary_container_color() {
	let bytes = shown(|| menu(true, HorizontalAlignment::End));
	let nodes = support::props(&bytes);
	let share = nodes
		.values()
		.find(|props| {
			props
				.iter()
				.any(|prop| matches!(prop, Prop::Text(text) if *text == "Share"))
		})
		.expect("a node shows the first item's text");
	for prop in [
		Prop::TextColor(ON_PRIMARY_CONTAINER),
		Prop::FontWeight(500.),
		Prop::LineHeight(1.5),
	] {
		assert!(share.contains(&prop), "{prop:?} in {share:?}");
	}
	let pills: Vec<&Vec<Prop<'_>>> = nodes
		.values()
		.filter(|props| props.contains(&Prop::Background(PRIMARY_CONTAINER)))
		.collect();
	assert_eq!(
		pills.len(),
		3,
		"each item is a pill in the primary container color"
	);
	for pill in pills {
		for prop in [Prop::Clickable(true), Prop::Ripple(Some(RIPPLE))] {
			assert!(pill.contains(&prop), "{prop:?} in {pill:?}");
		}
		let set = format!("{pill:?}");
		assert!(
			set.contains("OverflowX(Hidden), OverflowY(Hidden)"),
			"{set}"
		);
	}
	let icons = nodes
		.values()
		.filter(|props| props.contains(&Prop::SvgDocument(ADD)));
	for icon in icons {
		assert!(
			icon.contains(&Prop::TextColor(ON_PRIMARY_CONTAINER)),
			"the icon is in on_primary_container: {icon:?}"
		);
	}
}

#[test]
fn each_item_appears_from_the_end_as_the_menu_s_value_passes_it_from_the_bottom() {
	let bytes = shown(|| menu(true, HorizontalAlignment::End));
	assert_eq!(created(&bytes)[..], [(ValueId(0), 3., ValueSource::Free)]);
	assert!(
		support::bindings(&bytes)
			.iter()
			.all(|(_, binding)| binding.value == ValueId(0)),
		"each item's props are bound to the menu's value"
	);
	let items = item_stops(&bytes);
	let expected = |under: f32| {
		let over = under + 1.;
		vec![
			vec![(under, Prop::Opacity(0.)), (over, Prop::Opacity(1.))],
			vec![(under, across(1.)), (over, across(0.))],
			vec![(under, across(-1.)), (over, across(0.))],
			vec![(under, across(0.)), (over, across(0.))],
		]
	};
	assert_eq!(items, [expected(2.), expected(1.), expected(0.)]);
}

#[test]
fn an_item_grows_from_the_side_the_items_are_at_and_its_content_stays_where_it_is() {
	let moved = |alignment| {
		let bytes = shown(move || menu(true, alignment));
		let item = item_stops(&bytes).remove(2);
		[1, 2, 3].map(|bound| match item[bound][0].1 {
			Prop::TranslateX(DefiniteLength::Fraction(fraction)) => fraction,
			prop => panic!("an item moves across by fractions of itself: {prop:?}"),
		})
	};
	assert_eq!(moved(HorizontalAlignment::Start), [0., -1., 1.]);
	assert_eq!(moved(HorizontalAlignment::Center), [0.5, -1., 0.5]);
}

#[test]
fn the_menu_s_value_moves_to_all_its_items_or_none_with_slow_effects_and_its_items_hide_at_none() {
	let expanded = Rc::new(Cell::new(false));
	let mut app = opened({
		let expanded = Rc::clone(&expanded);
		move || menu(expanded.get(), HorizontalAlignment::End)
	});
	support::batch(&mut app);
	expanded.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(animations(&bytes), [(ValueId(0), 1, 3., SLOW_EFFECTS)]);
	assert_eq!(observed(&bytes), [], "the app is not told of each frame");
	assert_eq!(
		hides(&bytes),
		[false],
		"the items are shown as the value moves to them"
	);
	app.value_settled(ValueId(0), 1, Settled::Completed(3.));
	expanded.set(false);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(animations(&bytes), [(ValueId(0), 2, 0., SLOW_EFFECTS)]);
	assert!(
		hides(&bytes).is_empty(),
		"the items are shown as the value moves from them"
	);
	app.value_settled(ValueId(0), 2, Settled::Completed(0.));
	let bytes = support::batch(&mut app);
	assert_eq!(
		hides(&bytes),
		[true],
		"the items are hidden once the value is at none"
	);
	assert_eq!(made(&bytes), (0, 0), "and stay laid out");
}

#[test]
fn a_menu_expanded_again_before_its_items_left_keeps_them() {
	let expanded = Rc::new(Cell::new(true));
	let mut app = opened({
		let expanded = Rc::clone(&expanded);
		move || menu(expanded.get(), HorizontalAlignment::End)
	});
	support::batch(&mut app);
	expanded.set(false);
	app.update(App::refresh_windows);
	support::batch(&mut app);
	expanded.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(animations(&bytes), [(ValueId(0), 2, 3., SLOW_EFFECTS)]);
	// The collapse got to none on the host before the host had the command to expand.
	app.value_settled(ValueId(0), 1, Settled::Completed(0.));
	app.value_settled(ValueId(0), 2, Settled::Completed(3.));
	assert_eq!(app.take_batches(), Vec::<Vec<u8>>::new(), "the items stay");
}

#[test]
fn a_menu_collapsed_again_hides_its_items_only_once_its_last_collapse_gets_to_none() {
	let expanded = Rc::new(Cell::new(true));
	let mut app = opened({
		let expanded = Rc::clone(&expanded);
		move || menu(expanded.get(), HorizontalAlignment::End)
	});
	support::batch(&mut app);
	for now in [false, true, false] {
		expanded.set(now);
		app.update(App::refresh_windows);
		support::batch(&mut app);
	}
	// The first collapse got to none on the host before the host had the other two commands.
	app.value_settled(ValueId(0), 1, Settled::Completed(0.));
	assert_eq!(
		app.take_batches(),
		Vec::<Vec<u8>>::new(),
		"the items stay while the last collapse moves them"
	);
	app.value_settled(ValueId(0), 3, Settled::Completed(0.));
	assert_eq!(
		hides(&support::batch(&mut app)),
		[true],
		"the items are hidden once the last collapse gets to none"
	);
}

#[test]
fn an_item_added_to_an_expanded_menu_is_shown_as_the_value_moves_on_to_it() {
	let more = Rc::new(Cell::new(false));
	let mut app = opened({
		let more = Rc::clone(&more);
		move || {
			menu(true, HorizontalAlignment::End).when(more.get(), |menu| menu.item(item("Archive")))
		}
	});
	support::batch(&mut app);
	more.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(animations(&bytes), [(ValueId(0), 1, 4., SLOW_EFFECTS)]);
}

#[test]
fn an_item_taken_from_a_menu_leaves_the_views_of_the_others_as_they_are() {
	let fewer = Rc::new(Cell::new(false));
	let mut app = opened({
		let fewer = Rc::clone(&fewer);
		move || {
			let texts = if fewer.get() {
				&["Edit", "Delete"][..]
			} else {
				&["Share", "Edit", "Delete"]
			};
			FloatingActionButtonMenu::new("menu", true, div().size(px(56.)))
				.items(texts.iter().copied().map(item))
		}
	});
	support::batch(&mut app);
	fewer.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(made(&bytes), (0, 5), "the five nodes of Share leave");
	let nodes = support::props(&bytes);
	assert!(
		!nodes
			.values()
			.flatten()
			.any(|prop| matches!(prop, Prop::Text(_))),
		"the others keep their texts: {nodes:?}"
	);
}

#[test]
fn a_menu_s_button_keeps_its_view_as_the_items_come_before_it() {
	let expanded = Rc::new(Cell::new(false));
	let mut app = opened({
		let expanded = Rc::clone(&expanded);
		move || {
			let checked = expanded.get();
			let button = ToggleFloatingActionButton::new("toggle", "Menu", checked, add(), add());
			FloatingActionButtonMenu::new("menu", checked, button).item(item("Share"))
		}
	});
	let (fab, _) = labelled(&support::batch(&mut app));
	expanded.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(support::props(&bytes)[&fab], [Prop::Checked(Some(
		Toggled::True
	))]);
}

#[test]
fn a_click_on_an_item_runs_its_handler() {
	let clicked = Rc::new(Cell::new(false));
	let mut app = opened({
		let clicked = Rc::clone(&clicked);
		move || {
			let clicked = Rc::clone(&clicked);
			FloatingActionButtonMenu::new("menu", true, div().size(px(56.)))
				.item(item("Share").on_click(move |_, _, _| clicked.set(true)))
		}
	});
	let bytes = support::batch(&mut app);
	let (pill, _) = support::props(&bytes)
		.into_iter()
		.find(|(_, props)| props.contains(&Prop::Clickable(true)))
		.expect("the item takes clicks");
	app.click(pill);
	assert!(clicked.get());
}

fn toggle(size: Make, checked: bool) -> ToggleFloatingActionButton {
	size("menu", "Menu", checked, add(), add()).on_change(|_, _, _| {})
}

fn labelled(bytes: &[u8]) -> (NodeId, Vec<Prop<'_>>) {
	support::props(bytes)
		.into_iter()
		.find(|(_, props)| props.contains(&Prop::AccessibilityLabel("Menu")))
		.expect("a node is labelled")
}

#[test]
fn a_toggle_fab_moves_from_a_square_of_its_size_in_primary_container_to_a_56_dp_circle_in_primary()
{
	let sizes: [(Make, f32, f32, f32); 3] = [
		(ToggleFloatingActionButton::new, 56., 16., 24.),
		(ToggleFloatingActionButton::medium, 80., 20., 28.),
		(ToggleFloatingActionButton::large, 96., 28., 36.),
	];
	for (size, container, radius, icon) in sizes {
		let bytes = shown(move || toggle(size, false));
		assert_eq!(frames(&bytes, 0.)[0], [0., 0., container, container]);
		let (fab, _) = labelled(&bytes);
		let bound = stops(&bytes);
		let of = |node: NodeId| -> Vec<Stops<'_>> {
			bound
				.iter()
				.filter(|(bound, _)| *bound == node)
				.map(|(_, stops)| stops.clone())
				.collect()
		};
		// The line through `unchecked` at 0 and `checked` at 1, from a whole step before 0 to one
		// past 1, which a spring that overshoots either moves the length along.
		let line = |unchecked: f32, checked: f32, prop: fn(f32) -> Prop<'static>| {
			let step = checked - unchecked;
			vec![(-1., prop(unchecked - step)), (2., prop(checked + step))]
		};
		let swap = 0.5_f32.next_up();
		assert_eq!(of(fab), [
			line(container, 56., |dp| Prop::Width(Length::Dp(dp))),
			line(container, 56., |dp| Prop::Height(Length::Dp(dp))),
			vec![
				(0., Prop::Background(PRIMARY_CONTAINER)),
				(1., Prop::Background(PRIMARY))
			],
			line(radius, 28., Prop::TopLeftRadius),
			line(radius, 28., Prop::TopRightRadius),
			line(radius, 28., Prop::BottomRightRadius),
			line(radius, 28., Prop::BottomLeftRadius),
		]);
		let rest: Vec<Stops<'_>> = bound
			.iter()
			.filter(|(node, _)| *node != fab)
			.map(|(_, stops)| stops.clone())
			.collect();
		// Each icon moves from on_primary_container to on_primary all the way, as upstream's
		// `animateIcon` moves its icon's.
		let tint = vec![
			(0., Prop::TextColor(ON_PRIMARY_CONTAINER)),
			(1., Prop::TextColor(ON_PRIMARY)),
		];
		assert_eq!(rest, [
			line(icon, 20., |dp| Prop::Width(Length::Dp(dp))),
			line(icon, 20., |dp| Prop::Height(Length::Dp(dp))),
			tint.clone(),
			vec![(0.5, Prop::Opacity(1.)), (swap, Prop::Opacity(0.))],
			tint,
			vec![(0.5, Prop::Opacity(0.)), (swap, Prop::Opacity(1.))],
		]);
	}
}

#[test]
fn a_toggle_fab_tints_icons_given_a_color_of_their_own() {
	let bytes = shown(|| {
		ToggleFloatingActionButton::new(
			"menu",
			"Menu",
			false,
			add().text_color(gpui::red()),
			add().text_color(gpui::red()),
		)
	});
	let icons: Vec<NodeId> = support::props(&bytes)
		.into_iter()
		.filter(|(_, props)| props.contains(&Prop::SvgDocument(ADD)))
		.map(|(node, props)| {
			assert!(
				!props.iter().any(|prop| matches!(prop, Prop::TextColor(_))),
				"the icon has no color but its tint: {props:?}"
			);
			node
		})
		.collect();
	assert_eq!(icons.len(), 2);
	let tint = vec![
		(0., Prop::TextColor(ON_PRIMARY_CONTAINER)),
		(1., Prop::TextColor(ON_PRIMARY)),
	];
	for icon in icons {
		assert!(
			stops(&bytes).contains(&(icon, tint.clone())),
			"the icon is tinted"
		);
	}
}

#[test]
fn a_toggle_fab_is_raised_6_dp_and_sits_at_the_top_end_of_its_box() {
	let bytes = shown(|| toggle(ToggleFloatingActionButton::large, true));
	let (_, props) = labelled(&bytes);
	for prop in [Prop::Elevation(6.), Prop::Ripple(Some(RIPPLE))] {
		assert!(props.contains(&prop), "{prop:?} in {props:?}");
	}
	let nodes = support::props(&bytes);
	let mut sorted: Vec<(&NodeId, &Vec<Prop<'_>>)> = nodes.iter().collect();
	sorted.sort_by_key(|(node, _)| **node);
	let outer = format!("{:?}", sorted[1].1);
	for prop in ["JustifyContent(Some(End))", "AlignItems(Some(FlexStart))"] {
		assert!(outer.contains(prop), "{prop} in {outer}");
	}
}

#[test]
fn a_toggle_fab_s_value_moves_with_fast_spatial_to_where_checked_puts_it() {
	let checked = Rc::new(Cell::new(false));
	let mut app = opened({
		let checked = Rc::clone(&checked);
		move || toggle(ToggleFloatingActionButton::new, checked.get())
	});
	let bytes = support::batch(&mut app);
	assert_eq!(created(&bytes)[..], [(ValueId(0), 0., ValueSource::Free)]);
	checked.set(true);
	app.update(App::refresh_windows);
	let bytes = support::batch(&mut app);
	assert_eq!(observed(&bytes), [], "the app is not told of each frame");
	assert_eq!(animations(&bytes), [(ValueId(0), 1, 1., FAST_SPATIAL)]);
	checked.set(false);
	app.update(App::refresh_windows);
	assert_eq!(animations(&support::batch(&mut app)), [(
		ValueId(0),
		2,
		0.,
		FAST_SPATIAL
	)]);
	assert_eq!(
		created(&shown(|| toggle(ToggleFloatingActionButton::new, true)))[..],
		[(ValueId(0), 1., ValueSource::Free)]
	);
}

#[test]
fn a_toggle_fab_is_told_its_label_and_state_and_a_click_tells_the_app_the_other_state() {
	for checked in [false, true] {
		let told = Rc::new(Cell::new(None));
		let mut app = opened({
			let told = Rc::clone(&told);
			move || {
				let told = Rc::clone(&told);
				ToggleFloatingActionButton::new("menu", "Menu", checked, add(), add())
					.on_change(move |to, _, _| told.set(Some(*to)))
			}
		});
		let bytes = support::batch(&mut app);
		let (fab, props) = labelled(&bytes);
		assert!(props.contains(&Prop::Checked(Some(if checked {
			Toggled::True
		} else {
			Toggled::False
		}))));
		app.click(fab);
		assert_eq!(told.get(), Some(!checked));
	}
}
