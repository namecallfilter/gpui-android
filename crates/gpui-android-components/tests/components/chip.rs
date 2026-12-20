//! A chip is drawn with Compose's tokens and the theme's colors, in a box 48 dp tall that the app's
//! style places, with its icons beside its label. A filter or input chip's corners round fully while
//! it is selected and square while it is pressed, and the room for its icons opens and closes. A
//! click on a chip calls the app unless it is disabled.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::android::{Environment, NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{AnyElement, App, Svg, div, px, svg};
use gpui_android_components::{AssistChip, FilterChip, InputChip, SuggestionChip};
use gpui_android_wire::{DefiniteLength, Length, Prop, Rgba};

use crate::support::{self, Icons, frames};

fn shown<E: IntoElement>(build: impl Fn() -> E + 'static) -> Vec<u8> {
	let mut app = TestApp::with_assets(Icons);
	support::open(&mut app, move || build().into_any_element());
	support::batch(&mut app)
}

fn icon() -> Svg {
	svg().path("add.svg")
}

fn container<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> (NodeId, &'nodes [Prop<'bytes>]) {
	let mut containers = nodes.iter().filter(|(_, props)| {
		props
			.iter()
			.any(|prop| matches!(prop, Prop::AccessibilityRole(_)))
	});
	let (node, props) = containers.next().expect("a node has a role");
	assert!(containers.next().is_none(), "one node has a role");
	(*node, props)
}

fn icons<'nodes, 'bytes>(
	nodes: &'nodes HashMap<NodeId, Vec<Prop<'bytes>>>,
) -> Vec<&'nodes [Prop<'bytes>]> {
	let mut icons: Vec<_> = nodes
		.iter()
		.filter(|(_, props)| {
			props
				.iter()
				.any(|prop| matches!(prop, Prop::SvgDocument(_)))
		})
		.collect();
	icons.sort_by_key(|(node, _)| **node);
	icons
		.into_iter()
		.map(|(_, props)| props.as_slice())
		.collect()
}

fn find<T>(props: &[Prop<'_>], find: impl Fn(&Prop<'_>) -> Option<T>) -> Option<T> {
	props.iter().find_map(find)
}

fn color(props: &[Prop<'_>]) -> Option<Rgba> {
	find(props, |prop| match prop {
		Prop::TextColor(color) => Some(*color),
		_ => None,
	})
}

fn radii(props: &[Prop<'_>]) -> Vec<f32> {
	props
		.iter()
		.filter_map(|prop| match prop {
			Prop::TopLeftRadius(radius)
			| Prop::TopRightRadius(radius)
			| Prop::BottomRightRadius(radius)
			| Prop::BottomLeftRadius(radius) => Some(*radius),
			_ => None,
		})
		.collect()
}

fn spring(stiffness: &str, damping_ratio: &str) -> String {
	format!(
		"Timing {{ kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: \
		 {stiffness}, damping_ratio: {damping_ratio}, delay: 0.0 }}"
	)
}

#[test]
fn an_assist_chip_is_drawn_with_compose_s_tokens_in_a_box_48_dp_tall() {
	let bytes = shown(|| {
		AssistChip::new("plan", "Plan a trip")
			.leading_icon(icon())
			.trailing_icon(icon())
			.on_click(|_, _, _| {})
	});
	let nodes = support::props(&bytes);
	let (node, props) = container(&nodes);
	for prop in [
		Prop::MinHeight(Length::Dp(32.)),
		Prop::PaddingLeft(DefiniteLength::Dp(8.)),
		Prop::PaddingRight(DefiniteLength::Dp(8.)),
		Prop::BorderTopWidth(1.),
		Prop::BorderRightWidth(1.),
		Prop::BorderBottomWidth(1.),
		Prop::BorderLeftWidth(1.),
		Prop::BorderColor(Rgba(0xcac4_d0ff)),
		Prop::BorderOverlay(true),
		Prop::TouchTarget(48.),
		Prop::Ripple(Some(Rgba(0x1d1b_201a))),
		Prop::Clickable(true),
	] {
		assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
	}
	assert_eq!(radii(props), [8.; 4]);
	assert!(
		!props.iter().any(|prop| matches!(
			prop,
			Prop::Background(_) | Prop::Elevation(_) | Prop::Pressed(_) | Prop::Transitions(_)
		)),
		"a flat assist chip has no container, shadow or pressed shape: {props:?}"
	);
	let parent = nodes
		.iter()
		.find(|(_, props)| props.contains(&Prop::MinWidth(Length::Dp(48.))))
		.expect("the box is at least 48 dp wide");
	assert!(
		parent.1.contains(&Prop::MinHeight(Length::Dp(48.))),
		"{:?}",
		parent.1
	);
	assert!(node.0 > parent.0.0, "the box holds the container");
	let label = nodes
		.values()
		.find(|props| props.contains(&Prop::Text("Plan a trip")))
		.expect("a node shows the label");
	for prop in [
		Prop::TextColor(Rgba(0x1d1b_20ff)),
		Prop::TextSize(14.),
		Prop::FontWeight(500.),
	] {
		assert!(label.contains(&prop), "{prop:?} is not in {label:?}");
	}
	for icon in icons(&nodes) {
		for prop in [
			Prop::Width(Length::Dp(18.)),
			Prop::Height(Length::Dp(18.)),
			Prop::TextColor(Rgba(0x6750_a4ff)),
		] {
			assert!(icon.contains(&prop), "{prop:?} is not in {icon:?}");
		}
	}
	let laid_out = frames(&bytes, 40.);
	assert_eq!(laid_out[..2], [[0., 0., 108., 48.], [0., 8., 108., 32.]]);
}

type Painted = (
	Option<Rgba>,
	Option<Rgba>,
	Option<Rgba>,
	Vec<Option<Rgba>>,
	Option<f32>,
);

fn colors<E: IntoElement>(chip: impl Fn() -> E + 'static) -> Painted {
	let bytes = shown(chip);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let label = nodes
		.values()
		.find(|props| props.iter().any(|prop| matches!(prop, Prop::Text(_))))
		.expect("a node shows the label");
	(
		find(props, |prop| match prop {
			Prop::Background(color) => Some(*color),
			_ => None,
		}),
		find(props, |prop| match prop {
			Prop::BorderColor(color) => Some(*color),
			_ => None,
		}),
		color(label),
		icons(&nodes).into_iter().map(color).collect(),
		find(props, |prop| match prop {
			Prop::Elevation(elevation) => Some(*elevation),
			_ => None,
		}),
	)
}

const PRIMARY: Option<Rgba> = Some(Rgba(0x6750_a4ff));
const ON_SURFACE: Option<Rgba> = Some(Rgba(0x1d1b_20ff));
const ON_SURFACE_VARIANT: Option<Rgba> = Some(Rgba(0x4945_4fff));
const ON_SECONDARY_CONTAINER: Option<Rgba> = Some(Rgba(0x1d19_2bff));
const OUTLINE_VARIANT: Option<Rgba> = Some(Rgba(0xcac4_d0ff));
const SECONDARY_CONTAINER: Option<Rgba> = Some(Rgba(0xe8de_f8ff));
const SURFACE_CONTAINER_LOW: Option<Rgba> = Some(Rgba(0xf7f2_faff));
const DISABLED_CONTAINER: Option<Rgba> = Some(Rgba(0x1d1b_201f));
const DISABLED_OUTLINE: Option<Rgba> = Some(Rgba(0x1d1b_201f));
const DISABLED_CONTENT: Option<Rgba> = Some(Rgba(0x1d1b_2061));

#[test]
fn an_assist_or_suggestion_chip_takes_its_colors_from_the_scheme() {
	let assist = || {
		AssistChip::new("c", "C")
			.leading_icon(icon())
			.trailing_icon(icon())
	};
	assert_eq!(
		colors(assist),
		(None, OUTLINE_VARIANT, ON_SURFACE, vec![PRIMARY; 2], None)
	);
	assert_eq!(
		colors(move || assist().disabled(true)),
		(
			None,
			DISABLED_OUTLINE,
			DISABLED_CONTENT,
			vec![DISABLED_CONTENT; 2],
			None
		)
	);
	let elevated = || {
		AssistChip::elevated("c", "C")
			.leading_icon(icon())
			.trailing_icon(icon())
	};
	assert_eq!(
		colors(elevated),
		(
			SURFACE_CONTAINER_LOW,
			None,
			ON_SURFACE,
			vec![PRIMARY; 2],
			Some(1.)
		)
	);
	assert_eq!(
		colors(move || elevated().disabled(true)),
		(
			DISABLED_CONTAINER,
			None,
			DISABLED_CONTENT,
			vec![DISABLED_CONTENT; 2],
			None
		)
	);
	let suggestion = || SuggestionChip::new("c", "C").icon(icon());
	assert_eq!(
		colors(suggestion),
		(
			None,
			OUTLINE_VARIANT,
			ON_SURFACE_VARIANT,
			vec![PRIMARY],
			None
		)
	);
	assert_eq!(
		colors(move || suggestion().disabled(true)),
		(
			None,
			DISABLED_OUTLINE,
			DISABLED_CONTENT,
			vec![DISABLED_CONTENT],
			None
		)
	);
	assert_eq!(
		colors(|| SuggestionChip::elevated("c", "C").icon(icon())),
		(
			SURFACE_CONTAINER_LOW,
			None,
			ON_SURFACE_VARIANT,
			vec![PRIMARY],
			Some(1.)
		)
	);
	assert_eq!(
		colors(|| SuggestionChip::elevated("c", "C").disabled(true)),
		(DISABLED_CONTAINER, None, DISABLED_CONTENT, vec![], None)
	);
}

#[test]
fn a_filter_or_input_chip_takes_its_colors_from_the_scheme_selected_or_not() {
	let filter = |selected| {
		FilterChip::new("c", "C", selected)
			.leading_icon(icon())
			.trailing_icon(icon())
	};
	let unselected = (
		None,
		OUTLINE_VARIANT,
		ON_SURFACE_VARIANT,
		vec![ON_SURFACE_VARIANT; 2],
		None,
	);
	assert_eq!(colors(move || filter(false)), unselected);
	assert_eq!(
		colors(move || filter(true)),
		(
			SECONDARY_CONTAINER,
			None,
			ON_SECONDARY_CONTAINER,
			vec![ON_SECONDARY_CONTAINER; 2],
			None
		)
	);
	assert_eq!(
		colors(move || filter(false).disabled(true)),
		(
			None,
			DISABLED_OUTLINE,
			DISABLED_CONTENT,
			vec![DISABLED_CONTENT; 2],
			None
		)
	);
	let disabled_selected = (
		DISABLED_CONTAINER,
		None,
		DISABLED_CONTENT,
		vec![DISABLED_CONTENT; 2],
		None,
	);
	assert_eq!(
		colors(move || filter(true).disabled(true)),
		disabled_selected
	);
	let elevated = |selected| {
		FilterChip::elevated("c", "C", selected)
			.leading_icon(icon())
			.trailing_icon(icon())
	};
	assert_eq!(
		colors(move || elevated(false)),
		(
			SURFACE_CONTAINER_LOW,
			None,
			ON_SURFACE_VARIANT,
			vec![ON_SURFACE_VARIANT; 2],
			Some(1.)
		)
	);
	assert_eq!(
		colors(move || elevated(true)),
		(
			SECONDARY_CONTAINER,
			None,
			ON_SECONDARY_CONTAINER,
			vec![ON_SECONDARY_CONTAINER; 2],
			Some(1.)
		)
	);
	assert_eq!(
		colors(move || elevated(false).disabled(true)),
		disabled_selected
	);
	let input = |selected| {
		InputChip::new("c", "C", selected)
			.leading_icon(icon())
			.trailing_icon(icon())
	};
	assert_eq!(colors(move || input(false)), unselected);
	assert_eq!(
		colors(move || input(true)),
		(
			SECONDARY_CONTAINER,
			None,
			ON_SECONDARY_CONTAINER,
			vec![PRIMARY, ON_SECONDARY_CONTAINER],
			None
		)
	);
	assert_eq!(
		colors(move || input(true).disabled(true)),
		disabled_selected
	);
}

fn spaced<E: IntoElement>(chip: impl Fn() -> E + 'static) -> [f32; 2] {
	let bytes = shown(chip);
	let nodes = support::props(&bytes);
	let (text, _) = nodes
		.iter()
		.find(|(_, props)| props.iter().any(|prop| matches!(prop, Prop::Text(_))))
		.expect("a node shows the label");
	let laid_out = frames(&bytes, 40.);
	// The node before the text holds it, and the root has no frame here.
	let label = laid_out[usize::try_from(text.0).expect("a node id fits") - 2];
	[laid_out[1][2], label[0]]
}

fn avatar() -> impl IntoElement {
	div().size(px(24.))
}

#[test]
fn the_label_is_spaced_from_the_container_and_the_icons_as_compose_arranges_it() {
	assert_eq!(spaced(|| AssistChip::new("c", "C")), [72., 16.]);
	assert_eq!(
		spaced(|| AssistChip::new("c", "C").trailing_icon(icon())),
		[90., 16.]
	);
	assert_eq!(
		spaced(|| AssistChip::new("c", "C")
			.leading_icon(icon())
			.trailing_icon(icon())),
		[108., 34.]
	);
	assert_eq!(spaced(|| SuggestionChip::new("c", "C").icon(icon())), [
		90., 34.
	]);
	let filter = || FilterChip::new("c", "C", false);
	assert_eq!(spaced(filter), [72., 16.]);
	assert_eq!(spaced(move || filter().leading_icon(icon())), [86., 30.]);
	assert_eq!(spaced(move || filter().trailing_icon(icon())), [86., 12.]);
	assert_eq!(
		spaced(move || filter().leading_icon(icon()).trailing_icon(icon())),
		[100., 30.]
	);
	let input = || InputChip::new("c", "C", false);
	assert_eq!(spaced(input), [64., 12.]);
	assert_eq!(spaced(move || input().leading_icon(icon())), [82., 30.]);
	assert_eq!(spaced(move || input().avatar(avatar())), [84., 32.]);
	assert_eq!(spaced(move || input().trailing_icon(icon())), [82., 8.]);
	assert_eq!(
		spaced(move || input().avatar(avatar()).trailing_icon(icon())),
		[102., 32.]
	);
}

#[test]
fn an_input_chip_s_avatar_takes_the_place_of_its_leading_icon_and_is_cut_to_a_circle() {
	let avatar_of = |disabled| {
		let bytes = shown(move || {
			InputChip::new("c", "C", false)
				.leading_icon(icon())
				.avatar(avatar())
				.disabled(disabled)
		});
		let nodes = support::props(&bytes);
		assert!(
			icons(&nodes).is_empty(),
			"the avatar shows in place of the icon"
		);
		let shaped = nodes
			.values()
			.find(|props| radii(props) == [9999.; 4])
			.expect("the avatar's corners are round");
		find(shaped, |prop| match prop {
			Prop::Opacity(opacity) => Some(*opacity),
			_ => None,
		})
	};
	assert_eq!(avatar_of(false), None);
	assert_eq!(avatar_of(true), Some(0.38));
}

fn shape<E: IntoElement>(chip: impl Fn() -> E + 'static) -> (Vec<f32>, Option<String>) {
	let bytes = shown(chip);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	let pressed = find(props, |prop| match prop {
		Prop::Pressed(pressed) => Some(format!("{pressed:?}")),
		_ => None,
	});
	(radii(props), pressed)
}

#[test]
fn a_filter_or_input_chip_rounds_fully_while_selected_and_squares_while_pressed() {
	let pressed = Some(
		"[TopLeftRadius(8.0), TopRightRadius(8.0), BottomRightRadius(8.0), BottomLeftRadius(8.0)]"
			.to_owned(),
	);
	assert_eq!(shape(|| AssistChip::new("c", "C")), (vec![8.; 4], None));
	assert_eq!(
		shape(|| SuggestionChip::elevated("c", "C")),
		(vec![8.; 4], None)
	);
	assert_eq!(
		shape(|| FilterChip::new("c", "C", false)),
		(vec![12.; 4], pressed.clone())
	);
	assert_eq!(
		shape(|| FilterChip::elevated("c", "C", true)),
		(vec![16.; 4], pressed.clone())
	);
	assert_eq!(
		shape(|| InputChip::new("c", "C", false)),
		(vec![12.; 4], pressed.clone())
	);
	assert_eq!(
		shape(|| InputChip::new("c", "C", true)),
		(vec![16.; 4], pressed)
	);
	assert_eq!(
		shape(|| FilterChip::new("c", "C", true).disabled(true)),
		(vec![16.; 4], None)
	);
	let bytes = shown(|| FilterChip::new("c", "C", false));
	let set = format!("{:?}", support::props(&bytes));
	let spatial = spring("800.0", "0.6");
	for corner in [
		"TopLeftRadius",
		"TopRightRadius",
		"BottomRightRadius",
		"BottomLeftRadius",
	] {
		assert!(
			set.contains(&format!(
				"Transition {{ prop: {corner}, timing: {spatial} }}"
			)),
			"the corners move with the fast spatial motion: {set}"
		);
	}
}

#[test]
fn a_selected_chip_s_corners_are_half_its_height_where_the_font_scale_makes_its_label_taller() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		FilterChip::new("c", "C", true).into_any_element()
	});
	app.take_batches();
	app.environment_changed({
		let mut environment = Environment::default();
		environment.font_scale = 2.;
		environment
	});
	let bytes = support::batch(&mut app);
	let set: Vec<Prop<'_>> = support::props(&bytes).into_values().flatten().collect();
	assert!(
		set.contains(&Prop::TopLeftRadius(20.)),
		"a line 40 dp tall, which the outline takes no room around: {set:?}"
	);
}

fn slots(selected: bool) -> [Vec<String>; 3] {
	let shows_icon = Rc::new(Cell::new(!selected));
	let mut app = TestApp::with_assets(Icons);
	let read = Rc::clone(&shows_icon);
	support::open(&mut app, move || {
		let selected = read.get();
		FilterChip::new("c", "C", selected)
			.when(selected, |chip| chip.leading_icon(icon()))
			.trailing_icon(icon())
			.into_any_element()
	});
	let first = support::ops(&mut app);
	shows_icon.set(selected);
	app.update(App::refresh_windows);
	let again = support::ops(&mut app);
	app.frame(Duration::from_millis(16));
	let next = support::ops(&mut app);
	[first, again, next]
}

#[test]
fn the_room_for_a_filter_or_input_chip_s_icon_opens_as_it_comes_and_closes_as_it_goes() {
	let effects = spring("1600.0", "1.0");
	let spatial = spring("800.0", "0.6");
	let [first, again, opened] = slots(true);
	let slot =
		|node: u32, props: &str| format!("SetProps {{ node: NodeId({node}), props: [{props}] }}");
	let transitions = format!(
		"Set(Transitions([Transition {{ prop: Opacity, timing: {effects} }}, Transition {{ prop: \
		 Width, timing: {spatial} }}, Transition {{ prop: Height, timing: {spatial} }}]))"
	);
	let cut = "Set(OverflowX(Hidden)), Set(OverflowY(Hidden))";
	assert!(
		!first.iter().any(|op| op.contains("Set(Width(Dp(0.0)))")),
		"an initially empty slot is omitted until content appears: {first:#?}"
	);
	assert!(
		first.contains(&slot(
			5,
			&format!(
				"Set(Display(Flex)), Set(Width(Dp(18.0))), Set(FlexShrink(0.0)), \
				 Set(AlignItems(Some(Center))), Set(JustifyContent(Some(End))), {transitions}, {cut}"
			)
		)),
		"the trailing slot is open and holds its icon at its end: {first:#?}"
	);
	assert!(
		again.contains(&slot(
			7,
			&format!(
				"Set(Display(Flex)), Set(Width(Dp(0.0))), Set(FlexShrink(0.0)), \
				 Set(AlignItems(Some(Center))), Set(Opacity(0.0)), {transitions}, {cut}"
			)
		)),
		"a newly appearing slot mounts closed and clear for its opening frame: {again:#?}"
	);
	assert!(
		opened.contains(&slot(7, "Set(Width(Dp(18.0))), Reset(Opacity)")),
		"the slot opens and fades in on the next frame: {opened:#?}"
	);
	let [with_icon, again, _] = slots(false);
	assert!(
		again.contains(&slot(3, "Set(Width(Dp(0.0))), Set(Opacity(0.0))")),
		"the slot closes as the icon goes: {again:#?}"
	);
	assert!(
		again.contains(&"SetChildren { node: NodeId(3), children: [] }".to_owned()),
		"the icon goes from the slot: {again:#?}"
	);
	let icon_props = |ops: &[String]| {
		ops.iter()
			.find(|op| op.contains("SvgDocument"))
			.cloned()
			.expect("an icon is shown")
	};
	let leading_icon = icon_props(&with_icon);
	assert!(
		leading_icon.contains(&format!(
			"Transition {{ prop: Opacity, timing: {effects} }}"
		)) && leading_icon.contains("Exit"),
		"an icon fades out as it goes: {leading_icon}"
	);
	let assist = shown(|| AssistChip::new("c", "C").trailing_icon(icon()));
	let nodes = support::props(&assist);
	assert_eq!(
		nodes.len(),
		7,
		"an assist chip has a slot only for the icon it shows: {nodes:#?}"
	);
	let filter = shown(|| FilterChip::new("c", "C", false));
	let filter_nodes = support::props(&filter);
	assert_eq!(
		filter_nodes.len(),
		5,
		"a filter chip without icons mounts no empty slot containers: {filter_nodes:#?}"
	);
}

#[test]
fn the_label_wraps_where_the_chip_s_parent_is_narrower_than_it() {
	let bytes = shown(|| {
		div()
			.w(px(60.))
			.child(FilterChip::new("c", "C", false).leading_icon(icon()))
	});
	let laid_out = frames(&bytes, 40.);
	// The box, the container, the leading slot, its icon and the label in the 60 dp parent.
	assert_eq!(laid_out[1..6], [
		[0., 0., 60., 48.],
		[0., 8., 60., 32.],
		[8., 7., 18., 18.],
		[0., 0., 18., 18.],
		[30., 6., 14., 20.],
	]);
}

fn placed(chip: impl Styled + IntoElement) -> AnyElement {
	chip.w(px(200.)).mt(px(8.)).into_any_element()
}

#[test]
fn the_app_s_style_places_and_sizes_the_box_and_the_container_fills_its_width() {
	let bytes = shown(|| placed(AssistChip::new("c", "C")));
	let laid_out = frames(&bytes, 40.);
	assert_eq!(laid_out[..3], [[0., 8., 200., 48.], [0., 8., 200., 32.], [
		16., 6., 168., 20.
	]]);
	let others: [fn() -> AnyElement; 3] = [
		|| placed(SuggestionChip::new("c", "C")),
		|| placed(FilterChip::new("c", "C", false)),
		|| placed(InputChip::new("c", "C", false)),
	];
	for chip in others {
		assert_eq!(frames(&shown(chip), 40.)[..2], [[0., 8., 200., 48.], [
			0., 8., 200., 32.
		]]);
	}
	let trailing = shown(|| {
		FilterChip::new("c", "C", false)
			.trailing_icon(icon())
			.w(px(200.))
	});
	let laid_out = frames(&trailing, 40.);
	assert_eq!(
		laid_out[4],
		[174., 7., 18., 18.],
		"the trailing icon is at the end of a wide container"
	);
}

fn told<E: IntoElement>(chip: impl Fn() -> E + 'static) -> (Option<Role>, Option<bool>, bool) {
	let bytes = shown(chip);
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	(
		find(props, |prop| match prop {
			Prop::AccessibilityRole(role) => *role,
			_ => None,
		}),
		find(props, |prop| match prop {
			Prop::Selected(selected) => *selected,
			_ => None,
		}),
		props.contains(&Prop::Disabled(true)),
	)
}

#[test]
fn an_assist_or_suggestion_chip_is_told_a_button_and_a_filter_or_input_chip_a_checkbox() {
	assert_eq!(
		told(|| AssistChip::new("c", "C")),
		(Some(Role::Button), None, false)
	);
	assert_eq!(
		told(|| SuggestionChip::elevated("c", "C").disabled(true)),
		(Some(Role::Button), None, true)
	);
	assert_eq!(
		told(|| FilterChip::new("c", "C", true)),
		(Some(Role::Checkbox), Some(true), false)
	);
	assert_eq!(
		told(|| FilterChip::elevated("c", "C", false)),
		(Some(Role::Checkbox), Some(false), false)
	);
	assert_eq!(
		told(|| InputChip::new("c", "C", false).disabled(true)),
		(Some(Role::Checkbox), Some(false), true)
	);
}

fn clicks(chip: fn(Box<dyn Fn()>) -> AnyElement) -> u32 {
	let count = Rc::new(Cell::new(0));
	let mut app = TestApp::new();
	let counted = Rc::clone(&count);
	support::open(&mut app, move || {
		let counted = Rc::clone(&counted);
		chip(Box::new(move || counted.set(counted.get() + 1)))
	});
	let bytes = support::batch(&mut app);
	let (node, _) = container(&support::props(&bytes));
	app.click(node);
	count.get()
}

#[test]
fn a_click_on_a_chip_calls_the_app_unless_it_is_disabled() {
	assert_eq!(
		clicks(|count| {
			AssistChip::new("c", "C")
				.on_click(move |_, _, _| count())
				.into_any_element()
		}),
		1
	);
	assert_eq!(
		clicks(|count| {
			FilterChip::new("c", "C", true)
				.on_click(move |_, _, _| count())
				.into_any_element()
		}),
		1
	);
	let bytes = shown(|| {
		InputChip::new("c", "C", false)
			.on_click(|_, _, _| {})
			.disabled(true)
	});
	let nodes = support::props(&bytes);
	let (_, props) = container(&nodes);
	assert!(
		!props.iter().any(|prop| matches!(
			prop,
			Prop::Clickable(_) | Prop::Ripple(_) | Prop::Pressed(_)
		)),
		"a disabled chip is not pressed and takes no clicks: {props:?}"
	);
}
