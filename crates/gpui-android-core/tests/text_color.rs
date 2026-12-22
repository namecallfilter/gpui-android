//! A text color moves in the texts, text inputs and svgs that take it from an element, as the
//! transition or binding that element gives it says.

mod batches;

use std::borrow::Cow;

use gpui::android::{
	Animated, Bound, Brush, DrivenElement, DrivenValue, StyledExt, TestApp, TextInputState, Timing,
	TransitionElement, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, AssetSource, Entity, Refineable, Result, SharedString, StyleRefinement, Window,
	WindowOptions, blue, div, linear_color_stop, px, red, rgb, svg,
};

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>"#;

struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "icons/icon.svg").then_some(Cow::Borrowed(ICON.as_bytes())))
	}

	fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
		Ok(vec![])
	}
}

/// A view that shows only a label.
struct Label;

impl Render for Label {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		"Label"
	}
}

/// What `build` makes of a value, two inputs and a view of a label.
struct Screen {
	value: Entity<DrivenValue>,
	inputs: [Entity<TextInputState>; 2],
	label: Entity<Label>,
	build: fn(&Screen) -> AnyElement,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.build)(self)
	}
}

/// The ops of each batch that shows `build`'s tree and then each of `then`'s.
fn shown(build: fn(&Screen) -> AnyElement, then: &[fn(&Screen) -> AnyElement]) -> Vec<Vec<String>> {
	let mut app = TestApp::with_assets(Icons);
	let screen = app.update(|cx| {
		let screen = cx.new(|cx| Screen {
			value: cx.new(|cx| DrivenValue::free(0., cx)),
			inputs: [cx.new(TextInputState::new), cx.new(TextInputState::new)],
			label: cx.new(|_| Label),
			build,
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		screen
	});
	let mut shown = vec![batches::batches(&mut app).concat()];
	for &build in then {
		app.update(|cx| {
			screen.update(cx, |screen, cx| {
				screen.build = build;
				cx.notify();
			});
		});
		shown.push(batches::batches(&mut app).concat());
	}
	shown
}

/// The props that `ops` set on `node`.
fn set_on(ops: &[String], node: u32) -> Vec<&str> {
	let prefix = format!("SetProps {{ node: NodeId({node}), props: ");
	ops.iter()
		.filter_map(|op| op.strip_prefix(&prefix))
		.collect()
}

fn spring() -> Timing {
	Timing::spring(400., 0.5)
}

const SPRING: &str = "Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
                      stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 }";

#[test]
fn a_text_moves_its_color_as_the_transition_of_the_element_that_gives_it_says() {
	let shown = shown(
		|_| {
			div()
				.text_color(rgb(0xff_0000))
				.transition(Animated::TextColor, spring())
				.child("Label")
				.into_any_element()
		},
		&[],
	);
	assert_eq!(set_on(&shown[0], 1), [format!(
		"[Set(Text(\"Label\")), Set(TextColor(Rgba(0xff0000ff))), \
		 Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))] }}"
	)]);
	assert_eq!(
		set_on(&shown[0], 0),
		Vec::<&str>::new(),
		"the element's own node has no text color to move"
	);
}

#[test]
fn a_later_transition_of_the_text_color_replaces_an_earlier_one_in_the_texts_that_take_it() {
	let shown = shown(
		|_| {
			div()
				.text_color(rgb(0xff_0000))
				.transition(Animated::TextColor, Timing::spring(800., 1.))
				.transition(Animated::TextColor, spring())
				.child("Label")
				.into_any_element()
		},
		&[],
	);
	assert_eq!(set_on(&shown[0], 1), [format!(
		"[Set(Text(\"Label\")), Set(TextColor(Rgba(0xff0000ff))), \
		 Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))] }}"
	)]);
}

#[test]
fn a_text_in_an_element_that_gives_a_color_or_its_transition_moves_as_that_element_says() {
	let shown = shown(
		|_| {
			div()
				.text_color(rgb(0xff_0000))
				.transition(Animated::TextColor, spring())
				.child(div().text_color(rgb(0x00_00ff)).child("Own color"))
				.child(div().text_size(px(20.)).child("Own size"))
				.child(
					div()
						.transition(Animated::TextColor, Timing::spring(800., 1.))
						.child("Own transition"),
				)
				.into_any_element()
		},
		&[],
	);
	let texts: Vec<Vec<&str>> = [2, 4, 6].map(|node| set_on(&shown[0], node)).into();
	assert_eq!(texts, [
		vec!["[Set(Text(\"Own color\")), Set(TextColor(Rgba(0x0000ffff)))] }".to_owned()],
		vec![format!(
			"[Set(Text(\"Own size\")), Set(TextColor(Rgba(0xff0000ff))), \
			 Set(TextSize(20.0)), Set(Transitions([Transition {{ prop: TextColor, timing: \
			 {SPRING} }}]))] }}"
		)],
		vec![
			"[Set(Text(\"Own transition\")), Set(TextColor(Rgba(0xff0000ff))), \
			 Set(Transitions([Transition { prop: TextColor, timing: Timing { kind: Spring, \
			 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 800.0, \
			 damping_ratio: 1.0, delay: 0.0 } }]))] }"
				.to_owned()
		],
	]);
}

#[test]
fn a_text_input_moves_its_color_as_the_transition_of_the_element_around_it_says() {
	let shown = shown(
		|screen| {
			div()
				.text_color(rgb(0xff_0000))
				.transition(Animated::TextColor, spring())
				.child(text_input(&screen.inputs[0]))
				.into_any_element()
		},
		&[],
	);
	let input = set_on(&shown[0], 1);
	assert_eq!(input.len(), 1);
	assert!(
		input[0].contains(&format!(
			"Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))"
		)),
		"{input:?}"
	);
}

#[test]
fn a_text_input_follows_the_binding_of_the_element_around_it_unless_it_gives_its_own_color() {
	let shown = shown(
		|screen| {
			div()
				.bind(
					&screen.value,
					Bound::text_color([(0., rgb(0xff_0000)), (1., rgb(0x00_00ff))]),
				)
				.child(text_input(&screen.inputs[0]))
				.child(text_input(&screen.inputs[1]).text_color(rgb(0x00_ff00)))
				.into_any_element()
		},
		&[],
	);
	let [follows, own] = [1, 2].map(|node| set_on(&shown[0], node).concat());
	assert!(
		follows.contains(
			"Bind(Binding { value: ValueId(0), mapping: Stops([(0.0, TextColor(Rgba(0xff0000ff))), \
			 (1.0, TextColor(Rgba(0x0000ffff)))]) })"
		),
		"{follows}"
	);
	assert!(
		own.contains("Set(TextColor(Rgba(0x00ff00ff)))") && !own.contains("Bind("),
		"{own}"
	);
}

#[test]
fn a_text_has_the_brush_or_the_color_that_it_is_given_last() {
	let shown = shown(
		|screen| {
			let brush = || {
				Brush::linear_gradient(90., [
					linear_color_stop(red(), 0.),
					linear_color_stop(blue(), 1.),
				])
			};
			let mut refined = div().text_brush(brush());
			refined
				.style()
				.refine(&StyleRefinement::default().text_color(red()));
			let mut field = div();
			field.style().text.color = Some(red());
			div()
				.text_brush(brush())
				.child(div().text_size(px(20.)).child("Own size"))
				.child(div().text_color(red()).child("Own color"))
				.child(div().text_brush(red()).child("Own solid brush"))
				.child(div().text_color(red()).text_brush(brush()).child("Both"))
				.child(refined.child("Refined with a color"))
				.child(field.child("Color without its method"))
				.child(
					div()
						.bind(&screen.value, Bound::text_color([(0., red())]))
						.child("Bound color"),
				)
				.child(text_input(&screen.inputs[0]))
				.into_any_element()
		},
		&[],
	);
	let brushed = |node| {
		let props = set_on(&shown[0], node).concat();
		assert!(!props.is_empty(), "node {node} is sent its text");
		props.contains("TextBrush(")
	};
	assert_eq!([2, 4, 6, 8, 10, 12, 14, 15].map(brushed), [
		true, false, false, true, false, false, false, false
	]);
}

#[test]
fn an_svg_moves_its_color_as_the_element_that_gives_it_its_color_says() {
	let shown = shown(
		|screen| {
			div()
				.child(
					div()
						.text_color(rgb(0x00_00ff))
						.transition(Animated::TextColor, spring())
						.child(svg().path("icons/icon.svg").text_color(rgb(0xff_0000)))
						.child(
							svg()
								.path("icons/icon.svg")
								.text_color(rgb(0xff_0000))
								.transition(Animated::TextColor, spring()),
						),
				)
				.child(
					div()
						.bind(
							&screen.value,
							Bound::text_color([(0., rgb(0xff_0000)), (1., rgb(0x00_00ff))]),
						)
						.child(svg().path("icons/icon.svg").text_color(rgb(0xff_0000)))
						.child(svg().path("icons/icon.svg")),
				)
				.child(
					div()
						.text_color(rgb(0x00_00ff))
						.transition(Animated::TextColor, spring())
						.child(svg().path("icons/icon.svg")),
				)
				.into_any_element()
		},
		&[],
	);
	let svgs: Vec<Vec<&str>> = [2, 3, 5, 6, 8].map(|node| set_on(&shown[0], node)).into();
	assert_eq!(svgs, [
		vec![format!(
			"[Set(TextColor(Rgba(0xff0000ff))), Set(SvgDocument({ICON:?}))] }}"
		)],
		vec![format!(
			"[Set(TextColor(Rgba(0xff0000ff))), Set(SvgDocument({ICON:?})), \
			 Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))] }}"
		)],
		vec![format!(
			"[Set(TextColor(Rgba(0xff0000ff))), Set(SvgDocument({ICON:?}))] }}"
		)],
		vec![format!(
			"[Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, \
			 TextColor(Rgba(0xff0000ff))), (1.0, TextColor(Rgba(0x0000ffff)))]) }}), \
			 Set(SvgDocument({ICON:?}))] }}"
		)],
		vec![format!(
			"[Set(TextColor(Rgba(0x0000ffff))), Set(SvgDocument({ICON:?})), \
			 Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))] }}"
		)],
	]);
}

#[test]
fn the_texts_of_a_view_move_as_the_element_around_the_view_says_and_stop_as_it_stops() {
	let shown = shown(
		|screen| {
			div()
				.text_color(rgb(0xff_0000))
				.transition(Animated::TextColor, spring())
				.child(screen.label.clone())
				.into_any_element()
		},
		&[|screen| {
			div()
				.text_color(rgb(0xff_0000))
				.child(screen.label.clone())
				.into_any_element()
		}],
	);
	assert_eq!(set_on(&shown[0], 1), [format!(
		"[Set(Text(\"Label\")), Set(TextColor(Rgba(0xff0000ff))), \
		 Set(Transitions([Transition {{ prop: TextColor, timing: {SPRING} }}]))] }}"
	)]);
	assert_eq!(set_on(&shown[1], 1), ["[Reset(Transitions)] }"]);
}

#[test]
fn a_text_follows_the_binding_of_the_text_color_of_the_element_around_it() {
	let shown = shown(
		|screen| {
			div()
				.bind(
					&screen.value,
					Bound::text_color([(0., rgb(0xff_0000)), (1., rgb(0x00_00ff))]),
				)
				.child("Label")
				.into_any_element()
		},
		&[],
	);
	assert_eq!(set_on(&shown[0], 1), [
		"[Set(Text(\"Label\")), Bind(Binding { value: ValueId(0), mapping: Stops([(0.0, \
		 TextColor(Rgba(0xff0000ff))), (1.0, TextColor(Rgba(0x0000ffff)))]) })] }"
	]);
	assert_eq!(
		set_on(&shown[0], 0),
		Vec::<&str>::new(),
		"the element's own node has no text color to bind"
	);
}

#[test]
fn two_svgs_follow_one_value_each_through_stops_of_its_own_and_are_drawn_with_no_color_given() {
	let shown = shown(
		|screen| {
			div()
				.child(svg().path("icons/icon.svg").bind(
					&screen.value,
					Bound::text_color([(0., rgb(0xff_0000)), (1., rgb(0x00_00ff))]),
				))
				.child(svg().path("icons/icon.svg").bind(
					&screen.value,
					Bound::text_color([(0., rgb(0x00_ff00)), (1., rgb(0xff_ffff))]),
				))
				.into_any_element()
		},
		&[],
	);
	let svgs: Vec<Vec<&str>> = [1, 2].map(|node| set_on(&shown[0], node)).into();
	assert_eq!(svgs, [
		vec![format!(
			"[Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, \
			 TextColor(Rgba(0xff0000ff))), (1.0, TextColor(Rgba(0x0000ffff)))]) }}), \
			 Set(SvgDocument({ICON:?}))] }}"
		)],
		vec![format!(
			"[Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, \
			 TextColor(Rgba(0x00ff00ff))), (1.0, TextColor(Rgba(0xffffffff)))]) }}), \
			 Set(SvgDocument({ICON:?}))] }}"
		)],
	]);
}
