//! Exercises elements that are drawn as one picture: an overlay with a hole in it, alone and in an
//! element that is faded, a picture kept where another element is, colors filtered before they are
//! faded, and a layer larger than the GPU's textures, with the same in a canvas's own layers. And
//! elements that brushes mask: one that is faded too, one by an image, and a list over a picture,
//! whose edges fade by a length of their own. And elements that draw around their content: past its
//! rounded corners behind it, over it at a size that the host lays out, their content twice, and
//! only inside a circle.

use std::sync::Arc;

use gpui::android::prelude::*;
use gpui::android::{
	BlendMode, Brush, BrushStop, ColorFilter, Content, Layer, SafeAreaElement, Transform,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, ClickEvent, Div, Edges, ObjectFit, Pixels, RenderImage, Result,
	Stateful, Window, WindowHandle, WindowOptions, black, canvas, div, fill, img, point, px, rgb,
	size, transparent_black, uniform_list, white,
};
use image::{Frame, RgbaImage};

const RED: u32 = 0xff_0000;
const GREEN: u32 = 0x30_a050;
const ROWS: usize = 40;

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Layers {
	plain: bool,
	circled: bool,
	blue: Arc<RenderImage>,
	left: Arc<RenderImage>,
}

impl Layers {
	/// A fog with a round hole in it, until it is plain.
	fn fog(&self) -> Div {
		let hole = div()
			.absolute()
			.left(px(40.))
			.top(px(10.))
			.size(px(40.))
			.rounded_full()
			.bg(black());
		if self.plain {
			return over().bg(fog_color()).child(hole);
		}
		over()
			.bg(fog_color())
			.layer()
			.child(hole.blend_mode(BlendMode::DestinationOut))
	}

	fn masked(&self) -> Div {
		row()
			.child(
				boxed("Masked").bg(rgb(RED)).child(
					over()
						.opacity(0.5)
						.child(over().bg(black()).mask_brush(black().opacity(0.5))),
				),
			)
			.child(
				boxed("Pictured").child(
					over()
						.bg(rgb(GREEN))
						.mask_brush(Brush::image(Arc::clone(&self.left)).fit(ObjectFit::Fill)),
				),
			)
	}

	/// A list over a picture, whose edges fade. Once it is clicked, it is drawn only in a circle,
	/// and an element beside the circle draws behind itself.
	fn faded_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		boxed("List")
			.id("list")
			.on_click(cx.listener(|layers: &mut Self, _: &ClickEvent, _, cx| {
				layers.circled = !layers.circled;
				cx.notify();
			}))
			.h(px(120.))
			.child(
				img(Arc::clone(&self.blue))
					.absolute()
					.inset_0()
					.size_full()
					.object_fit(ObjectFit::Fill),
			)
			.child(
				uniform_list("rows", ROWS, |rows, _, _| {
					rows.map(|_| div().h(px(24.)).bg(rgb(GREEN))).collect()
				})
				.absolute()
				.inset_0()
				.mask_brush(faded_edges())
				.when(self.circled, |list| list.draw_with_content(in_a_circle)),
			)
			.child(
				div()
					.id("beside")
					.on_click(|_, _, _| ())
					.absolute()
					.top(px(56.))
					.bottom(px(56.))
					.left(px(104.))
					.right(px(8.))
					.when(self.circled, |beside| beside.draw_behind(behind)),
			)
	}
}

impl Render for Layers {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle = cx.listener(|layers: &mut Self, _: &ClickEvent, _, cx| {
			layers.plain = !layers.plain;
			cx.notify();
		});
		let kept = over().rounded(px(20.)).bg(black());
		let filtered = over().bg(rgb(RED)).opacity(0.5);
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.child(
				row()
					.child(boxed("Overlay").bg(rgb(RED)).child(self.fog()))
					.child(
						boxed("Fading")
							.bg(rgb(RED))
							.child(over().opacity(0.5).child(self.fog())),
					),
			)
			.child(
				row()
					.child(
						boxed("Kept").child(
							over()
								.layer()
								.bg(rgb(GREEN))
								.child(kept.blend_mode(BlendMode::DestinationIn)),
						),
					)
					.child(
						boxed(if self.plain { "Plain" } else { "Filtered" })
							.id("filtered")
							.on_click(toggle)
							.child(if self.plain {
								filtered
							} else {
								filtered.color_filter(red_to_blue())
							}),
					),
			)
			.child(
				row()
					.child(
						boxed("Fogged")
							.bg(rgb(RED))
							.child(over().opacity(0.5).child(drawn(fogged))),
					)
					.child(boxed("Faded").child(drawn(faded))),
			)
			.child(
				row()
					.child(
						boxed("Half")
							.child(over().layer().bg(rgb(GREEN)).child(drawn(half).w(px(60.)))),
					)
					.child(
						boxed("Long")
							.bg(rgb(RED))
							.overflow_hidden()
							.child(self.fog().bottom_auto().h(px(40_000.))),
					),
			)
			.child(self.masked())
			.children(drawn_around())
			.child(self.faded_list(cx))
	}
}

/// Opaque but for the first and the last 24 dp, which fade out.
fn faded_edges() -> Brush {
	Brush::linear_gradient(180., [
		BrushStop::from_start(transparent_black(), px(0.)),
		BrushStop::from_start(black(), px(24.)),
		BrushStop::from_end(black(), px(24.)),
		BrushStop::from_end(transparent_black(), px(0.)),
	])
}

/// An image 1 px high of `pixels`.
fn picture(pixels: &[[u8; 4]]) -> Arc<RenderImage> {
	let width = u32::try_from(pixels.len()).expect("the images are a few pixels wide");
	let image = RgbaImage::from_raw(width, 1, pixels.concat()).expect("each pixel is four bytes");
	Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

fn drawn_around() -> [Div; 2] {
	[
		row()
			.child(
				boxed("Behind").child(
					div()
						.absolute()
						.left(px(40.))
						.top(px(20.))
						.w(px(40.))
						.h(px(20.))
						.rounded(px(10.))
						.bg(rgb(GREEN))
						.draw_behind(behind),
				),
			)
			.child(boxed("Over").child(over().bg(rgb(RED)).draw_over(left_half))),
		row()
			.child(
				boxed("Twice").child(
					over()
						.child(div().h(px(20.)).bg(rgb(GREEN)))
						.draw_with_content(reflected),
				),
			)
			.child(boxed("Circle").child(over().bg(rgb(GREEN)).draw_with_content(in_a_circle))),
	]
}

fn row() -> Div {
	div().flex().gap_x(px(16.))
}

fn boxed(label: &'static str) -> Div {
	div()
		.relative()
		.w(px(120.))
		.h(px(60.))
		.bg(white())
		.text_xs()
		// Transparent label lets UI tests locate the box without covering what is in it.
		.text_color(transparent_black())
		.child(label)
}

fn over() -> Div {
	div().absolute().inset_0()
}

fn fog_color() -> gpui::Hsla {
	black().opacity(0.6)
}

/// Each color made blue, and opaque where it is at least a quarter red.
fn red_to_blue() -> ColorFilter {
	#[rustfmt::skip]
	let matrix = [
		0., 0., 0., 0., 0.,
		0., 0., 0., 0., 0.,
		0., 0., 0., 0., 255.,
		4., 0., 0., 0., 0.,
	];
	ColorFilter::matrix(matrix)
}

fn drawn(paint: fn(Bounds<Pixels>, &mut Window)) -> gpui::Canvas<()> {
	canvas(
		|_, _, _| (),
		move |bounds, (), window, _| paint(bounds, window),
	)
	.absolute()
	.top_0()
	.left_0()
	.w(px(120.))
	.h(px(60.))
}

/// The fog with a round hole in it, in a layer of the canvas.
fn fogged(bounds: Bounds<Pixels>, window: &mut Window) {
	window.with_layer(Layer::default(), |window| {
		window.paint_quad(fill(bounds, fog_color()));
		window.with_blend_mode(BlendMode::DestinationOut, |window| {
			let hole = Bounds::new(point(px(40.), px(10.)), size(px(40.), px(40.)));
			window.paint_quad(fill(hole, black()).corner_radii(px(20.)));
		});
	});
}

/// Red, which is made blue and then faded.
fn faded(bounds: Bounds<Pixels>, window: &mut Window) {
	let layer = Layer {
		opacity: 0.5,
		color_filter: Some(red_to_blue()),
	};
	window.with_layer(layer, |window| window.paint_quad(fill(bounds, rgb(RED))));
}

/// What is under the canvas, kept only in its left half.
fn half(bounds: Bounds<Pixels>, window: &mut Window) {
	window.with_blend_mode(BlendMode::DestinationIn, |window| {
		window.with_layer(Layer::default(), |window| {
			let left = Bounds::new(bounds.origin, size(px(30.), bounds.size.height));
			window.paint_quad(fill(left, black()));
		});
	});
}

/// Red, 8 px past `bounds` on each side.
fn behind(bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
	window.paint_quad(fill(bounds.extend(Edges::all(px(8.))), rgb(RED)));
}

/// Green, in the left half of `bounds`.
fn left_half(bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
	let left = size(bounds.size.width / 2., bounds.size.height);
	window.paint_quad(fill(Bounds::new(bounds.origin, left), rgb(GREEN)));
}

/// The content, and half as opaque under it the content upside down.
fn reflected(content: &Content, bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
	content.paint(window);
	let flip = Transform {
		scale: size(1., -1.),
		origin: bounds.center(),
		..Transform::default()
	};
	let faint = Layer {
		opacity: 0.5,
		..Layer::default()
	};
	window.with_layer(faint, |window| {
		window.with_transform(flip, |window| content.paint(window));
	});
}

/// The content, only inside a circle in the middle of `bounds`.
fn in_a_circle(content: &Content, bounds: Bounds<Pixels>, window: &mut Window, _: &mut App) {
	window.with_layer(Layer::default(), |window| {
		let circle = Bounds::centered_at(bounds.center(), size(px(40.), px(40.)));
		window.paint_quad(fill(circle, black()).corner_radii(px(20.)));
		window.with_blend_mode(BlendMode::SourceIn, |window| content.paint(window));
	});
}

/// Opens the app's window, with its layers.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Layers>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Layers {
			plain: false,
			circled: false,
			// The pixels are blue, green, red and alpha, whatever their type calls them.
			blue: picture(&[[0xff, 0, 0, 0xff]]),
			left: picture(&[[0, 0, 0, 0xff], [0, 0, 0, 0]]),
		})
	})
}
