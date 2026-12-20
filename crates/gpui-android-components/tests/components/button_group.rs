//! A button group puts its buttons in a row 12 dp apart. While one is pressed, it widens by 15% of
//! its width into its neighbors, at most a neighbor's trailing space into each, and they narrow by
//! as much, with the theme's fast spatial motion. A button widens once the host has laid its label
//! out.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::android::{NodeId, Role, TestApp};
use gpui::prelude::*;
use gpui::{App, ReadGlobal, bounds, div, point, px, size, svg};
use gpui_android_components::{Button, ButtonGroup, ButtonSize, MotionScheme, Theme};
use gpui_android_layout::LayoutTree;
use gpui_android_wire::{
	Batch, Mapping, NodeKind, Op, Prop, PropChange, Timing, TimingKind, ValueId, ValueSource,
};

use crate::support::{self, Icons};

const FAST_SPATIAL: Timing = Timing {
	kind: TimingKind::Spring,
	duration: 0.,
	x1: 0.,
	y1: 0.,
	x2: 0.,
	y2: 0.,
	stiffness: 800.,
	damping_ratio: 0.6,
	delay: 0.0,
};

fn filled(labels: &'static [&'static str]) -> impl Fn() -> ButtonGroup + 'static {
	move || {
		ButtonGroup::new("group").buttons(
			labels
				.iter()
				.map(|&label| Button::filled(label, label).on_click(|_, _, _| {})),
		)
	}
}

struct Shown {
	app: TestApp,
	batches: Vec<Vec<u8>>,
}

impl Shown {
	fn new<E: IntoElement>(build: impl Fn() -> E + 'static) -> Self {
		let mut app = TestApp::with_assets(Icons);
		support::open(&mut app, move || build().into_any_element());
		let batches = app.take_batches();
		Self { app, batches }
	}

	fn laid_out(build: impl Fn() -> ButtonGroup + 'static, label: f32) -> Self {
		let mut shown = Self::new(build);
		shown.lay_out_labels(label);
		shown
	}

	fn lay_out_labels(&mut self, width: f32) {
		for label in self.labels() {
			self.lay_out(label, width);
		}
	}

	fn lay_out(&mut self, label: NodeId, width: f32) {
		self.app.laid_out(
			label,
			bounds(point(px(0.), px(0.)), size(px(width), px(20.))),
		);
		self.batches.extend(self.app.take_batches());
	}

	fn refresh(&mut self) {
		self.app.update(App::refresh_windows);
		self.batches.extend(self.app.take_batches());
	}

	fn ops(&self) -> impl Iterator<Item = Op<'_>> {
		self.batches.iter().flat_map(|bytes| {
			Batch::parse(bytes)
				.expect("the engine writes well-formed batches")
				.ops()
		})
	}

	fn labels(&self) -> Vec<NodeId> {
		let texts: Vec<NodeId> = self
			.ops()
			.filter_map(|op| match op {
				Op::Create {
					node,
					kind: NodeKind::Text,
				} => Some(node),
				_ => None,
			})
			.collect();
		let mut labels: Vec<NodeId> = self
			.parents()
			.into_iter()
			.filter(|(child, _)| texts.contains(child))
			.map(|(_, parent)| parent)
			.collect();
		labels.sort();
		labels
	}

	fn parents(&self) -> HashMap<NodeId, NodeId> {
		let children = support::children(self.ops());
		let root = self.ops().filter_map(|op| match op {
			Op::SetRoot { node } => Some(node),
			_ => None,
		});
		let mut parents = HashMap::new();
		let mut nodes = vec![root.last().expect("the window has a root")];
		while let Some(node) = nodes.pop() {
			for &child in children.get(&node).into_iter().flatten() {
				parents.insert(child, node);
				nodes.push(child);
			}
		}
		parents
	}

	fn props(&self) -> HashMap<NodeId, Vec<Prop<'_>>> {
		let mut nodes: HashMap<NodeId, Vec<Prop<'_>>> = HashMap::new();
		for op in self.ops() {
			if let Op::SetProps { node, props } = op {
				let set = nodes.entry(node).or_default();
				for change in props {
					if let PropChange::Set(prop) = change {
						set.retain(|kept| kept.id() != prop.id());
						set.push(prop);
					}
				}
			}
		}
		nodes
	}

	fn buttons(&self) -> Vec<(NodeId, Option<ValueId>)> {
		let parents = self.parents();
		let mut buttons: Vec<(NodeId, Option<ValueId>)> = self
			.props()
			.into_iter()
			.filter(|(node, props)| {
				parents.contains_key(node)
					&& props.contains(&Prop::AccessibilityRole(Some(Role::Button)))
			})
			.map(|(node, props)| {
				let pressed = props.iter().find_map(|prop| match prop {
					Prop::PressValues(values) => values.iter().next(),
					_ => None,
				});
				(node, pressed)
			})
			.collect();
		buttons.sort_by_key(|(node, _)| *node);
		buttons
	}

	fn created(&self) -> Vec<(ValueId, ValueSource)> {
		self.ops()
			.filter_map(|op| match op {
				Op::CreateValue { value, source, .. } => Some((value, source)),
				_ => None,
			})
			.collect()
	}

	fn frames(&self, pressed: &[ValueId], label: f32) -> Vec<([f32; 4], [f32; 4])> {
		let mut tree = LayoutTree::new(1.);
		let mut bound = HashMap::new();
		for bytes in &self.batches {
			let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
			tree.apply(&batch)
				.expect("the engine sends a well-formed tree");
			for (node, binding) in support::bindings(bytes) {
				let Mapping::Stops(stops) = binding.mapping else {
					panic!("a group binds props to stops: {binding:?}");
				};
				let stops: Vec<(f32, Prop<'_>)> = stops.iter().collect();
				assert_eq!(
					stops.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
					[0., 1.],
					"a pressed prop has a stop at 0 and at 1"
				);
				let (_, shown) = stops[usize::from(pressed.contains(&binding.value))];
				bound.insert((node, shown.id()), shown);
			}
		}
		for ((node, _), prop) in &bound {
			tree.show(*node, *prop);
		}
		let screen = gpui_android_layout::Size {
			width: Some(1000.),
			height: Some(800.),
		};
		tree.compute(screen, |_, _| gpui_android_layout::Size {
			width: label,
			height: 20.,
		});
		let frames: HashMap<NodeId, [f32; 4]> = tree
			.frames()
			.map(|(node, frame)| (node, [frame.x, frame.y, frame.width, frame.height]))
			.collect();
		let parents = self.parents();
		// A frame's origin is in the node it is in, so a node's place in its group's row adds up
		// those of the nodes between.
		let in_row = |node: NodeId, row: NodeId| {
			let mut frame = frames[&node];
			let mut parent = parents[&node];
			while parent != row {
				frame[0] += frames[&parent][0];
				frame[1] += frames[&parent][1];
				parent = parents[&parent];
			}
			frame
		};
		let labels = self.labels();
		self.buttons()
			.into_iter()
			.zip(labels)
			.map(|((container, _), label)| {
				let row = parents[&parents[&container]];
				(in_row(container, row), in_row(label, row))
			})
			.collect()
	}
}

fn containers(frames: &[([f32; 4], [f32; 4])]) -> Vec<[f32; 4]> {
	frames.iter().map(|(container, _)| *container).collect()
}

fn presses(shown: &Shown) -> Vec<ValueId> {
	shown
		.buttons()
		.into_iter()
		.map(|(_, pressed)| pressed.expect("an enabled button presses a value"))
		.collect()
}

#[test]
fn a_group_puts_its_buttons_in_a_row_12_dp_apart_each_as_wide_as_the_button_alone() {
	let shown = Shown::laid_out(filled(&["One", "Two", "Three"]), 30.);
	// 16 dp at each side of a label 30 dp wide.
	assert_eq!(containers(&shown.frames(&[], 30.)), [
		[0., 4., 62., 40.],
		[74., 4., 62., 40.],
		[148., 4., 62., 40.]
	]);
	// A button is at least 58 dp wide, and its label is in its middle.
	let short = Shown::laid_out(filled(&["A", "B"]), 10.);
	let frames = short.frames(&[], 10.);
	assert_eq!(containers(&frames), [[0., 4., 58., 40.], [
		70., 4., 58., 40.
	]]);
	assert_eq!(frames[0].1[0], 24.);
	// A button with an icon has it 8 dp before its label, and widens by 15% of its width with them
	// both.
	let with_icon = Shown::laid_out(
		|| {
			ButtonGroup::new("group")
				.button(Button::tonal("add", "Add").icon(svg().path("add.svg")))
				.button(Button::tonal("edit", "Edit"))
		},
		40.,
	);
	assert_eq!(containers(&with_icon.frames(&[], 40.)), [
		[0., 4., 100., 40.],
		[112., 4., 72., 40.]
	]);
	let add = presses(&with_icon)[0];
	assert_eq!(containers(&with_icon.frames(&[add], 40.)), [
		[0., 4., 115., 40.],
		[127., 4., 57., 40.]
	]);
}

#[test]
fn before_the_host_lays_out_its_labels_a_group_s_buttons_are_as_wide_as_they_are_after() {
	let mut shown = Shown::new(|| {
		ButtonGroup::new("group")
			.button(Button::outlined("a", "A"))
			.button(Button::filled("three", "Three"))
			.button(Button::filled("large", "Large").button_size(ButtonSize::ExtraLarge))
	});
	let before = shown.frames(&[], 10.);
	shown.lay_out_labels(10.);
	assert_eq!(before, shown.frames(&[], 10.));
	assert_eq!(containers(&before), [
		[0., 4., 58., 40.],
		[70., 4., 58., 40.],
		[140., 0., 138., 136.]
	]);
}

#[test]
fn before_the_host_lays_out_its_labels_a_group_s_pressed_button_does_not_widen() {
	let shown = Shown::new(filled(&["One", "Two"]));
	let pressed = presses(&shown);
	assert_eq!(shown.frames(&pressed[..1], 88.), shown.frames(&[], 88.));
}

#[test]
fn a_pressed_button_at_an_end_widens_into_its_one_neighbor_and_one_between_into_both() {
	let shown = Shown::laid_out(filled(&["One", "Two", "Three"]), 88.);
	let [first, middle, last] = presses(&shown)[..] else {
		panic!("three buttons press values");
	};
	// Each button is 120 dp wide, and 15% of that is 18 dp, more than the 16 dp that a neighbor
	// narrows by at most.
	assert_eq!(containers(&shown.frames(&[first], 88.)), [
		[0., 4., 136., 40.],
		[148., 4., 104., 40.],
		[264., 4., 120., 40.]
	]);
	assert_eq!(containers(&shown.frames(&[last], 88.)), [
		[0., 4., 120., 40.],
		[132., 4., 104., 40.],
		[248., 4., 136., 40.]
	]);
	// One between widens by half as much into each, 9 dp.
	assert_eq!(containers(&shown.frames(&[middle], 88.)), [
		[0., 4., 111., 40.],
		[123., 4., 138., 40.],
		[273., 4., 111., 40.]
	]);
}

#[test]
fn a_pressed_button_between_two_widens_into_each_by_no_more_than_16_dp() {
	let shown = Shown::laid_out(filled(&["One", "Two", "Three"]), 200.);
	let middle = presses(&shown)[1];
	// Each button is 232 dp wide, and half of 15% of that is 17.4 dp.
	assert_eq!(containers(&shown.frames(&[middle], 200.)), [
		[0., 4., 216., 40.],
		[228., 4., 264., 40.],
		[504., 4., 216., 40.]
	]);
}

#[test]
fn a_pressed_button_widens_into_a_neighbor_by_no_more_than_the_neighbor_s_trailing_space() {
	let shown = Shown::laid_out(
		|| {
			ButtonGroup::new("group").buttons(
				[
					("small", ButtonSize::ExtraSmall),
					("large", ButtonSize::ExtraLarge),
				]
				.map(|(id, size)| {
					Button::filled(id, "Label")
						.button_size(size)
						.on_click(|_, _, _| {})
				}),
			)
		},
		96.,
	);
	let [small, large] = presses(&shown)[..] else {
		panic!("two buttons press values");
	};
	// 12 dp at each side of the extra small button's label, and 64 dp at each side of the extra
	// large one's.
	assert_eq!(containers(&shown.frames(&[], 96.)), [
		[0., 8., 120., 32.],
		[132., 0., 224., 136.]
	]);
	// 15% of the extra small button's width is 18 dp, past the 16 dp of a small neighbor but not
	// the 64 dp of this one.
	assert_eq!(containers(&shown.frames(&[small], 96.)), [
		[0., 8., 138., 32.],
		[150., 0., 206., 136.]
	]);
	// 15% of the extra large button's width is 33.6 dp, past the extra small neighbor's 12 dp.
	assert_eq!(containers(&shown.frames(&[large], 96.)), [
		[0., 8., 108., 32.],
		[120., 0., 236., 136.]
	]);
}

#[test]
fn a_pressed_button_and_its_narrowed_neighbors_keep_their_content_in_their_middles() {
	let shown = Shown::laid_out(
		|| {
			ButtonGroup::new("group")
				.button(Button::filled("add", "Add").icon(svg().path("add.svg")))
				.button(Button::filled("two", "Two"))
				.button(Button::filled("three", "Three"))
		},
		48.,
	);
	// The icon and the 8 dp after it are before the label, so the label is half as far past the
	// middle.
	let past_middle = [14., 0., 0.];
	for press in presses(&shown) {
		let frames = shown.frames(&[press], 48.);
		for ((container, label), past) in frames.into_iter().zip(past_middle) {
			let middle = |frame: [f32; 4]| frame[0] + frame[2] / 2.;
			assert_eq!(
				middle(label) - middle(container),
				past,
				"the label {label:?} is {past} dp past the middle of {container:?}"
			);
		}
	}
}

#[test]
fn a_group_s_buttons_are_pressed_and_let_go_with_the_theme_s_fast_spatial_motion() {
	let shown = Shown::laid_out(filled(&["One", "Two"]), 30.);
	let pressed = presses(&shown);
	let source = ValueSource::Pressed {
		press: FAST_SPATIAL,
		release: FAST_SPATIAL,
	};
	assert_eq!(shown.created(), [
		(pressed[0], source),
		(pressed[1], source)
	]);
	let mut app = shown.app;
	app.update(|cx| {
		let theme = Theme {
			motion: MotionScheme::standard(),
			..Theme::global(cx).clone()
		};
		Theme::set(theme, cx);
	});
	let again = Shown {
		batches: app.take_batches(),
		app,
	};
	let standard = Timing {
		stiffness: 1400.,
		damping_ratio: 0.9,
		..FAST_SPATIAL
	};
	let source = ValueSource::Pressed {
		press: standard,
		release: standard,
	};
	let created: Vec<ValueSource> = again
		.created()
		.into_iter()
		.map(|(_, source)| source)
		.collect();
	assert_eq!(created, [source, source]);
}

#[test]
fn a_disabled_button_does_not_widen_but_narrows_for_its_neighbors() {
	let shown = Shown::laid_out(
		|| {
			ButtonGroup::new("group")
				.button(Button::filled("back", "Back"))
				.button(Button::filled("off", "Off").disabled(true))
				.button(Button::filled("next", "Next"))
		},
		80.,
	);
	let buttons = shown.buttons();
	assert_eq!(buttons[1].1, None, "a disabled button presses no value");
	let (Some(first), Some(last)) = (buttons[0].1, buttons[2].1) else {
		panic!("the enabled buttons press values");
	};
	assert_eq!(containers(&shown.frames(&[first, last], 80.)), [
		[0., 4., 128., 40.],
		[140., 4., 80., 40.],
		[232., 4., 128., 40.]
	]);
}

#[test]
fn a_button_alone_in_a_group_does_not_widen() {
	let shown = Shown::laid_out(filled(&["Alone"]), 80.);
	let pressed = presses(&shown);
	assert_eq!(containers(&shown.frames(&pressed, 80.)), [[
		0., 4., 112., 40.
	]]);
}

#[test]
fn a_group_s_button_keeps_the_width_of_its_label_when_it_moves_in_the_row() {
	let swapped = Rc::new(Cell::new(false));
	let mut shown = Shown::new({
		let swapped = Rc::clone(&swapped);
		move || {
			let zero = Button::filled("zero", "Zero");
			let one = Button::filled("one", "One");
			let buttons = if swapped.get() {
				[one, zero]
			} else {
				[zero, one]
			};
			ButtonGroup::new("group").buttons(buttons)
		}
	});
	let one = shown.labels()[1];
	shown.lay_out(one, 88.);
	swapped.set(true);
	shown.refresh();
	let [one, zero] = presses(&shown)[..] else {
		panic!("two buttons press values");
	};
	// One, 120 dp wide, is first now, and widens into Zero by 16 dp. Zero, whose label the host
	// has not laid out, does not widen.
	assert_eq!(containers(&shown.frames(&[one], 88.)), [
		[0., 4., 136., 40.],
		[148., 4., 104., 40.]
	]);
	assert_eq!(containers(&shown.frames(&[zero], 88.)), [
		[0., 4., 120., 40.],
		[132., 4., 120., 40.]
	]);
}

#[test]
fn a_group_widens_its_buttons_by_the_width_of_their_labels_as_the_host_last_laid_them_out() {
	let mut shown = Shown::laid_out(filled(&["One", "Two"]), 30.);
	shown.lay_out_labels(80.);
	let pressed = presses(&shown);
	assert_eq!(containers(&shown.frames(&pressed[..1], 80.)), [
		[0., 4., 128., 40.],
		[140., 4., 96., 40.]
	]);
}

#[test]
fn two_groups_with_buttons_of_the_same_ids_keep_their_presses_and_label_widths_apart() {
	let group = |id: &'static str| {
		ButtonGroup::new(id).buttons(
			["One", "Two"].map(|label| Button::filled(label, label).on_click(|_, _, _| {})),
		)
	};
	let mut shown = Shown::new(move || div().child(group("left")).child(group("right")));
	let pressed = presses(&shown);
	let [left, _, right, _] = pressed[..] else {
		panic!("four buttons press values");
	};
	assert!(
		pressed[..2]
			.iter()
			.all(|value| !pressed[2..].contains(value)),
		"each group's buttons press values of their own: {pressed:?}"
	);
	for label in &shown.labels()[..2] {
		shown.lay_out(*label, 88.);
	}
	assert_ne!(
		shown.frames(&[left], 88.),
		shown.frames(&[], 88.),
		"the left group's pressed button widens"
	);
	assert_eq!(
		shown.frames(&[right], 88.),
		shown.frames(&[], 88.),
		"the right group's does not, as the host has not laid out its labels"
	);
}

#[test]
fn a_group_s_style_is_its_row_s_and_a_button_s_style_is_its_box_s() {
	let shown = Shown::laid_out(
		|| {
			ButtonGroup::new("group")
				.gap_x(px(4.))
				.button(Button::filled("one", "One").mt(px(10.)))
				.button(Button::filled("two", "Two"))
		},
		30.,
	);
	assert_eq!(containers(&shown.frames(&[], 30.)), [
		[0., 14., 62., 40.],
		[66., 4., 62., 40.]
	]);
}

#[test]
fn a_click_on_a_group_s_button_runs_its_handler() {
	let clicked = Rc::new(Cell::new(None));
	let shown = Shown::laid_out(
		{
			let clicked = Rc::clone(&clicked);
			move || {
				let button = |label: &'static str| {
					let clicked = Rc::clone(&clicked);
					Button::filled(label, label).on_click(move |_, _, _| clicked.set(Some(label)))
				};
				ButtonGroup::new("group")
					.button(button("One"))
					.button(button("Two"))
			}
		},
		30.,
	);
	let buttons = shown.buttons();
	let mut app = shown.app;
	app.click(buttons[1].0);
	assert_eq!(clicked.get(), Some("Two"));
}
