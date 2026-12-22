//! The brush, the border, whether it is an overlay, the corners, the shadows, the elevation, the
//! blur, the opacity, the overflow and the clip of an element reach the host as the props of its node.

mod batches;
mod support;

use gpui::android::{
	Animated, BlendMode, Brush, BrushStop, ClippedElement, ColorFilter, Edge, StyledExt, TestApp,
	TileMode, Timing, TransitionElement, radial_gradient,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Background, BoxShadow, Div, Fill, Overflow, Path, PathBuilder, SharedUri, black,
	checkerboard, div, hsla, linear_color_stop, linear_gradient, pattern_slash, point, px, rems,
	rgb, size, transparent_black,
};

/// The `SetProps` of each node of `build`'s tree when it is first shown.
fn set_props(build: fn() -> AnyElement) -> Vec<String> {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	let ops = batches::batches(&mut app).concat();
	ops.into_iter()
		.filter(|op| op.starts_with("SetProps"))
		.collect()
}

#[test]
fn an_element_sends_its_border_its_corners_and_its_opacity() {
	let props = set_props(|| {
		div()
			.border_t_1()
			.border_r(px(2.))
			.border_b(rems(0.25))
			.border_color(rgb(0x11_2233))
			.rounded_tl(px(4.))
			.rounded_br(rems(0.5))
			.opacity(0.5)
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(BorderTopWidth(1.0)), Set(BorderRightWidth(2.0)), \
		 Set(BorderBottomWidth(4.0)), Set(BorderColor(Rgba(0x112233ff))), Set(Opacity(0.5)), \
		 Set(TopLeftRadius(4.0)), Set(BottomRightRadius(8.0))] }"
	]);
}

/// A gradient from red at `from` to blue at `to`, at `angle`.
fn red_to_blue(angle: f32, from: f32, to: f32) -> Background {
	linear_gradient(
		angle,
		linear_color_stop(rgb(0xff_0000), from),
		linear_color_stop(rgb(0x00_00ff), to),
	)
}

#[test]
fn an_element_sends_the_gradient_that_fills_it_with_its_earlier_stop_first() {
	let props = set_props(|| {
		let from = linear_color_stop(rgb(0xff_0000), 0.);
		let to = linear_color_stop(rgb(0x00_00ff), 1.);
		div()
			.child(div().bg(red_to_blue(45., 0.25, 0.75)))
			.child(div().bg(red_to_blue(45., 1., 0.5)))
			.child(div().bg(radial_gradient(point(0.5, 0.25), 2., from, to)))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(BackgroundBrush(Some(Linear { angle: 45.0, \
		 gradient: BrushGradient { tile: Clamp, stops: [ColorStop { at: 0.25, color: \
		 Rgba(0xff0000ff) }, ColorStop { at: 0.75, color: Rgba(0x0000ffff) }], offsets: [], area: None } })))] }",
		"SetProps { node: NodeId(2), props: [Set(BackgroundBrush(Some(Linear { angle: 45.0, \
		 gradient: BrushGradient { tile: Clamp, stops: [ColorStop { at: 0.5, color: \
		 Rgba(0x0000ffff) }, ColorStop { at: 1.0, color: Rgba(0xff0000ff) }], offsets: [], area: None } })))] }",
		"SetProps { node: NodeId(3), props: [Set(BackgroundBrush(Some(Radial { circle: BrushCircle \
		 { center_x: 0.5, center_y: 0.25, radius: 2.0, shape: Circle, size: Box }, gradient: \
		 BrushGradient { tile: Clamp, stops: [ColorStop { at: 0.0, color: Rgba(0xff0000ff) }, \
		 ColorStop { at: 1.0, color: Rgba(0x0000ffff) }], offsets: [], area: None } })))] }",
	]);
}

fn hatch() -> Brush {
	Brush::image(SharedUri::from("https://example.com/hatch.png"))
}

#[test]
fn an_element_sends_the_brushes_of_its_background_and_its_border() {
	let props = set_props(|| {
		div()
			.child(div().bg(hatch()).border_1().border_brush(hatch()))
			.into_any_element()
	});
	let image = "Some(Image { image: BrushImage { fit: Cover, tile: Clamp, opacity: 1.0 }, source: \
	             \"https://example.com/hatch.png\", area: None })";
	assert_eq!(props, [format!(
		"SetProps {{ node: NodeId(1), props: [Set(BorderTopWidth(1.0)), Set(BorderRightWidth(1.0)), \
		 Set(BorderBottomWidth(1.0)), Set(BorderLeftWidth(1.0)), Set(BackgroundBrush({image})), \
		 Set(BorderBrush({image}))] }}"
	)]);
}

#[test]
fn a_solid_brush_is_sent_as_the_color_that_it_is() {
	let props = set_props(|| {
		let red = Brush::from(rgb(0xff_0000));
		let filled = Fill::Brush(red.clone());
		div()
			.child(div().bg(red.clone()).border_brush(red))
			.child(div().bg(filled))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(Background(Rgba(0xff0000ff))), \
		 Set(BorderColor(Rgba(0xff0000ff)))] }",
		"SetProps { node: NodeId(2), props: [Set(Background(Rgba(0xff0000ff)))] }",
	]);
}

/// The host draws the color over the brush.
#[test]
fn a_border_has_the_color_given_after_its_brush_and_not_one_given_before() {
	let props = set_props(|| {
		div()
			.child(div().border_brush(hatch()).border_color(rgb(0x11_2233)))
			.child(div().border_color(rgb(0x11_2233)).border_brush(hatch()))
			.into_any_element()
	});
	let [after, before] = props.as_slice() else {
		panic!("each of the two elements has props: {props:?}");
	};
	assert!(
		after.contains("Set(BorderColor(Rgba(0x112233ff)))"),
		"{after}"
	);
	assert!(after.contains("Set(BorderBrush("), "{after}");
	assert!(
		!before.contains("BorderColor(Rgba(0x112233ff))"),
		"{before}"
	);
	assert!(before.contains("Set(BorderBrush("), "{before}");
}

#[test]
fn a_pressed_border_shows_a_color_and_keeps_its_own_where_it_would_show_a_brush() {
	let props = set_props(|| {
		let brushed = div().id("brushed").border_brush(hatch());
		let colored = div().id("colored").border_color(rgb(0x11_2233));
		div()
			.child(brushed.active(|style| style.border_color(rgb(0x00_ff00))))
			.child(colored.active(|style| style.border_brush(hatch()).opacity(0.5)))
			.into_any_element()
	});
	let [brushed, colored] = props.as_slice() else {
		panic!("each of the two elements has props: {props:?}");
	};
	assert!(
		brushed.contains("Set(Pressed([BorderColor(Rgba(0x00ff00ff))]))"),
		"{brushed}"
	);
	assert!(
		colored.contains("Set(Pressed([Opacity(0.5)]))"),
		"{colored}"
	);
}

#[test]
fn a_gradient_or_a_pattern_with_a_number_that_is_not_finite_fills_nothing() {
	let props = set_props(|| {
		div()
			.child(div().bg(red_to_blue(f32::NAN, 0., 1.)))
			.child(div().bg(red_to_blue(0., 0., f32::INFINITY)))
			.child(div().bg(checkerboard(rgb(0xff_0000), f32::NAN)))
			.into_any_element()
	});
	assert_eq!(props, Vec::<String>::new());
}

fn bordered() -> Div {
	div().border_2().border_color(rgb(0x11_2233))
}

#[test]
fn an_element_sends_that_its_border_is_dashed_until_it_is_solid() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || bordered().border_dashed().into_any_element());
	let opened = batches::batches(&mut app).concat();
	assert!(opened[1].contains("Set(BorderDashed(true))"), "{opened:?}");

	support::show(&mut app, &screen, || bordered().into_any_element());
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(BorderDashed)] }"
	]);
}

#[test]
fn an_element_sends_the_shape_the_color_and_the_lengths_of_its_pattern() {
	let props = set_props(|| {
		div()
			.child(div().bg(pattern_slash(rgb(0xff_0000), 1., 2.)))
			.child(div().bg(checkerboard(rgb(0x00_ff00), 8.).opacity(0.5)))
			.child(div().border_brush(checkerboard(rgb(0x00_00ff), 2.)))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(BackgroundBrush(Some(Pattern { pattern: \
		 BrushPattern { shape: Slash, color: Rgba(0xff0000ff), size: 1.0, gap: 2.0 }, area: None \
		 })))] }",
		"SetProps { node: NodeId(2), props: [Set(BackgroundBrush(Some(Pattern { pattern: \
		 BrushPattern { shape: Checkerboard, color: Rgba(0x00ff0080), size: 8.0, gap: 0.0 }, area: \
		 None })))] }",
		"SetProps { node: NodeId(3), props: [Set(BorderBrush(Some(Pattern { pattern: BrushPattern { \
		 shape: Checkerboard, color: Rgba(0x0000ffff), size: 2.0, gap: 0.0 }, area: None })))] }",
	]);
}

#[test]
fn an_element_whose_gradient_becomes_a_color_resets_the_gradient() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div().bg(red_to_blue(0., 0., 1.)).into_any_element()
	});
	batches::batches(&mut app);

	support::show(&mut app, &screen, || {
		div().bg(rgb(0xff_0000)).into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Set(Background(Rgba(0xff0000ff))), \
		 Reset(BackgroundBrush)] }"
	]);
}

/// The host draws a pressed color over the element's own gradient, and moves no gradient.
#[test]
fn a_pressed_element_shows_a_color_and_keeps_its_background_where_it_would_show_a_gradient() {
	let props = set_props(|| {
		let pressed = div().id("color").bg(red_to_blue(0., 0., 1.));
		let kept = div().id("gradient").bg(rgb(0x11_2233));
		div()
			.child(pressed.active(|style| style.bg(rgb(0x00_ff00))))
			.child(kept.active(|style| style.bg(red_to_blue(0., 0., 1.)).opacity(0.5)))
			.into_any_element()
	});
	let [color, gradient] = props.as_slice() else {
		panic!("each of the two elements has props: {props:?}");
	};
	assert!(
		color.contains("Set(Pressed([Background(Rgba(0x00ff00ff))]))"),
		"{color}"
	);
	assert!(
		gradient.contains("Set(Pressed([Opacity(0.5)]))"),
		"{gradient}"
	);
}

/// A triangle 10 wide and 20 high.
fn triangle(mut builder: PathBuilder) -> Path {
	builder.move_to(point(px(0.), px(0.)));
	builder.line_to(point(px(10.), px(0.)));
	builder.line_to(point(px(10.), px(20.)));
	builder.close();
	builder.build().expect("the corners are finite")
}

#[test]
fn an_element_sends_the_shape_it_is_cut_to_and_resets_it_once_it_is_not() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		let view_box = size(px(10.), px(20.));
		div()
			.child(div().clip_path(&triangle(PathBuilder::fill()), view_box))
			.child(div().clip_path(&triangle(PathBuilder::stroke(px(2.))), view_box))
			.child(div().clip_path(&triangle(PathBuilder::fill()), size(px(0.), px(20.))))
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat();
	let props: Vec<_> = ops.iter().filter(|op| op.starts_with("SetProps")).collect();
	let cut = "props: [Set(ClipShape(Some(Outline { width: 10.0, height: 20.0, rule: EvenOdd, \
	           segments: [MoveTo { x: 0.0, y: 0.0 }, LineTo { x: 10.0, y: 0.0 }, LineTo { x: 10.0, y: \
	           20.0 }, Close] })))] }";
	let nothing = "props: [Set(ClipShape(Some(Outline { width: 1.0, height: 1.0, rule: EvenOdd, \
	               segments: [] })))] }";
	assert_eq!(props, [
		&format!("SetProps {{ node: NodeId(1), {cut}"),
		&format!("SetProps {{ node: NodeId(2), {cut}"),
		&format!("SetProps {{ node: NodeId(3), {nothing}"),
	]);

	support::show(&mut app, &screen, || {
		div().children([div(), div(), div()]).into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(1), props: [Reset(ClipShape)] }",
		"SetProps { node: NodeId(2), props: [Reset(ClipShape)] }",
		"SetProps { node: NodeId(3), props: [Reset(ClipShape)] }",
	]);
}

#[test]
fn an_element_sends_the_shadows_it_casts_in_the_order_it_gives_them() {
	let props = set_props(|| {
		div()
			.map(|mut element| {
				element.style().box_shadow = Some(vec![
					BoxShadow::new(px(1.), px(2.), hsla(0., 0., 0., 0.5))
						.blur_radius(px(3.))
						.spread_radius(px(-1.)),
					BoxShadow::new(px(5.), px(5.), hsla(0., 0., 0., 1.)).inset(),
					BoxShadow::new(px(0.), px(-4.), hsla(0., 0., 1., 1.)).spread_radius(px(2.)),
				]);
				element
			})
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(BoxShadows([BoxShadow { color: \
		 Rgba(0x00000080), offset_x: 1.0, offset_y: 2.0, blur: 3.0, spread: -1.0 }, BoxShadow { \
		 color: Rgba(0xffffffff), offset_x: 0.0, offset_y: -4.0, blur: 0.0, spread: 2.0 }])), \
		 Set(InsetShadows([BoxShadow { color: Rgba(0x000000ff), offset_x: 5.0, offset_y: 5.0, blur: \
		 0.0, spread: 0.0 }]))] }"
	]);
}

#[test]
fn an_element_sends_what_it_does_with_what_overflows_it_along_each_axis() {
	let props = set_props(|| {
		div()
			.child(div().overflow_x_hidden())
			.child(div().overflow_y_hidden())
			.child(div().map(|mut element| {
				element.style().overflow.y = Some(Overflow::Clip);
				element
			}))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(OverflowX(Hidden))] }",
		"SetProps { node: NodeId(2), props: [Set(OverflowY(Hidden))] }",
		"SetProps { node: NodeId(3), props: [Set(OverflowY(Clip))] }",
	]);
}

#[test]
fn an_element_sends_whether_its_border_is_an_overlay_and_resets_it_once_it_is_not() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div().border_1().border_overlay().into_any_element()
	});
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.iter()
			.any(|op| op.starts_with("SetProps") && op.contains("Set(BorderOverlay(true))")),
		"the overlay is sent: {ops:?}"
	);

	support::show(&mut app, &screen, || div().border_1().into_any_element());
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(BorderOverlay)] }"
	]);
}

#[test]
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
fn an_element_sends_the_gap_in_its_border() {
	let props = set_props(|| {
		div()
			.border_gap(Edge::Left, px(3.), rems(0.5))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(BorderGapEdge(Left)), Set(BorderGapStart(3.0)), \
		 Set(BorderGapLength(8.0))] }"
	]);
}

#[test]
#[expect(deprecated, reason = "a gap is drawn until it is removed")]
fn an_element_sends_each_edge_that_the_gap_in_its_border_can_be_along() {
	let props = set_props(|| {
		let edges = [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left];
		div()
			.children(edges.map(|edge| div().border_gap(edge, px(1.), px(2.))))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(BorderGapStart(1.0)), \
		 Set(BorderGapLength(2.0))] }",
		"SetProps { node: NodeId(2), props: [Set(BorderGapEdge(Right)), Set(BorderGapStart(1.0)), \
		 Set(BorderGapLength(2.0))] }",
		"SetProps { node: NodeId(3), props: [Set(BorderGapEdge(Bottom)), Set(BorderGapStart(1.0)), \
		 Set(BorderGapLength(2.0))] }",
		"SetProps { node: NodeId(4), props: [Set(BorderGapEdge(Left)), Set(BorderGapStart(1.0)), \
		 Set(BorderGapLength(2.0))] }",
	]);
}

#[test]
fn an_opacity_past_either_end_is_sent_as_that_end() {
	let props = set_props(|| {
		div()
			.child(div().opacity(1.5))
			.child(div().opacity(-0.5))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(2), props: [Set(Opacity(0.0))] }"
	]);
}

#[test]
fn an_element_back_at_the_default_box_resets_its_decoration() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.border_2()
			.border_color(rgb(0x11_2233))
			.rounded_md()
			.shadow_sm()
			.opacity(0.)
			.into_any_element()
	});
	batches::batches(&mut app);

	support::show(&mut app, &screen, || {
		div()
			.border_0()
			.rounded_none()
			.shadow_none()
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(BorderTopWidth), Reset(BorderRightWidth), \
		 Reset(BorderBottomWidth), Reset(BorderLeftWidth), Reset(BorderColor), Reset(Opacity), \
		 Reset(BoxShadows), Reset(TopLeftRadius), Reset(TopRightRadius), \
		 Reset(BottomRightRadius), Reset(BottomLeftRadius)] }"
	]);
}

#[test]
fn an_element_sends_its_blur_what_it_is_while_pressed_and_where_it_exits_to() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.id("blurred")
			.blur(px(4.))
			.active(|style| style.blur(px(0.)))
			.transition(Animated::Blur, Timing::spring(1500., 1.))
			.exit(|style| style.blur(px(8.)))
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat();
	let props = ops
		.iter()
		.find(|op| op.starts_with("SetProps"))
		.expect("the element has props");
	for sent in [
		"Set(Blur(4.0))",
		"Set(Pressed([Blur(0.0)]))",
		"Transition { prop: Blur",
		"Set(Exit([Blur(8.0)]))",
	] {
		assert!(props.contains(sent), "{sent} is not in {props}");
	}

	support::show(&mut app, &screen, || div().id("blurred").into_any_element());
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains("Reset(Blur)")),
		"a blur taken away is reset: {ops:?}"
	);
}

#[test]
fn an_element_sends_what_its_blur_reads_past_its_edges_until_it_reads_transparency() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.blur(px(4.))
			.blur_tile_mode(TileMode::Clamp)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(BlurTileMode(Clamp)), Set(Blur(4.0))] }",
		"SetRoot { node: NodeId(0) }",
	]);

	support::show(&mut app, &screen, || {
		div()
			.blur(px(4.))
			.blur_tile_mode(TileMode::Decal)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(BlurTileMode)] }"
	]);
}

#[test]
fn an_element_sends_its_mask_with_how_far_from_the_ends_of_its_gradient_each_stop_is() {
	let props = set_props(|| {
		let edges = Brush::linear_gradient(180., [
			BrushStop::from_start(transparent_black(), px(0.)),
			BrushStop::from_start(black(), px(24.)),
			BrushStop::from_end(black(), px(24.)),
		]);
		div()
			.child(div().mask_brush(edges.opacity(0.5)))
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(1), props: [Set(MaskBrush(Some(Linear { angle: 180.0, gradient: \
		 BrushGradient { tile: Clamp, stops: [ColorStop { at: 0.0, color: Rgba(0x00000000) }, \
		 ColorStop { at: 0.0, color: Rgba(0x00000080) }, ColorStop { at: 1.0, color: \
		 Rgba(0x00000080) }], offsets: [0.0, 24.0, -24.0], area: None } })))] }"
	]);
}

/// The host moves only between drawings of the same bytes but for their numbers.
#[test]
fn a_gradient_whose_offsets_are_all_0_sends_them() {
	let props = set_props(|| {
		let edge = Brush::linear_gradient(180., [
			BrushStop::from_start(transparent_black(), px(0.)),
			BrushStop::from_start(black(), px(0.)),
		]);
		div().child(div().mask_brush(edge)).into_any_element()
	});
	let [mask] = props.as_slice() else {
		panic!("the one element with a mask has props: {props:?}");
	};
	assert!(mask.contains("offsets: [0.0, 0.0]"), "{mask}");
}

#[test]
fn an_element_sends_that_it_is_a_layer_and_how_it_is_drawn_until_it_is_none() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.layer()
			.blend_mode(BlendMode::DestinationOut)
			.color_filter(ColorFilter::matrix([0.5; 20]))
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"Create { node: NodeId(0), kind: Container }",
		"SetProps { node: NodeId(0), props: [Set(Layer(true)), Set(BlendMode(DestinationOut)), \
		 Set(ColorMatrix([0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, \
		 0.5, 0.5, 0.5, 0.5]))] }",
		"SetRoot { node: NodeId(0) }",
	]);

	support::show(&mut app, &screen, || div().into_any_element());
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(Layer), Reset(BlendMode), Reset(ColorMatrix)] }"
	]);
}

#[test]
fn an_element_sends_its_elevation_what_it_rises_to_while_pressed_and_where_it_exits_to() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.id("raised")
			.elevation(px(1.))
			.active(|style| style.elevation(px(6.)))
			.transition(Animated::Elevation, Timing::spring(1500., 1.))
			.exit(|style| style.elevation(px(0.)))
			.into_any_element()
	});
	let ops = batches::batches(&mut app).concat();
	let props = ops
		.iter()
		.find(|op| op.starts_with("SetProps"))
		.expect("the element has props");
	for sent in [
		"Set(Elevation(1.0))",
		"Set(Pressed([Elevation(6.0)]))",
		"Transition { prop: Elevation",
		"Set(Exit([Elevation(0.0)]))",
	] {
		assert!(props.contains(sent), "{sent} is not in {props}");
	}

	support::show(&mut app, &screen, || div().id("raised").into_any_element());
	let ops = batches::batches(&mut app).concat();
	assert!(
		ops.iter().any(|op| op.contains("Reset(Elevation)")),
		"an elevation taken away is reset: {ops:?}"
	);
}
