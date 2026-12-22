//! Exercises visual effects: linear and radial gradients (including rounded, active-state, and
//! zero-width boxes), sweep and image backgrounds, borders of a gradient and an image, custom
//! `clip_path` shapes (with borders, dynamic swaps, and `text_input`), static and toggled `blur`
//! and a blur that reads its edges past them, and what the fixture's host registers: a view
//! decorator, render effects, alone and after a blur, and a canvas command.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::android::{
	Brush, ClippedElement, HostCommandDrawing, HostViewElement, SafeAreaElement, StyledExt,
	TextInputState, TileMode, radial_gradient, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Bounds, ClickEvent, Div, Entity, LinearColorStop, ObjectFit, Path,
	PathBuilder, Pixels, RenderImage, Result, Size, StrikethroughStyle, Window, WindowHandle,
	WindowOptions, black, canvas, div, linear_color_stop, linear_gradient, point, px, rgb, size,
	transparent_black, white,
};
use image::{Frame, RgbaImage};

const RED: u32 = 0xff_0000;
const BLUE: u32 = 0x00_00ff;
const GREEN: u32 = 0x30_a050;
const VIEW_BOX: Size<Pixels> = size(px(10.), px(10.));
const BLUR: Pixels = px(6.);

/// The decorator that the fixture's host registers, which cuts a view to the oval `inset` dp inside
/// its left and right edges: a circle where that leaves a square, as Android cuts a view to no
/// other oval before Android 13.
const OVAL: &str = "fixture.effects.oval";

/// The render effect that the fixture's host registers, which moves what a view draws right by the
/// `fraction` of its width.
const SHIFT: &str = "fixture.effects.shift";

/// The render effect that the fixture's host registers, which paints what a view draws in `color`.
const TINT: &str = "fixture.effects.tint";

/// The canvas command that the fixture's host registers, which draws a disc in `color` with the
/// radius of its number in the middle of its bounds.
const DISC: &str = "fixture.effects.disc";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Effects {
	whole: bool,
	typed: Entity<TextInputState>,
	halves: Arc<RenderImage>,
	green: Arc<RenderImage>,
}

impl Effects {
	/// A box with a border from red to blue, which is green while the box is pressed, one that a
	/// sweep fills red right of its middle and blue left of it, and one that an image fills and
	/// rings. Once it is whole, the image only fills the last, and another its text and the thick
	/// line through that, which is not loaded until then.
	fn brushed(&self) -> Div {
		let image = Brush::image(Arc::clone(&self.halves)).fit(ObjectFit::Fill);
		let pictured = boxed("Pictured").bg(image.opacity(0.5));
		row()
			.child(
				boxed("Bordered")
					.id("bordered")
					.border(px(6.))
					.border_brush(Brush::linear_gradient(90., [red(0.), blue(1.)]))
					.active(|style| style.border_color(rgb(GREEN))),
			)
			.child(
				boxed("Swept")
					.w(px(60.))
					.bg(Brush::sweep_gradient(point(0.5, 0.5), 0., [
						red(0.),
						red(0.5),
						blue(0.5),
						blue(1.),
					])),
			)
			.child(if self.whole {
				let mut struck = pictured
					.text_color(black())
					.text_brush(Brush::image(Arc::clone(&self.green)));
				struck.text_style().strikethrough = Some(StrikethroughStyle {
					thickness: px(8.),
					color: None,
				});
				struck
			} else {
				pictured.border(px(6.)).border_brush(image)
			})
	}
}

impl Render for Effects {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let swap = cx.listener(|effects: &mut Self, _: &ClickEvent, _, cx| {
			effects.whole = !effects.whole;
			cx.notify();
		});
		let (across, swapped) = if self.whole {
			(270., boxed("Whole").bg(rgb(GREEN)))
		} else {
			let gradient = boxed("Shaped").bg(linear_gradient(90., red(0.), blue(1.)));
			(90., gradient.clip_path(&diamond(), VIEW_BOX))
		};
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
					.child(boxed("Across").rounded(px(16.)).bg(linear_gradient(
						across,
						red(0.25),
						blue(0.75),
					)))
					.child(boxed("Corner").bg(linear_gradient(45., red(0.), blue(1.)))),
			)
			.child(
				row()
					.child(boxed("Radial").bg(radial_gradient(
						point(0.25, 0.5),
						0.5,
						red(0.),
						blue(1.),
					)))
					.child(
						boxed("Pressed")
							.id("pressed")
							.bg(linear_gradient(90., red(0.), blue(1.)))
							.active(|style| style.bg(rgb(GREEN))),
					)
					.child(div().w(px(0.)).bg(linear_gradient(90., red(0.), blue(1.)))),
			)
			.child(
				row()
					.child(
						boxed("Cut")
							.border(px(6.))
							.border_color(rgb(BLUE))
							.clip_path(&diamond(), VIEW_BOX)
							.child(div().absolute().inset_0().bg(rgb(GREEN))),
					)
					.child(swapped.id("swapped").on_click(swap)),
			)
			.child(
				row()
					.gap_x(px(48.))
					.child(boxed("Blurred").bg(black()).blur(BLUR))
					.child(
						boxed("Round")
							.rounded_full()
							.child(div().absolute().inset_0().bg(black()))
							.when(self.whole, |round| round.blur(BLUR)),
					),
			)
			.child(self.brushed())
			.children(hosted())
			.child(
				text_input(&self.typed)
					.w(px(120.))
					.h(px(60.))
					.bg(rgb(GREEN))
					.border(px(6.))
					.border_color(rgb(BLUE))
					.clip_path(&diamond(), VIEW_BOX),
			)
	}
}

/// An image 1 px high of `pixels`.
fn picture(pixels: &[[u8; 4]]) -> Arc<RenderImage> {
	let width = u32::try_from(pixels.len()).expect("the images are a few pixels wide");
	let image = RgbaImage::from_raw(width, 1, pixels.concat()).expect("each pixel is four bytes");
	Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

/// The boxes that what the fixture's host registered decorates, draws through or draws in, with a
/// blur that reads past the edges of its box beside one that the host's effect tints.
fn hosted() -> [Div; 3] {
	[
		row()
			.child(
				boxed("Oval")
					.bg(rgb(GREEN))
					.decorate(OVAL, &BTreeMap::from([("inset", 30)])),
			)
			.child(
				boxed("Shifted")
					.bg(black())
					.render_effect(SHIFT, &BTreeMap::from([("fraction", 0.5)])),
			),
		row()
			.gap_x(px(48.))
			.child(
				boxed("Clamped")
					.bg(black())
					.blur(BLUR)
					.blur_tile_mode(TileMode::Clamp),
			)
			.child(
				boxed("Hazy")
					.bg(black())
					.blur(BLUR)
					.render_effect(TINT, &BTreeMap::from([("color", "#0000ff")])),
			),
		// A canvas with no insets would be put below the label.
		boxed("Disc").bg(white()).child(
			canvas(|_, _, _| (), disc)
				.absolute()
				.top_0()
				.left_0()
				.w(px(120.))
				.h(px(60.)),
		),
	]
}

fn disc(bounds: Bounds<Pixels>, (): (), window: &mut Window, _: &mut App) {
	let color = BTreeMap::from([("color", "#0000ff")]);
	window.paint_host_command(DISC, bounds, &[20.], &color);
}

fn row() -> Div {
	div().flex().gap_x(px(16.))
}

fn boxed(label: &'static str) -> Div {
	div()
		.relative()
		.w(px(120.))
		.h(px(60.))
		.text_xs()
		// Transparent label lets UI tests locate the box without covering its effect.
		.text_color(transparent_black())
		.child(label)
}

fn red(percentage: f32) -> LinearColorStop {
	linear_color_stop(rgb(RED), percentage)
}

fn blue(percentage: f32) -> LinearColorStop {
	linear_color_stop(rgb(BLUE), percentage)
}

fn diamond() -> Path {
	let corners = |corners: [(f32, f32); 4]| corners.map(|(x, y)| point(px(x), px(y)));
	let mut builder = PathBuilder::fill();
	builder.add_polygon(&corners([(5., 0.), (10., 5.), (5., 10.), (0., 5.)]), true);
	builder.add_polygon(&corners([(4., 4.), (6., 4.), (6., 6.), (4., 6.)]), true);
	builder.build().expect("the corners are finite")
}

/// Opens the app's window, with the box that a click replaces cut to the diamond.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Effects>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Effects {
			whole: false,
			typed: cx.new(TextInputState::new),
			// The pixels are blue, green, red and alpha, whatever their type calls them.
			halves: picture(&[[0, 0, 0xff, 0xff], [0xff, 0, 0, 0xff]]),
			green: picture(&[[0x50, 0xa0, 0x30, 0xff]]),
		})
	})
}
