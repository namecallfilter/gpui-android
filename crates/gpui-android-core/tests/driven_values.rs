//! A driven value lives on the host from the batch that first binds a prop to it until a batch
//! after its last handle is dropped, and the app's sets reach the host without a render.

mod batches;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use gpui::android::{
	self, Animated, AttachmentId, BatchSeq, Bound, Corner, DragEnded, DrivenElement, DrivenValue,
	Edge, Host, HostEvent, NodeId, PointerPhase, Repeat, Settled, StyledExt, TestApp, Timing,
	TransitionElement, ValueId,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Axis, Entity, MouseButton, Subscription, Window, WindowOptions,
	black, div, px, relative, white,
};

/// Shows what `build` makes of the value it holds, and counts its renders.
struct Screen {
	value: Option<Entity<DrivenValue>>,
	build: fn(Option<&Entity<DrivenValue>>) -> AnyElement,
	/// Whether the render reads the value's number.
	read: bool,
	/// The number that the next render animates the value to, if any.
	animate: Option<f32>,
	renders: usize,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		self.renders += 1;
		if self.read
			&& let Some(value) = &self.value
		{
			let _ = value.read(cx).number();
		}
		if let Some(target) = self.animate.take()
			&& let Some(value) = &self.value
		{
			let animation = value.update(cx, |value, cx| {
				value.animate_to(target, Timing::spring(400., 0.5), cx)
			});
			animation.detach();
		}
		(self.build)(self.value.as_ref())
	}
}

/// Opens a window that shows what `build` makes of a free value at `number`.
fn open(
	app: &mut TestApp, number: f32, build: fn(Option<&Entity<DrivenValue>>) -> AnyElement,
) -> (Entity<Screen>, Entity<DrivenValue>) {
	open_value(app, |cx| DrivenValue::free(number, cx), build)
}

/// Opens a window that shows what `build` makes of the value that `make` makes.
fn open_value(
	app: &mut TestApp, make: impl FnOnce(&mut Context<DrivenValue>) -> DrivenValue,
	build: fn(Option<&Entity<DrivenValue>>) -> AnyElement,
) -> (Entity<Screen>, Entity<DrivenValue>) {
	app.update(|cx| {
		let value = cx.new(make);
		let screen = cx.new(|_| Screen {
			value: Some(value.clone()),
			build,
			read: false,
			animate: None,
			renders: 0,
		});
		let root = screen.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(screen, value)
	})
}

fn looping(cx: &mut Context<DrivenValue>) -> DrivenValue {
	DrivenValue::looping(Duration::from_millis(1500), Repeat::Reverse, cx)
}

fn fade() -> Bound {
	Bound::opacity([(0., 0.), (1., 1.)])
}

/// A box whose opacity follows the value, if there is one.
fn faded(value: Option<&Entity<DrivenValue>>) -> AnyElement {
	let faded = div().size(px(10.));
	match value {
		Some(value) => faded.bind(value, fade()).into_any_element(),
		None => faded.into_any_element(),
	}
}

const BIND_FADE: &str = "Bind(Binding { value: ValueId(0), mapping: Stops([(0.0, Opacity(0.0)), \
                         (1.0, Opacity(1.0))]) })";

fn set(app: &mut TestApp, value: &Entity<DrivenValue>, number: f32) {
	app.update(|cx| value.update(cx, |value, cx| value.set(number, cx)));
}

fn number(app: &mut TestApp, value: &Entity<DrivenValue>) -> f32 {
	app.update(|cx| value.read(cx).number())
}

fn renders(app: &mut TestApp, screen: &Entity<Screen>) -> usize {
	app.update(|cx| screen.read(cx).renders)
}

/// The `SetProps` ops of the batches sent since the last were taken.
fn set_props(app: &mut TestApp) -> Vec<String> {
	batches::batches(app)
		.concat()
		.into_iter()
		.filter(|op| op.starts_with("SetProps"))
		.collect()
}

/// Has the screen show what `build` makes of the value it holds, or of none if `drop`, from the
/// next render on.
fn show(
	app: &mut TestApp, screen: &Entity<Screen>,
	build: fn(Option<&Entity<DrivenValue>>) -> AnyElement, drop: bool,
) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.build = build;
			if drop {
				screen.value = None;
			}
			cx.notify();
		});
	});
}

#[test]
fn a_value_is_created_before_the_prop_bound_to_it_and_deleted_after_its_last_handle_drops() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0.5, faded);
	assert_eq!(batches::batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.5, source: Free }",
		"Create { node: NodeId(0), kind: Container }",
		&format!(
			"SetProps {{ node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), {BIND_FADE}] }}"
		),
		"SetRoot { node: NodeId(0) }",
	]);

	drop(value);
	show(&mut app, &screen, faded, true);
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Opacity)] }",
		"DeleteValue { value: ValueId(0) }",
	]);
}

#[test]
fn a_value_the_app_still_holds_stays_on_the_host_once_no_prop_is_bound_to_it() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	show(&mut app, &screen, |_| div().into_any_element(), false);
	let unbound = batches::batches(&mut app).concat();
	assert!(
		unbound.iter().all(|op| !op.contains("Value")),
		"the screen holds the value, so the host keeps it: {unbound:?}"
	);

	app.update(|cx| screen.update(cx, |screen, _| screen.value = None));
	drop(value);
	app.update(App::refresh_windows);
	assert_eq!(batches::batches(&mut app).concat(), [
		"DeleteValue { value: ValueId(0) }"
	]);
}

#[test]
fn no_id_names_a_second_value() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	drop(value);
	show(&mut app, &screen, faded, true);
	app.take_batches();
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		screen.update(cx, |screen, cx| {
			screen.value = Some(value);
			cx.notify();
		});
	});
	let ops = batches::batches(&mut app).concat();
	assert_eq!(
		ops[0],
		"CreateValue { value: ValueId(1), number: 0.0, source: Free }"
	);
}

#[test]
fn a_prop_that_is_bound_has_no_other_value_until_it_is_unbound() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., |_| div().opacity(0.5).into_any_element());
	app.take_batches();

	show(&mut app, &screen, faded, false);
	assert_eq!(batches::batches(&mut app).concat(), [
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }",
		&format!(
			"SetProps {{ node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), {BIND_FADE}] }}"
		),
	]);

	show(
		&mut app,
		&screen,
		|_| div().opacity(0.5).into_any_element(),
		false,
	);
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Width), Reset(Height), Set(Opacity(0.5))] }"
	]);

	show(&mut app, &screen, faded, false);
	app.take_batches();
	show(
		&mut app,
		&screen,
		|_| div().size(px(10.)).into_any_element(),
		false,
	);
	assert_eq!(
		batches::batches(&mut app).concat(),
		["SetProps { node: NodeId(0), props: [Reset(Opacity)] }"],
		"a prop that goes back to its default from a binding is reset"
	);
}

/// For each prop that can be bound, a debug build panics on an element that binds it and whose
/// style gives it a value, with "the element's {prop:?} is bound to a value, so its style gives it
/// no other value". The style gives no other prop a value, apart from a border gap's, whose edge,
/// start and length `border_gap` gives together.
#[cfg(debug_assertions)]
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
mod a_debug_build_panics_on_a_bound_prop_that_the_style_gives_a_value {
	use gpui::android::{Bound, Corner, DrivenElement, Edge, StyledExt, TestApp};
	use gpui::prelude::*;
	use gpui::{Axis, Div, div, px};

	use super::open;

	macro_rules! panics {
		($($test:ident: $message:literal, $style:expr, $bound:expr;)*) => {$(
			#[test]
			#[should_panic(expected = $message)]
			fn $test() {
				let mut app = TestApp::new();
				open(&mut app, 0., |value| {
					let value = value.expect("the screen holds a value");
					let style: fn(Div) -> Div = $style;
					style(div()).bind(value, $bound).into_any_element()
				});
			}
		)*};
	}

	panics! {
		opacity: "the element's Opacity is bound to a value, so its style gives it no other value",
			|this| this.opacity(0.5),
			Bound::opacity([(0., 1.)]);
		translate_x: "the element's TranslateX is bound to a value, so its style gives it no other value",
			|this| this.translate_x(px(1.)),
			Bound::translate_x([(0., px(2.))]);
		translate_y: "the element's TranslateY is bound to a value, so its style gives it no other value",
			|this| this.translate_y(px(1.)),
			Bound::translate_y([(0., px(2.))]);
		scale_x: "the element's ScaleX is bound to a value, so its style gives it no other value",
			|this| this.scale_x(2.),
			Bound::scale_x([(0., 1.)]);
		scale_y: "the element's ScaleY is bound to a value, so its style gives it no other value",
			|this| this.scale_y(2.),
			Bound::scale_y([(0., 1.)]);
		rotate: "the element's Rotate is bound to a value, so its style gives it no other value",
			|this| this.rotate(90.),
			Bound::rotate([(0., 0.)]);
		background: "the element's Background is bound to a value, so its style gives it no other value",
			|this| this.bg(gpui::red()),
			Bound::background([(0., gpui::blue())]);
		border_color: "the element's BorderColor is bound to a value, so its style gives it no other value",
			|this| this.border_color(gpui::red()),
			Bound::border_color([(0., gpui::blue())]);
		text_color: "the element's TextColor is bound to a value, so its style gives it no other value",
			|this| this.text_color(gpui::red()),
			Bound::text_color([(0., gpui::blue())]);
		top_left_radius: "the element's CornerRadius(TopLeft) is bound to a value, so its style gives it no other value",
			|this| this.rounded_tl(px(1.)),
			Bound::corner_radius(Corner::TopLeft, [(0., px(2.))]);
		top_right_radius: "the element's CornerRadius(TopRight) is bound to a value, so its style gives it no other value",
			|this| this.rounded_tr(px(1.)),
			Bound::corner_radius(Corner::TopRight, [(0., px(2.))]);
		bottom_right_radius: "the element's CornerRadius(BottomRight) is bound to a value, so its style gives it no other value",
			|this| this.rounded_br(px(1.)),
			Bound::corner_radius(Corner::BottomRight, [(0., px(2.))]);
		bottom_left_radius: "the element's CornerRadius(BottomLeft) is bound to a value, so its style gives it no other value",
			|this| this.rounded_bl(px(1.)),
			Bound::corner_radius(Corner::BottomLeft, [(0., px(2.))]);
		width: "the element's Width is bound to a value, so its style gives it no other value",
			|this| this.w(px(1.)),
			Bound::width([(0., px(2.))]);
		height: "the element's Height is bound to a value, so its style gives it no other value",
			|this| this.h(px(1.)),
			Bound::height([(0., px(2.))]);
		padding_top: "the element's Padding(Top) is bound to a value, so its style gives it no other value",
			|this| this.pt(px(1.)),
			Bound::padding(Edge::Top, [(0., px(2.))]);
		padding_right: "the element's Padding(Right) is bound to a value, so its style gives it no other value",
			|this| this.pr(px(1.)),
			Bound::padding(Edge::Right, [(0., px(2.))]);
		padding_bottom: "the element's Padding(Bottom) is bound to a value, so its style gives it no other value",
			|this| this.pb(px(1.)),
			Bound::padding(Edge::Bottom, [(0., px(2.))]);
		padding_left: "the element's Padding(Left) is bound to a value, so its style gives it no other value",
			|this| this.pl(px(1.)),
			Bound::padding(Edge::Left, [(0., px(2.))]);
		margin_top: "the element's Margin(Top) is bound to a value, so its style gives it no other value",
			|this| this.mt(px(1.)),
			Bound::margin(Edge::Top, [(0., px(2.))]);
		margin_right: "the element's Margin(Right) is bound to a value, so its style gives it no other value",
			|this| this.mr(px(1.)),
			Bound::margin(Edge::Right, [(0., px(2.))]);
		margin_bottom: "the element's Margin(Bottom) is bound to a value, so its style gives it no other value",
			|this| this.mb(px(1.)),
			Bound::margin(Edge::Bottom, [(0., px(2.))]);
		margin_left: "the element's Margin(Left) is bound to a value, so its style gives it no other value",
			|this| this.ml(px(1.)),
			Bound::margin(Edge::Left, [(0., px(2.))]);
		column_gap: "the element's Gap(Horizontal) is bound to a value, so its style gives it no other value",
			|this| this.gap_x(px(1.)),
			Bound::gap(Axis::Horizontal, [(0., px(2.))]);
		row_gap: "the element's Gap(Vertical) is bound to a value, so its style gives it no other value",
			|this| this.gap_y(px(1.)),
			Bound::gap(Axis::Vertical, [(0., px(2.))]);
		border_top_width: "the element's BorderWidth(Top) is bound to a value, so its style gives it no other value",
			|this| this.border_t_1(),
			Bound::border_width(Edge::Top, [(0., px(2.))]);
		border_right_width: "the element's BorderWidth(Right) is bound to a value, so its style gives it no other value",
			|this| this.border_r_1(),
			Bound::border_width(Edge::Right, [(0., px(2.))]);
		border_bottom_width: "the element's BorderWidth(Bottom) is bound to a value, so its style gives it no other value",
			|this| this.border_b_1(),
			Bound::border_width(Edge::Bottom, [(0., px(2.))]);
		border_left_width: "the element's BorderWidth(Left) is bound to a value, so its style gives it no other value",
			|this| this.border_l_1(),
			Bound::border_width(Edge::Left, [(0., px(2.))]);
		border_gap_start: "the element's BorderGapStart is bound to a value, so its style gives it no other value",
			|this| this.border_gap(Edge::Top, px(1.), px(2.)),
			Bound::border_gap_start([(0., px(2.))]);
		border_gap_length: "the element's BorderGapLength is bound to a value, so its style gives it no other value",
			|this| this.border_gap(Edge::Top, px(1.), px(2.)),
			Bound::border_gap_length([(0., px(2.))]);
		elevation: "the element's Elevation is bound to a value, so its style gives it no other value",
			|this| this.elevation(px(1.)),
			Bound::elevation([(0., px(2.))]);
		blur: "the element's Blur is bound to a value, so its style gives it no other value",
			|this| this.blur(px(1.)),
			Bound::blur([(0., px(2.))]);
		hidden: "the element's Hidden is bound to a value, so its style gives it no other value",
			|this| this.invisible(),
			Bound::hidden_at(0.5);
	}
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Background is bound to a value, so it has no other value while pressed"]
fn a_debug_build_panics_on_a_bound_prop_that_the_pressed_style_gives_a_value() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.id("button")
			.active(|style| style.bg(gpui::red()))
			.bind(value, Bound::background([(0., gpui::blue())]))
			.into_any_element()
	});
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Background is bound to a value, so it has no other value while pressed"]
fn a_debug_build_panics_on_a_bound_prop_that_the_group_active_style_gives_a_value() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.id("pill")
			.group_active("item", |style| style.bg(gpui::red()))
			.bind(value, Bound::background([(0., gpui::blue())]))
			.into_any_element()
	});
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Background is bound to a value, so it has no other value while pressed or focused"]
fn a_debug_build_panics_on_a_bound_prop_that_the_focus_visible_style_gives_a_value() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.focus_visible(|style| style.bg(gpui::red()))
			.bind(value, Bound::background([(0., gpui::blue())]))
			.into_any_element()
	});
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Opacity is bound to a value, so its entrance starts it from no other"]
fn a_debug_build_panics_on_a_bound_prop_that_the_entrance_gives_a_value() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.entrance(|style| style.opacity(0.))
			.bind(value, fade())
			.into_any_element()
	});
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's Opacity is bound to a value, so its exit takes it to no other"]
fn a_debug_build_panics_on_a_bound_prop_that_the_exit_gives_a_value() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.exit(|style| style.opacity(0.))
			.bind(value, fade())
			.into_any_element()
	});
}

#[test]
fn each_layout_prop_is_bound_to_a_value_through_stops_of_lengths() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		let edges = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];
		let mut element = div()
			.bind(value, Bound::width([(0., relative(0.5))]))
			.bind(value, Bound::height([(0., px(1.))]));
		for (edge, padding) in edges.into_iter().zip([2., 3., 4., 5.]) {
			element = element.bind(value, Bound::padding(edge, [(0., px(padding))]));
		}
		for (edge, margin) in edges.into_iter().zip([6., 7., 8., 9.]) {
			element = element.bind(value, Bound::margin(edge, [(0., px(margin))]));
		}
		element
			.bind(value, Bound::gap(Axis::Horizontal, [(0., px(10.))]))
			.bind(value, Bound::gap(Axis::Vertical, [(0., px(11.))]))
			.into_any_element()
	});
	let props = set_props(&mut app);
	let bound = [
		"Width(Fraction(0.5))",
		"Height(Dp(1.0))",
		"PaddingTop(Dp(2.0))",
		"PaddingRight(Dp(3.0))",
		"PaddingBottom(Dp(4.0))",
		"PaddingLeft(Dp(5.0))",
		"MarginTop(Dp(6.0))",
		"MarginRight(Dp(7.0))",
		"MarginBottom(Dp(8.0))",
		"MarginLeft(Dp(9.0))",
		"ColumnGap(Dp(10.0))",
		"RowGap(Dp(11.0))",
	]
	.map(|prop| format!("Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, {prop})]) }})"));
	assert_eq!(props, [format!(
		"SetProps {{ node: NodeId(0), props: [{}] }}",
		bound.join(", ")
	)]);
}

#[test]
fn each_width_of_a_border_is_bound_to_a_value_through_stops_of_lengths() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		let edges = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];
		let mut element = div();
		for (edge, width) in edges.into_iter().zip([1., 2., 3., 4.]) {
			element = element.bind(
				value,
				Bound::border_width(edge, [(0., px(0.)), (1., px(width))]),
			);
		}
		element.into_any_element()
	});
	let bound = [
		("BorderTopWidth", 1.),
		("BorderRightWidth", 2.),
		("BorderBottomWidth", 3.),
		("BorderLeftWidth", 4.),
	]
	.map(|(prop, width)| {
		format!(
			"Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, {prop}(0.0)), (1.0, {prop}({width:?}))]) }})"
		)
	});
	assert_eq!(set_props(&mut app), [format!(
		"SetProps {{ node: NodeId(0), props: [{}] }}",
		bound.join(", ")
	)]);
}

#[test]
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
fn the_gap_in_a_border_is_bound_to_a_value_through_stops_of_lengths_along_the_edge_its_style_gives()
{
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.border_gap_edge(Edge::Bottom)
			.bind(
				value,
				Bound::border_gap_start([(0., px(2.)), (1., px(16.))]),
			)
			.bind(
				value,
				Bound::border_gap_length([(0., px(0.)), (1., px(40.))]),
			)
			.into_any_element()
	});
	assert_eq!(set_props(&mut app), [
		"SetProps { node: NodeId(0), props: [Set(BorderGapEdge(Bottom)), Bind(Binding { value: \
		 ValueId(0), mapping: Stops([(0.0, BorderGapStart(2.0)), (1.0, BorderGapStart(16.0))]) \
		 }), Bind(Binding { value: ValueId(0), mapping: Stops([(0.0, BorderGapLength(0.0)), \
		 (1.0, BorderGapLength(40.0))]) })] }"
	]);
}

#[test]
fn each_drawn_prop_is_bound_to_a_value_through_stops() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		let mut element = div()
			.bind(value, Bound::background([(0., black())]))
			.bind(value, Bound::border_color([(0., white())]))
			.bind(value, Bound::opacity([(0., 0.5)]));
		let corners = [
			Corner::TopLeft,
			Corner::TopRight,
			Corner::BottomRight,
			Corner::BottomLeft,
		];
		for (corner, radius) in corners.into_iter().zip([1., 2., 3., 4.]) {
			element = element.bind(value, Bound::corner_radius(corner, [(0., px(radius))]));
		}
		element
			.bind(value, Bound::translate_x([(0., px(5.))]))
			.bind(value, Bound::translate_y([(0., px(6.))]))
			.bind(value, Bound::scale_x([(0., 7.)]))
			.bind(value, Bound::scale_y([(0., 8.)]))
			.bind(value, Bound::rotate([(0., 9.)]))
			.bind(value, Bound::elevation([(0., px(10.))]))
			.bind(value, Bound::blur([(0., px(11.))]))
			.into_any_element()
	});
	let bound = [
		"Background(Rgba(0x000000ff))",
		"BorderColor(Rgba(0xffffffff))",
		"Opacity(0.5)",
		"TopLeftRadius(1.0)",
		"TopRightRadius(2.0)",
		"BottomRightRadius(3.0)",
		"BottomLeftRadius(4.0)",
		"TranslateX(Dp(5.0))",
		"TranslateY(Dp(6.0))",
		"ScaleX(7.0)",
		"ScaleY(8.0)",
		"Rotation(9.0)",
		"Elevation(10.0)",
		"Blur(11.0)",
	]
	.map(|prop| format!("Bind(Binding {{ value: ValueId(0), mapping: Stops([(0.0, {prop})]) }})"));
	assert_eq!(set_props(&mut app), [format!(
		"SetProps {{ node: NodeId(0), props: [{}] }}",
		bound.join(", ")
	)]);
}

#[test]
fn a_bound_opacity_is_kept_from_0_to_1() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.bind(value, Bound::opacity([(0., -0.5), (1., 1.5)]))
			.into_any_element()
	});
	assert_eq!(set_props(&mut app), [
		"SetProps { node: NodeId(0), props: [Bind(Binding { value: ValueId(0), mapping: \
		 Stops([(0.0, Opacity(0.0)), (1.0, Opacity(1.0))]) })] }"
	]);
}

#[test]
fn a_later_binding_of_a_prop_replaces_the_one_before() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.bind(value, Bound::hidden_at(0.))
			.bind(value, Bound::hidden_at(1.))
			.into_any_element()
	});
	let props = set_props(&mut app);
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Bind(Binding { value: ValueId(0), mapping: HiddenAt(1.0) })] }"
	]);
}

#[test]
fn a_set_reaches_the_host_without_a_render() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	let rendered = renders(&mut app, &screen);

	app.update(|cx| {
		value.update(cx, |value, cx| {
			value.set(0.25, cx);
			value.set(0.75, cx);
		});
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetValue { value: ValueId(0), number: 0.75 }"
	]]);
	assert_eq!(renders(&mut app, &screen), rendered);
	assert_eq!(number(&mut app, &value), 0.75);
}

#[test]
fn the_host_tells_of_a_value_while_the_app_observes_it() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	app.take_batches();

	let observed = Rc::new(Cell::new(0));
	let subscription: Subscription = app.update(|cx| {
		let observed = Rc::clone(&observed);
		cx.observe(&value, move |_, _| observed.set(observed.get() + 1))
	});
	assert_eq!(batches::batches(&mut app), [[
		"ObserveValue { value: ValueId(0), observed: true }"
	]]);

	app.value_changed(ValueId(0), 0.5);
	assert_eq!(number(&mut app, &value), 0.5);
	assert_eq!(observed.get(), 1, "the observer is told");

	drop(subscription);
	app.update(|_| {});
	assert_eq!(batches::batches(&mut app), [[
		"ObserveValue { value: ValueId(0), observed: false }"
	]]);
}

/// Counts the notifications of `value` from here on.
fn count_notifications(
	app: &mut TestApp, value: &Entity<DrivenValue>,
) -> (Rc<Cell<u32>>, Subscription) {
	let notified = Rc::new(Cell::new(0));
	let subscription = app.update(|cx| {
		let notified = Rc::clone(&notified);
		cx.observe(value, move |_, _| notified.set(notified.get() + 1))
	});
	(notified, subscription)
}

#[test]
fn the_host_telling_of_the_number_the_app_has_notifies_no_one() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	let (notified, _subscription) = count_notifications(&mut app, &value);

	app.value_changed(ValueId(0), 0.5);
	app.value_changed(ValueId(0), 0.5);
	assert_eq!(notified.get(), 1, "the observer hears of 0.5 once");
}

#[test]
fn a_drag_that_ends_at_the_number_the_app_has_is_heard_of_with_no_notification() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	let (notified, _observation) = count_notifications(&mut app, &value);
	let ended = Rc::new(Cell::new(None));
	let _subscription: Subscription = app.update(|cx| {
		let ended = Rc::clone(&ended);
		cx.subscribe(&value, move |_, drag: &DragEnded, _| ended.set(Some(*drag)))
	});

	app.value_changed(ValueId(0), 0.5);
	let settled = DragEnded::Settled {
		snap: None,
		number: 0.5,
	};
	app.drag_ended(ValueId(0), settled);
	assert_eq!(
		ended.get(),
		Some(settled),
		"the subscriber hears the drag end"
	);
	assert_eq!(notified.get(), 1, "the observer hears of 0.5 once");
}

#[test]
fn a_value_that_a_view_read_in_a_render_is_observed() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., faded);
	let ops = batches::batches(&mut app).concat();
	assert!(
		!ops.iter().any(|op| op.starts_with("ObserveValue")),
		"binding a prop to a value reads nothing of it: {ops:?}"
	);

	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.read = true;
			cx.notify();
		});
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"ObserveValue { value: ValueId(0), observed: true }"
	]);
	let rendered = renders(&mut app, &screen);
	app.value_changed(ValueId(0), 0.5);
	assert_eq!(
		renders(&mut app, &screen),
		rendered + 1,
		"the view is rendered again with the host's number"
	);
}

#[test]
fn a_report_made_before_the_host_applied_a_set_is_dropped() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	app.hold_acknowledgements();

	set(&mut app, &value, 1.);
	// The host moved the value before it applied the batch that sets it.
	app.value_changed(ValueId(0), 0.3);
	assert_eq!(number(&mut app, &value), 1.);

	let [batch] = app.take_batches().try_into().expect("the set is one batch");
	let header = gpui_android_wire::Batch::parse(&batch)
		.expect("the engine writes well-formed batches")
		.header();
	app.send(HostEvent::Applied {
		attachment: header.attachment,
		seq: header.seq,
	});
	app.value_changed(ValueId(0), 0.7);
	assert_eq!(
		number(&mut app, &value),
		0.7,
		"a report made after it is not"
	);
}

#[test]
fn a_host_that_attaches_is_given_every_value_the_app_holds_at_the_app_s_number() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	let _subscription = app.update(|cx| cx.observe(&value, |_, _| {}));
	app.take_batches();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	set(&mut app, &value, 0.5);
	// The screen still holds the value, but binds no prop to it from here on.
	show(
		&mut app,
		&screen,
		|_| div().size(px(10.)).into_any_element(),
		false,
	);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches::batches(&mut app), [[
		"CreateValue { value: ValueId(0), number: 0.5, source: Free }",
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0)))] }",
		"SetRoot { node: NodeId(0) }",
		"ObserveValue { value: ValueId(0), observed: true }",
	]]);
}

#[test]
fn a_value_dropped_while_no_host_is_attached_is_not_given_to_the_next() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	drop(value);
	show(&mut app, &screen, faded, true);

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(batches::batches(&mut app), [[
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0)))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
#[should_panic = "a binding has at least one stop"]
fn a_binding_without_stops_is_refused_where_it_is_built() {
	let _ = Bound::opacity([]);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn a_binding_whose_stops_are_out_of_order_is_refused_where_it_is_built() {
	let _ = Bound::scale_x([(1., 1.), (0., 0.5)]);
}

#[test]
#[should_panic = "an element is hidden at a finite number"]
fn an_element_hidden_at_no_number_is_refused_where_it_is_built() {
	let _ = Bound::hidden_at(f32::NAN);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic = "the element's ScaleY is bound to a value, so no transition moves it"]
fn a_debug_build_panics_on_a_bound_prop_that_a_transition_moves() {
	let mut app = TestApp::new();
	open(&mut app, 0., |value| {
		let value = value.expect("the screen holds a value");
		div()
			.transition(Animated::Scale, Timing::spring(16., 0.4))
			.bind(value, Bound::scale_y([(0., 1.)]))
			.into_any_element()
	});
}

#[test]
fn values_are_given_to_the_host_in_the_order_props_are_bound_to_them() {
	let mut app = TestApp::new();
	let (screen, first) = open(&mut app, 0., |_| div().into_any_element());
	app.update(|cx| {
		let second = cx.new(|cx| DrivenValue::free(1., cx));
		screen.update(cx, |screen, cx| {
			screen.value = Some(second);
			screen.build = faded;
			cx.notify();
		});
	});
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.value = Some(first);
			cx.notify();
		});
	});
	let values: Vec<String> = batches::batches(&mut app)
		.concat()
		.into_iter()
		.filter(|op| op.contains("Value {"))
		.collect();
	assert_eq!(values, [
		"CreateValue { value: ValueId(1), number: 1.0, source: Free }",
		"CreateValue { value: ValueId(0), number: 0.0, source: Free }",
		"DeleteValue { value: ValueId(1) }",
	]);
}

#[test]
fn a_report_made_while_a_set_waits_for_a_batch_is_dropped() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	app.hold_acknowledgements();
	show(
		&mut app,
		&screen,
		|value| {
			let value = value.expect("the screen holds a value");
			div().size(px(20.)).bind(value, fade()).into_any_element()
		},
		false,
	);
	set(&mut app, &value, 1.);
	app.value_changed(ValueId(0), 0.3);
	assert_eq!(number(&mut app, &value), 1.);

	let [batch] = app
		.take_batches()
		.try_into()
		.expect("the resize is one batch");
	let header = gpui_android_wire::Batch::parse(&batch)
		.expect("the engine writes well-formed batches")
		.header();
	app.send(HostEvent::Applied {
		attachment: header.attachment,
		seq: header.seq,
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetValue { value: ValueId(0), number: 1.0 }"
	]]);
}

#[test]
fn a_looping_value_is_given_to_each_host_with_its_period_and_how_it_repeats() {
	const CREATE_LOOPING: &str = "CreateValue { value: ValueId(0), number: 0.0, source: Looping { \
	                              period: 1500.0, repeat: Reverse } }";
	let mut app = TestApp::new();
	let (_screen, value) = open_value(&mut app, looping, faded);
	assert_eq!(batches::batches(&mut app).concat()[0], CREATE_LOOPING);

	app.value_changed(ValueId(0), 0.25);
	assert_eq!(number(&mut app, &value), 0.25, "the host moves it");

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(
		batches::batches(&mut app).concat()[0],
		CREATE_LOOPING.replace("number: 0.0", "number: 0.25")
	);
}

#[test]
#[should_panic = "only the host moves a value that is not free"]
fn setting_a_looping_value_panics() {
	let mut app = TestApp::new();
	let (_screen, value) = open_value(&mut app, looping, faded);
	set(&mut app, &value, 0.5);
}

#[test]
#[should_panic = "a looping value takes some time to loop"]
fn a_looping_value_with_no_period_is_refused_where_it_is_made() {
	let mut app = TestApp::new();
	open_value(
		&mut app,
		|cx| DrivenValue::looping(Duration::ZERO, Repeat::Restart, cx),
		faded,
	);
}

#[test]
#[should_panic = "a driven value is a finite number"]
fn a_free_value_at_no_number_is_refused_where_it_is_made() {
	let mut app = TestApp::new();
	open(&mut app, f32::NAN, faded);
}

const ANIMATE_TO_1: &str = "AnimateValue { value: ValueId(0), token: 1, target: 1.0, timing: Timing { \
                            kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, \
                            stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } }";

/// Has the value animate to `target`, and returns where the animation's task puts how it settled
/// once it resolves.
fn animate(
	app: &mut TestApp, value: &Entity<DrivenValue>, target: f32,
) -> Rc<Cell<Option<Settled>>> {
	let task = app.update(|cx| {
		value.update(cx, |value, cx| {
			value.animate_to(target, Timing::spring(400., 0.5), cx)
		})
	});
	let settled = Rc::new(Cell::new(None));
	let resolved = Rc::clone(&settled);
	app.update(|cx| {
		cx.foreground_executor()
			.spawn(async move { resolved.set(Some(task.await)) })
			.detach();
	});
	app.run_until_parked();
	settled
}

#[test]
fn an_animation_reaches_the_host_without_a_render_and_its_task_resolves_once_it_completes() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	let rendered = renders(&mut app, &screen);

	let settled = animate(&mut app, &value, 1.);
	assert_eq!(batches::batches(&mut app), [[ANIMATE_TO_1]]);
	assert_eq!(renders(&mut app, &screen), rendered);
	assert_eq!(settled.get(), None);
	assert_eq!(
		number(&mut app, &value),
		0.,
		"the app is told of where the value moves"
	);

	app.value_settled(ValueId(0), 1, Settled::Completed(1.));
	assert_eq!(settled.get(), Some(Settled::Completed(1.)));
	assert_eq!(number(&mut app, &value), 1.);
}

#[test]
fn a_command_given_before_an_animation_reached_the_host_ends_it_at_once_where_the_value_is() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	app.hold_acknowledgements();
	set(&mut app, &value, 0.5);
	app.take_batches();

	let first = animate(&mut app, &value, 1.);
	let second = animate(&mut app, &value, 0.);
	assert_eq!(first.get(), Some(Settled::Interrupted(0.5)));
	set(&mut app, &value, 0.25);
	assert_eq!(second.get(), Some(Settled::Interrupted(0.5)));
	assert_eq!(app.take_batches(), Vec::<Vec<u8>>::new());

	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: gpui_android_wire::BatchSeq(2),
	});
	assert_eq!(
		batches::batches(&mut app),
		[["SetValue { value: ValueId(0), number: 0.25 }"]],
		"neither animation reaches the host"
	);
}

#[test]
fn an_animation_that_a_later_command_stops_on_the_host_resolves_as_the_host_tells() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	let first = animate(&mut app, &value, 1.);
	app.take_batches();

	let second = animate(&mut app, &value, 0.);
	assert_eq!(batches::batches(&mut app), [[
		ANIMATE_TO_1.replace("token: 1, target: 1.0", "token: 2, target: 0.0")
	]]);
	assert_eq!(first.get(), None, "the host stops the first where it is");
	app.value_settled(ValueId(0), 1, Settled::Interrupted(0.6));
	assert_eq!(first.get(), Some(Settled::Interrupted(0.6)));
	assert_eq!(
		number(&mut app, &value),
		0.,
		"the second animation has the value now"
	);

	set(&mut app, &value, 0.25);
	// The second animation completed before the host applied the set.
	app.value_settled(ValueId(0), 2, Settled::Completed(0.));
	assert_eq!(second.get(), Some(Settled::Completed(0.)));
	assert_eq!(number(&mut app, &value), 0.25, "the set has the value now");
}

#[test]
fn the_host_s_reports_move_the_number_while_an_animation_runs_and_its_end_moves_it_last() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	let _subscription = app.update(|cx| cx.observe(&value, |_, _| {}));
	app.take_batches();
	animate(&mut app, &value, 1.);
	app.take_batches();

	app.value_changed(ValueId(0), 0.4);
	assert_eq!(number(&mut app, &value), 0.4);
	app.value_settled(ValueId(0), 1, Settled::Completed(1.));
	assert_eq!(number(&mut app, &value), 1.);
}

#[test]
fn dropping_a_value_ends_its_animations_where_the_app_has_it() {
	let mut app = TestApp::new();
	let (screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	let settled = animate(&mut app, &value, 1.);
	app.take_batches();
	app.value_changed(ValueId(0), 0.3);

	drop(value);
	show(&mut app, &screen, faded, true);
	assert_eq!(settled.get(), Some(Settled::Interrupted(0.3)));
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Opacity)] }",
		"DeleteValue { value: ValueId(0) }",
	]);
}

#[test]
fn a_host_that_attaches_is_given_an_animation_that_no_host_was_given_and_not_one_that_ended() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	let completed = animate(&mut app, &value, 1.);
	app.take_batches();
	// A host that detaches brings each animation to its end first.
	app.value_settled(ValueId(0), 1, Settled::Completed(1.));
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(completed.get(), Some(Settled::Completed(1.)));
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let attached = [
		"CreateValue { value: ValueId(0), number: 1.0, source: Free }".to_owned(),
		"Create { node: NodeId(0), kind: Container }".to_owned(),
		format!(
			"SetProps {{ node: NodeId(0), props: [Set(Width(Dp(10.0))), Set(Height(Dp(10.0))), {BIND_FADE}] }}"
		),
		"SetRoot { node: NodeId(0) }".to_owned(),
	];
	assert_eq!(batches::batches(&mut app).concat(), attached);

	app.send(HostEvent::Detached {
		attachment: AttachmentId(2),
	});
	let waiting = animate(&mut app, &value, 0.);
	app.send(HostEvent::Attached {
		attachment: AttachmentId(3),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(
		batches::batches(&mut app).concat(),
		[&attached[..], &[ANIMATE_TO_1.replace(
			"token: 1, target: 1.0",
			"token: 2, target: 0.0"
		)]]
		.concat()
	);
	assert_eq!(waiting.get(), None);
}

#[test]
fn an_animation_that_a_host_detached_without_telling_of_never_reached_it() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	app.take_batches();
	let replaced = animate(&mut app, &value, 1.);
	let lost = animate(&mut app, &value, 0.5);
	assert_eq!(app.take_batches().len(), 2, "each animation is sent");

	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});
	assert_eq!(replaced.get(), Some(Settled::Interrupted(0.)));
	assert_eq!(lost.get(), None, "the last is left for the next host");

	let newest = animate(&mut app, &value, 0.25);
	assert_eq!(lost.get(), Some(Settled::Interrupted(0.)));
	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	assert_eq!(
		batches::batches(&mut app).concat().last(),
		Some(&ANIMATE_TO_1.replace("token: 1, target: 1.0", "token: 3, target: 0.25"))
	);
	assert_eq!(newest.get(), None);
}

#[test]
#[should_panic = "only the host moves a value that is not free"]
fn animating_a_looping_value_panics() {
	let mut app = TestApp::new();
	let (_screen, value) = open_value(&mut app, looping, faded);
	animate(&mut app, &value, 0.5);
}

#[test]
#[should_panic = "a driven value is a finite number"]
fn an_animation_to_no_number_is_refused() {
	let mut app = TestApp::new();
	let (_screen, value) = open(&mut app, 0., faded);
	animate(&mut app, &value, f32::NAN);
}

/// Renders the screen again, reading the value's number in the render if `read`, and animating
/// the value to `animate` there if that is given.
fn render_again(app: &mut TestApp, screen: &Entity<Screen>, read: bool, animate: Option<f32>) {
	app.update(|cx| {
		screen.update(cx, |screen, cx| {
			screen.read = read;
			screen.animate = animate;
			cx.notify();
		});
	});
}

/// The host reports a value's frames only once told that the app observes it, so no
/// `ObserveValue(true)` is what keeps the frames of an animation that a render gave the value from
/// rendering the view again on each.
#[test]
fn a_view_that_only_commands_a_value_in_its_render_does_not_observe_it() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., faded);
	app.take_batches();

	render_again(&mut app, &screen, false, Some(1.));
	assert_eq!(batches::batches(&mut app), [[ANIMATE_TO_1]]);
}

#[test]
fn a_view_that_reads_a_value_and_commands_it_in_its_render_observes_it() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., faded);
	app.take_batches();

	render_again(&mut app, &screen, true, Some(1.));
	assert_eq!(batches::batches(&mut app), [[
		ANIMATE_TO_1,
		"ObserveValue { value: ValueId(0), observed: true }"
	]]);
}

#[test]
fn a_view_that_stops_reading_a_value_stops_observing_it() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., faded);
	app.take_batches();

	render_again(&mut app, &screen, true, None);
	assert_eq!(batches::batches(&mut app), [[
		"ObserveValue { value: ValueId(0), observed: true }"
	]]);
	render_again(&mut app, &screen, false, None);
	assert_eq!(batches::batches(&mut app), [[
		"ObserveValue { value: ValueId(0), observed: false }"
	]]);
}

/// Shows the screen it holds, if any.
struct Parent {
	child: Option<Entity<Screen>>,
}

impl Render for Parent {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		div().children(self.child.clone())
	}
}

/// Opens a window whose root view shows a screen that reads its free value in each render.
fn open_reading_child(app: &mut TestApp) -> (Entity<Parent>, Entity<Screen>) {
	app.update(|cx| {
		let value = cx.new(|cx| DrivenValue::free(0., cx));
		let child = cx.new(|_| Screen {
			value: Some(value),
			build: faded,
			read: true,
			animate: None,
			renders: 0,
		});
		let parent = cx.new(|_| Parent {
			child: Some(child.clone()),
		});
		let root = parent.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		(parent, child)
	})
}

#[test]
fn a_view_that_read_a_value_and_is_kept_while_its_parent_renders_again_still_observes_it() {
	let mut app = TestApp::new();
	let (parent, child) = open_reading_child(&mut app);
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.contains(&"ObserveValue { value: ValueId(0), observed: true }".to_owned()),
		"{ops:?}"
	);

	app.update(|cx| parent.update(cx, |_, cx| cx.notify()));
	assert_eq!(
		renders(&mut app, &child),
		1,
		"the parent's render keeps the child"
	);
	let ops = batches::batches(&mut app).concat();
	assert!(
		!ops.iter().any(|op| op.starts_with("ObserveValue")),
		"{ops:?}"
	);
}

#[test]
fn a_view_that_read_a_value_stops_observing_it_once_it_is_no_longer_shown() {
	let mut app = TestApp::new();
	let (parent, _child) = open_reading_child(&mut app);
	app.take_batches();

	app.update(|cx| {
		parent.update(cx, |parent, cx| {
			parent.child = None;
			cx.notify();
		});
	});
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.contains(&"ObserveValue { value: ValueId(0), observed: false }".to_owned()),
		"the value outlives the view, which still holds it: {ops:?}"
	);
}

#[test]
fn a_host_that_attaches_is_told_that_the_app_observes_a_value_a_shown_view_read() {
	let mut app = TestApp::new();
	let (screen, _value) = open(&mut app, 0., faded);
	render_again(&mut app, &screen, true, None);
	app.take_batches();
	app.send(HostEvent::Detached {
		attachment: AttachmentId(1),
	});

	app.send(HostEvent::Attached {
		attachment: AttachmentId(2),
		window: None,
		environment: Box::default(),
	});
	let ops = batches::batches(&mut app).concat();
	assert_eq!(
		ops.last().map(String::as_str),
		Some("ObserveValue { value: ValueId(0), observed: true }"),
		"{ops:?}"
	);
}

struct ChannelHost(Sender<Vec<u8>>);

impl Host for ChannelHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.0.send(batch).expect("the test outlives the app");
	}
}

/// A pad whose opacity follows a value, which logs the value's number at each render. A mouse
/// down on it waits at the gate, so the test decides what is on the app's queue when the app comes
/// back to it.
struct Gated {
	value: Entity<DrivenValue>,
	log: Sender<String>,
	gate: Receiver<()>,
}

impl Render for Gated {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let number = self.value.read(cx).number();
		self.log
			.send(format!("rendered at {number}"))
			.expect("the test outlives the app");
		div().bind(&self.value, fade()).on_mouse_down(
			MouseButton::Left,
			cx.listener(|gated, _, _, _| {
				gated
					.log
					.send("down".to_owned())
					.expect("the test outlives the app");
				gated.gate.recv().expect("the test opens the gate");
			}),
		)
	}
}

#[test]
fn an_app_that_is_behind_is_told_of_the_last_number_of_a_value_that_it_missed() {
	const ATTACHMENT: AttachmentId = AttachmentId(1);
	const WAIT: Duration = Duration::from_secs(60);

	let (batch_sender, batches) = mpsc::channel();
	let (log_sender, log) = mpsc::channel();
	let (gate_sender, gate) = mpsc::channel();
	let (event_sender, queue) = android::event_queue();
	let app_thread = thread::spawn(move || {
		android::connect(ChannelHost(batch_sender), queue);
		Application::new().run(|cx| {
			cx.open_window(WindowOptions::default(), |_, cx| {
				let value = cx.new(|cx| DrivenValue::free(0., cx));
				cx.new(|_| Gated {
					value,
					log: log_sender,
					gate,
				})
			})
			.expect("the app has no window yet");
		});
	});
	let send = |event| {
		event_sender
			.send(event)
			.expect("the app runs until the events end");
	};
	let moved = |number| HostEvent::ValueChanged {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		value: ValueId(0),
		number,
	};
	let logged = || log.recv_timeout(WAIT).expect("the app handles every event");

	send(HostEvent::Attached {
		attachment: ATTACHMENT,
		window: None,
		environment: Box::default(),
	});
	assert_eq!(logged(), "rendered at 0");
	batches
		.recv_timeout(WAIT)
		.expect("the app shows its window to the host");
	send(HostEvent::Applied {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
	});
	send(HostEvent::Pointer {
		attachment: ATTACHMENT,
		seq: BatchSeq(1),
		node: Some(NodeId(0)),
		phase: PointerPhase::Down,
		under: Vec::new(),
		x: 0.,
		y: 0.,
	});
	assert_eq!(logged(), "down");
	send(moved(0.25));
	send(moved(0.5));
	gate_sender.send(()).expect("the app waits at the gate");
	assert_eq!(logged(), "rendered at 0.5");

	drop(event_sender);
	app_thread.join().expect("the app does not panic");
	assert!(
		log.try_recv().is_err(),
		"the app renders once for the numbers it missed"
	);
}
