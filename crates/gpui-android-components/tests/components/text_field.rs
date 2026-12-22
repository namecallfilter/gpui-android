//! A text field's label rests in the middle of a single-line field's container, and below a
//! multi-line one's top padding, between its icons. It is minimized into the line under a filled
//! field's top padding, and onto an outlined field's top edge at the start of its padding, where a
//! gap in the outline as wide as the minimized label is open from the first frame. A disabled field
//! is drawn disabled even when it is in error. An icon that comes in takes a node of its own. A
//! field is at least 280 dp wide unless its parent or its own width sizes it.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::android::{AccessibleElement, Environment, NodeId, TestApp, TextInputState};
use gpui::prelude::*;
use gpui::{Div, Entity, div, px, size};
use gpui_android_components::TextField;
use gpui_android_layout::{LayoutTree, Size};
use gpui_android_wire::{Batch, BlendMode, DefiniteLength, Length, Prop, Rgba};

use crate::support;

/// `on_surface` at 38%.
const DISABLED: Rgba = Rgba(0x1d1b_2061);

/// `on_surface` at 12%.
const DISABLED_OUTLINE: Rgba = Rgba(0x1d1b_201f);

const OUTLINE: Rgba = Rgba(0x7974_7eff);

const ERROR: Rgba = Rgba(0xb326_1eff);

type Kind = fn(&'static str, &Entity<TextInputState>) -> TextField;

/// A text field shown at a font scale of 0.75, which makes its content shorter than its least
/// height, and the batches it has sent the host.
struct Shown {
	app: TestApp,
	state: Entity<TextInputState>,
	batches: Vec<Vec<u8>>,
}

impl Shown {
	fn new(
		kind: Kind, text: &'static str, field: impl Fn(TextField) -> TextField + 'static,
	) -> Self {
		Self::unlabelled(kind, text, move |unlabelled| {
			field(unlabelled.label("Name"))
		})
	}

	fn unlabelled(
		kind: Kind, text: &'static str, field: impl Fn(TextField) -> TextField + 'static,
	) -> Self {
		let mut app = TestApp::new();
		app.environment_changed({
			let mut environment = Environment::default();
			environment.font_scale = 0.75;
			environment
		});
		let state: Entity<TextInputState> = app.update(|cx| {
			cx.new(|cx| {
				let mut state = TextInputState::new(cx);
				state.set_text(text, cx);
				state
			})
		});
		let shown = state.clone();
		support::open(&mut app, move || {
			field(kind("name", &shown)).into_any_element()
		});
		let batches = vec![support::batch(&mut app)];
		Self {
			app,
			state,
			batches,
		}
	}

	fn set_text(&mut self, text: &'static str) {
		self.app.update(|cx| {
			self.state.update(cx, |state, cx| state.set_text(text, cx));
		});
		self.batches.extend(self.app.take_batches());
	}

	fn lengths(&self, width: f32) -> Vec<(NodeId, Prop<'static>)> {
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
		support::lay_out(&mut tree, screen, |_, _| Size { width, height: 18. })
	}

	fn last(&self) -> HashMap<NodeId, Vec<Prop<'_>>> {
		support::props(self.batches.last().expect("the field has sent a batch"))
	}

	fn with(&self, pick: impl Fn(&[Prop<'_>]) -> bool) -> NodeId {
		*support::props(&self.batches[0])
			.iter()
			.find(|(_, props)| pick(props))
			.expect("a node has the props looked for")
			.0
	}

	fn parent(&self, node: NodeId) -> NodeId {
		let batch = Batch::parse(&self.batches[0]).expect("the engine writes well-formed batches");
		*support::children(batch.ops())
			.iter()
			.find(|(_, children)| children.contains(&node))
			.expect("a node holds the one looked for")
			.0
	}

	fn props(&self, node: NodeId) -> Vec<Prop<'_>> {
		support::props(&self.batches[0])
			.remove(&node)
			.expect("the node is set props")
	}

	fn placed_label(&self) -> Vec<Prop<'_>> {
		let text = self.with(|props| props.contains(&Prop::Text("Name")));
		self.props(self.parent(self.parent(text)))
	}

	fn outline(&self) -> NodeId {
		self.with(|props| props.contains(&Prop::BorderOverlay(true)))
	}

	fn gap(&self) -> NodeId {
		self.with(|props| props.contains(&Prop::BlendMode(BlendMode::DestinationOut)))
	}
}

fn is_closed(gap: &[Prop<'_>]) -> bool {
	gap.contains(&Prop::Width(Length::Dp(0.)))
}

fn moves_width(gap: &[Prop<'_>]) -> bool {
	gap.iter().any(|prop| {
		matches!(prop, Prop::Transitions(transitions) if format!("{transitions:?}").contains("Width"))
	})
}

/// How wide `parent`, on a screen 360 dp wide, lays out the outlined field that `field` makes,
/// where each text and the input are `text_width` dp wide.
fn laid_out_width(parent: fn() -> Div, field: fn(TextField) -> TextField, text_width: f32) -> f32 {
	let mut app = TestApp::new();
	let state: Entity<TextInputState> = app.update(|cx| cx.new(TextInputState::new));
	support::open(&mut app, move || {
		parent()
			.test_tag("parent")
			.child(field(TextField::outlined("name", &state).label("Name")))
			.into_any_element()
	});
	let batches = [support::batch(&mut app)];
	let parent = support::tagged(&batches, "parent");
	let batch = Batch::parse(&batches[0]).expect("the engine writes well-formed batches");
	let [field] = support::children(batch.ops())[&parent][..] else {
		panic!("the parent holds only the field");
	};
	let screen = {
		let mut environment = Environment::default();
		environment.viewport_size = size(px(360.), px(800.));
		environment
	};
	support::window_frames(&batches, text_width, &screen)[&field][2]
}

#[test]
fn a_field_is_at_least_280_dp_wide_unless_its_parent_or_its_own_width_sizes_it() {
	let at_own_width = || div().flex().flex_col().items_start();
	let unstyled = |field: TextField| field;
	assert_eq!(laid_out_width(at_own_width, unstyled, 50.), 280.);
	// The input and its 16 dp paddings.
	assert_eq!(
		laid_out_width(at_own_width, unstyled, 500.),
		532.,
		"a longer text widens it"
	);
	assert_eq!(
		laid_out_width(|| div().flex().flex_col().w(px(200.)), unstyled, 50.),
		200.,
		"a narrower column stretches it across"
	);
	assert_eq!(
		laid_out_width(|| div().flex().w(px(200.)), unstyled, 50.),
		200.,
		"a narrower row shrinks it"
	);
	assert_eq!(
		laid_out_width(at_own_width, |field| field.w(px(200.)), 50.),
		200.
	);
	assert_eq!(
		laid_out_width(at_own_width, |field| field.w(px(320.)), 50.),
		320.
	);
}

#[test]
fn the_label_rests_where_compose_lays_it_out_between_the_icons_and_is_minimized_into_its_line() {
	// At a font scale of 0.75, a line of body large is 18 dp and one of body small 12 dp. A filled
	// field's minimized label's middle is 8 + 6 dp below the top. A single-line field's container
	// is 56 dp, its least height, and a multi-line one's label rests 8 + 6 dp below its top.
	for (single_line, rest) in [(true, 19.), (false, 14.)] {
		let icons = move |field: TextField| {
			field
				.when(single_line, TextField::single_line)
				.leading_icon(div())
				.trailing_icon(div())
		};
		let resting = Shown::new(TextField::filled, "", icons);
		let label = resting.placed_label();
		for prop in [
			Prop::InsetTop(Length::Dp(rest)),
			Prop::InsetLeft(Length::Dp(52.)),
			Prop::InsetRight(Length::Dp(52.)),
		] {
			assert!(
				label.contains(&prop),
				"single line {single_line}: {prop:?} is not in {label:?}"
			);
		}
		let shown = Shown::new(TextField::filled, "Ada", icons);
		let label = shown.placed_label();
		let rise = rest + 9. - 14.;
		assert!(
			label.contains(&Prop::TranslateY(DefiniteLength::Dp(-rise))),
			"single line {single_line}: the label rises {rise} dp: {label:?}"
		);
	}
}

#[test]
fn an_outlined_field_s_label_is_minimized_onto_the_top_edge_at_the_start_of_its_padding() {
	// An outlined field's content is 16 dp from each edge, so a multi-line one's label rests 16 dp
	// below the top. Minimized, its middle is on the top edge, 16 dp from the left, where it rests
	// 52 dp from the left beside a leading icon. Half a line of body small, 6 dp, is above the
	// container for it.
	for (single_line, rest) in [(true, 19.), (false, 16.)] {
		let icons = move |field: TextField| {
			field
				.when(single_line, TextField::single_line)
				.leading_icon(div())
				.trailing_icon(div())
		};
		let resting = Shown::new(TextField::outlined, "", icons);
		let label = resting.placed_label();
		for prop in [
			Prop::InsetTop(Length::Dp(rest)),
			Prop::InsetLeft(Length::Dp(52.)),
			Prop::InsetRight(Length::Dp(52.)),
		] {
			assert!(
				label.contains(&prop),
				"single line {single_line}: {prop:?} is not in {label:?}"
			);
		}
		let container = resting.parent(resting.parent(resting.outline()));
		let column = resting.props(resting.parent(container));
		assert!(
			column.contains(&Prop::PaddingTop(DefiniteLength::Dp(6.))),
			"half a minimized line is above the container: {column:?}"
		);
		let minimized = Shown::new(TextField::outlined, "Ada", icons);
		let label = minimized.placed_label();
		for prop in [
			Prop::TranslateX(DefiniteLength::Dp(16. - 52.)),
			Prop::TranslateY(DefiniteLength::Dp(-(rest + 9.))),
		] {
			assert!(
				label.contains(&prop),
				"single line {single_line}: {prop:?} is not in {label:?}"
			);
		}
	}
}

#[test]
fn the_gap_in_the_outline_is_open_around_a_minimized_label_from_the_first_frame() {
	let mut shown = Shown::new(TextField::outlined, "Ada", |field| field);
	let gap = shown.gap();
	assert!(shown.props(gap).contains(&Prop::InsetLeft(Length::Dp(12.))));
	assert!(moves_width(&shown.props(gap)), "the gap moves");
	assert!(
		shown.props(shown.parent(gap)).contains(&Prop::Layer(true)),
		"the gap is cut in the outline alone"
	);
	assert_eq!(shown.parent(shown.outline()), shown.parent(gap));
	// The label is laid out 40 dp wide in body large, so it is drawn 30 dp wide, and the gap has
	// 4 dp more at each end.
	assert_eq!(shown.lengths(40.), [(gap, Prop::Width(Length::Dp(38.)))]);

	shown.set_text("");
	assert_eq!(
		shown.lengths(40.),
		[],
		"a label that comes to rest leaves the outline whole"
	);
	let resting = Shown::new(TextField::outlined, "", |field| field);
	let gap = resting.props(resting.gap());
	assert!(is_closed(&gap) && moves_width(&gap));
	assert_eq!(
		resting.lengths(40.),
		[],
		"a label at rest leaves the outline whole"
	);
}

#[test]
fn an_outlined_field_s_outline_is_one_dp_of_outline_and_in_error_or_disabled_takes_their_color() {
	let outline = |field: fn(TextField) -> TextField| {
		let shown = Shown::new(TextField::outlined, "", field);
		let props = shown.props(shown.outline());
		let color = props.iter().find_map(|prop| match prop {
			Prop::BorderColor(color) => Some(*color),
			_ => None,
		});
		assert!(
			props.contains(&Prop::BorderTopWidth(1.)),
			"the outline is 1 dp: {props:?}"
		);
		color
	};
	assert_eq!(outline(|field| field), Some(OUTLINE));
	assert_eq!(outline(|field| field.error(true)), Some(ERROR));
	assert_eq!(
		outline(|field| field.error(true).disabled(true)),
		Some(DISABLED_OUTLINE)
	);
}

#[test]
fn a_disabled_field_in_error_is_drawn_disabled() {
	for kind in [TextField::filled as Kind, TextField::outlined] {
		let shown = Shown::new(kind, "", |field| {
			field
				.supporting_text("Letters and digits only")
				.error(true)
				.disabled(true)
		});
		let nodes = support::props(&shown.batches[0]);
		for text in ["Name", "Letters and digits only"] {
			let props = nodes
				.values()
				.find(|props| props.contains(&Prop::Text(text)))
				.unwrap_or_else(|| panic!("no node shows {text}"));
			assert!(
				props.contains(&Prop::TextColor(DISABLED)),
				"{text} is on surface at 38%: {props:?}"
			);
		}
	}
	let shown = Shown::new(TextField::filled, "", |field| {
		field.error(true).disabled(true)
	});
	let nodes = support::props(&shown.batches[0]);
	assert!(
		nodes
			.values()
			.any(|props| props.contains(&Prop::Background(DISABLED))),
		"the indicator is on surface at 38%: {nodes:?}"
	);
}

#[test]
fn a_label_and_icons_that_come_in_take_nodes_of_their_own() {
	// Given the node of a sibling that had their place, such as the filled field's indicator, they
	// would be moved from what it showed by its transitions.
	for kind in [TextField::filled as Kind, TextField::outlined] {
		let searched = Rc::new(Cell::new(false));
		let comes_in = Rc::clone(&searched);
		let mut shown = Shown::unlabelled(kind, "", move |field| {
			field.when(comes_in.get(), |field| {
				field.label("Name").leading_icon(div()).trailing_icon(div())
			})
		});
		let had: HashSet<NodeId> = support::props(&shown.batches[0]).into_keys().collect();
		searched.set(true);
		shown.set_text("Ada");
		let last = shown.last();
		// The icons' boxes are 48 dp wide, and the label is 52 dp from the left, beside one.
		let came_in: Vec<NodeId> = last
			.iter()
			.filter(|(_, props)| {
				props.contains(&Prop::Width(Length::Dp(48.)))
					|| props.contains(&Prop::InsetLeft(Length::Dp(52.)))
			})
			.map(|(node, _)| *node)
			.collect();
		assert_eq!(came_in.len(), 3, "a label and two icons come in: {last:?}");
		assert!(
			came_in.iter().all(|node| !had.contains(node)),
			"none of {came_in:?} is a node the field had, {had:?}"
		);
	}
}

#[test]
fn the_app_configures_the_input_beside_the_field_s_own_label_and_clamps_its_lines() {
	let shown = Shown::new(TextField::filled, "", |field| {
		field
			.max_lines(3)
			.configure_input(|input| input.test_tag("name").mask("##"))
	});
	let input = shown.props(shown.with(|props| props.contains(&Prop::TestTag("name"))));
	for prop in [
		Prop::InputMask("##"),
		Prop::LineClamp(Some(3)),
		Prop::AccessibilityLabel("Name"),
	] {
		assert!(input.contains(&prop), "{prop:?} is not in {input:?}");
	}
}

#[test]
fn a_prefix_and_a_suffix_are_beside_the_input_show_while_the_label_is_minimized_and_focus_it() {
	fn affix<'shown>(shown: &'shown Shown, text: &str) -> Vec<Prop<'shown>> {
		shown.props(shown.parent(shown.with(|props| props.contains(&Prop::Text(text)))))
	}
	let affixed = |field: TextField| field.prefix("$").suffix("kg");
	let resting = Shown::new(TextField::outlined, "", affixed);
	let prefix = affix(&resting, "$");
	let suffix = affix(&resting, "kg");
	for (props, left, right) in [(&prefix, 16., 2.), (&suffix, 2., 16.)] {
		for prop in [
			Prop::PaddingLeft(DefiniteLength::Dp(left)),
			Prop::PaddingRight(DefiniteLength::Dp(right)),
			Prop::PaddingTop(DefiniteLength::Dp(16.)),
			Prop::Opacity(0.),
		] {
			assert!(props.contains(&prop), "{prop:?} is not in {props:?}");
		}
	}
	let input =
		resting.props(resting.with(|props| props.contains(&Prop::AccessibilityLabel("Name"))));
	for prop in [
		Prop::PaddingLeft(DefiniteLength::Dp(2.)),
		Prop::PaddingRight(DefiniteLength::Dp(2.)),
	] {
		assert!(input.contains(&prop), "{prop:?} is not in {input:?}");
	}
	let text = resting.with(|props| props.contains(&Prop::Text("$")));
	assert!(
		resting
			.props(text)
			.contains(&Prop::TextColor(Rgba(0x4945_4fff)))
	);

	let mut typed = Shown::new(TextField::outlined, "5", affixed);
	assert!(
		!affix(&typed, "$").contains(&Prop::Opacity(0.)),
		"shown with the minimized label"
	);
	let input = typed.with(|props| props.contains(&Prop::AccessibilityLabel("Name")));
	let prefix = typed.parent(typed.with(|props| props.contains(&Prop::Text("$"))));
	typed.app.click(prefix);
	let ops = support::ops(&mut typed.app);
	assert!(
		ops.contains(&format!("Focus {{ node: {input:?} }}")),
		"a tap on the prefix focuses the input: {ops:?}"
	);
	let disabled = Shown::new(TextField::outlined, "5", move |field| {
		affixed(field).disabled(true)
	});
	let text = disabled.with(|props| props.contains(&Prop::Text("$")));
	assert!(
		disabled
			.props(text)
			.contains(&Prop::TextColor(Rgba(0x4945_4f61))),
		"`OnSurfaceVariant` at 38%"
	);
	let unlabelled = Shown::unlabelled(TextField::outlined, "", affixed);
	assert!(
		!affix(&unlabelled, "kg").contains(&Prop::Opacity(0.)),
		"shown without a label"
	);
}
