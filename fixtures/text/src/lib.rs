//! Text in each of the styles an app can give it or a part of it, texts with images in the place
//! of parts of them, and texts that a button gives another style, other words, no words, other
//! parts or other images. Then a line of more words than fit across a phone is in the middle of the screen,
//! then texts with images that are as wide as their ratio makes them, follow the font scale, have a
//! background or are drawn over the image before them, texts whose letters are filled with a
//! gradient or an image or cast shadows, the last of them on two centered lines, inputs whose
//! highlights are painted and cast shadows as those texts' do, texts cut at their start or their
//! middle, runs raised or larger than their text, images at the top and the bottom of a high line,
//! texts, a highlight and an input whose lines are thick, colored or wavy, texts whose own letters
//! are filled with a brush, texts that are cut with an ellipsis of their own, and last texts with
//! images made of layers.

use std::array;
use std::ops::Range;
use std::path::Path;

use gpui::android::{
	Brush, ImageLayer, InlineAlignment, InlineImage, SafeAreaElement, StyledExt, StyledTextExt,
	TextInputState, TextShadow, text_input,
};
use gpui::prelude::*;
use gpui::{
	Anchor, App, Application, Div, Entity, FontStyle, FontWeight, HighlightStyle, Hsla, Result,
	SharedString, SharedUri, StrikethroughStyle, StyledText, TextOverflow, TextStyle,
	UnderlineStyle, Window, WindowHandle, WindowOptions, black, blue, div, font, green,
	linear_color_stop, point, px, red, relative, rgb, size, white, yellow,
};

const PANGRAM: &str = "Sphinx of black quartz";

// Longer than two phone lines; every word ends in a tall letter so pixel tests can distinguish
// an ellipsis from the end of a word.
const LONG: &str = "Each bold child held each kind old lord and told all which wild cold wind had \
                    chilled each hill and filled each field with dark and dread until all had fled \
                    and hid and each would hold still and look";

const TWO_LINES: &str = "Each bold child held each kind old lord and told all which wild cold \
                         wind had chilled each hill\nEnd";
const WRAPPED: &str = "Each bold child held each kind old lord and told all which wild cold wind \
                       had chilled each hill :blue:";
const CUT: &str = ":red: Each bold child held each kind old lord and told all which wild cold wind \
                   had chilled each hill :red:";

const PAINTED: &str = "Painted";

// Pixel tests tell a line of underscores from letters and from "…".
const OWN_ELLIPSIS: SharedString = SharedString::new_static("____");

const RED: &str = "file:///android_asset/red.png";
const GREEN: &str = "file:///android_asset/green.png";
const BLUE: &str = "file:///android_asset/blue.png";
const WIDE_SVG: &str = "file:///android_asset/wide.svg";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Text {
	restyled: bool,
	decorated_input: Entity<TextInputState>,
	painted_inputs: [Entity<TextInputState>; 4],
}

impl Render for Text {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let restyle = cx.listener(|text: &mut Self, _, _, cx| {
			text.restyled = !text.restyled;
			cx.notify();
		});
		div()
			.id("texts")
			.size_full()
			.safe_area_padding()
			.overflow_y_scroll()
			.p_4()
			.bg(white())
			.child(
				div()
					.id("restyle")
					.p_3()
					.bg(rgb(0xe3_e5e8))
					.active(|style| style.bg(rgb(0xc4_c9ce)))
					.on_click(restyle)
					.child("Restyle"),
			)
			.children(styles())
			.children(self.restyled_styles())
			.children(runs())
			.children(self.restyled_runs())
			.children(inline_images())
			.child(self.restyled_images())
			.child(self.restyled_spacing())
			.children(spaced_labels())
			.child(div().child(if self.restyled { "" } else { "Emptied" }))
			.child(overhanging())
			.children(drawn_images())
			.children(painted(&self.painted_inputs, cx))
			.children(cut_and_placed())
			.children(decorated(&self.decorated_input, cx))
			.children(self.brushed())
			.children(cut_with_their_own_ellipsis())
			.children(layered_images())
	}
}

fn cut_with_their_own_ellipsis() -> [Div; 7] {
	let cut = |overflow: TextOverflow| div().text_overflow(overflow).child(LONG);
	// The image is among the words that are cut, and must not make a line higher.
	let last_word = LONG.len() - 4..LONG.len();
	let high = InlineImage::new(RED, size(px(20.), px(60.)));
	[
		cut(TextOverflow::Truncate(OWN_ELLIPSIS)).whitespace_nowrap(),
		cut(TextOverflow::TruncateStart(OWN_ELLIPSIS)).whitespace_nowrap(),
		cut(TextOverflow::TruncateMiddle(OWN_ELLIPSIS)).whitespace_nowrap(),
		div()
			.text_overflow(TextOverflow::Truncate(OWN_ELLIPSIS))
			.line_clamp(2)
			.child(StyledText::new(LONG).with_inline_images([(last_word, high)])),
		div()
			.text_overflow(TextOverflow::TruncateStart(OWN_ELLIPSIS))
			.whitespace_nowrap()
			.child(format!("{LONG}\nand a line after it")),
		// The part of the long word that is left would fit beside the short one without the ellipsis.
		div()
			.text_overflow(TextOverflow::Truncate(OWN_ELLIPSIS))
			.line_clamp(2)
			.child(format!("To {}", "w".repeat(200))),
		cut(TextOverflow::Truncate(OWN_ELLIPSIS))
			.whitespace_nowrap()
			.text_bg(yellow())
			.text_brush(Brush::from(blue())),
	]
}

/// A thick red underline, a wavy one, a highlight that is struck through thick and green and
/// underlined wavy and blue, thick red underlines of a text and of a highlight on yellow, a
/// highlight whose gradient fills its underline too, and an input whose highlight is on yellow and
/// underlined thick and red.
fn decorated(input: &Entity<TextInputState>, cx: &App) -> [Div; 7] {
	let highlight = HighlightStyle {
		strikethrough: Some(StrikethroughStyle {
			thickness: px(4.),
			color: Some(green()),
		}),
		underline: Some(UnderlineStyle {
			thickness: px(2.),
			color: Some(blue()),
			wavy: true,
		}),
		..HighlightStyle::default()
	};
	let underlined = HighlightStyle {
		underline: Some(UnderlineStyle {
			thickness: px(4.),
			color: Some(red()),
			wavy: false,
		}),
		background_color: Some(yellow()),
		..HighlightStyle::default()
	};
	let filled = HighlightStyle {
		brush: Some(Brush::linear_gradient(90., [
			linear_color_stop(red(), 0.),
			linear_color_stop(blue(), 1.),
		])),
		underline: Some(UnderlineStyle {
			thickness: px(4.),
			..UnderlineStyle::default()
		}),
		..HighlightStyle::default()
	};
	let start = input.read(cx).text().find(PAINTED);
	let highlights = start.map(|start| (start..start + PAINTED.len(), underlined.clone()));
	[
		as_wide_as_it_is()
			.underline()
			.text_decoration_4()
			.text_decoration_color(red())
			.child("Thick"),
		as_wide_as_it_is()
			.text_size(px(32.))
			.underline()
			.text_decoration_2()
			.text_decoration_wavy()
			.child("Rumor"),
		as_wide_as_it_is()
			.text_size(px(32.))
			.child(highlighted("Plain struck", 6..12, highlight)),
		as_wide_as_it_is()
			.text_bg(yellow())
			.underline()
			.text_decoration_4()
			.text_decoration_color(red())
			.child("Marked"),
		as_wide_as_it_is().child(highlighted("Plain marked", 6..12, underlined)),
		as_wide_as_it_is().child(highlighted(PAINTED, 0..PAINTED.len(), filled)),
		as_wide_as_it_is().child(text_input(input).highlights(highlights).w(px(320.))),
	]
}

fn cut_and_placed() -> [Div; 4] {
	let raised = HighlightStyle {
		color: Some(red()),
		baseline_shift: Some(px(8.).into()),
		..HighlightStyle::default()
	};
	let larger = HighlightStyle {
		color: Some(blue()),
		font_size: Some(px(48.).into()),
		..HighlightStyle::default()
	};
	[
		div()
			.overflow_hidden()
			.whitespace_nowrap()
			.text_ellipsis_start()
			.child(LONG),
		div()
			.overflow_hidden()
			.whitespace_nowrap()
			.text_ellipsis_middle()
			.child(LONG),
		as_wide_as_it_is()
			.text_size(px(32.))
			.child(StyledText::new("HHH").with_highlights([(1..2, raised), (2..3, larger)])),
		div()
			.line_height(px(48.))
			.child(with_images("Top :red: bottom :blue:", [
				(4..9, image(RED, 16.).align(InlineAlignment::Top)),
				(17..23, image(BLUE, 16.).align(InlineAlignment::Bottom)),
			])),
	]
}

fn overhanging() -> Div {
	div()
		.flex()
		.flex_col()
		.items_center()
		.whitespace_nowrap()
		.child(LONG)
}

// Material's smallest label style with 0.5 px letter spacing: at 2.625 px/dp (the test emulator's
// density), the first two labels have integer pixel widths and the third does not.
fn spaced_labels() -> [Div; 3] {
	["Cookie4Sided", "PuffyDiamond", "Cookie12Sided"].map(|label| {
		as_wide_as_it_is()
			.text_size(px(11.))
			.line_height(px(16.))
			.font_weight(FontWeight::MEDIUM)
			.letter_spacing(px(0.5))
			.child(label)
	})
}

fn styles() -> Vec<Div> {
	vec![
		as_wide_as_it_is().child(PANGRAM),
		as_wide_as_it_is()
			.font_weight(FontWeight::BOLD)
			.child(PANGRAM),
		div().italic().child(PANGRAM),
		as_wide_as_it_is()
			.font_family("monospace")
			.child("iiiiiiii"),
		as_wide_as_it_is()
			.font_family("monospace")
			.child("mmmmmmmm"),
		div().line_height(px(40.)).child("Forty high"),
		div()
			.text_size(px(20.))
			.line_height(relative(2.))
			.child("Twice its size"),
		div().text_center().child("Center"),
		div().text_right().child("Right"),
		as_wide_as_it_is().whitespace_nowrap().child(LONG),
		div().whitespace_nowrap().child(TWO_LINES),
		div().truncate().child(LONG),
		div().line_clamp(2).child(LONG),
		div().line_clamp(2).text_ellipsis().child(LONG),
		div().underline().child("Underlined"),
		div().line_through().child("Struck"),
	]
}

fn runs() -> [Div; 10] {
	[
		as_wide_as_it_is().child(highlighted(PANGRAM, 0..PANGRAM.len(), FontWeight::BOLD)),
		as_wide_as_it_is().child(StyledText::new("iiiiiiii").with_runs(vec![
			gpui::TextRun {
				font: font("monospace"),
				..TextStyle::default().to_run(4)
			},
			TextStyle::default().to_run(4),
		])),
		as_wide_as_it_is().child(StyledText::new("iiiiiiii").with_runs(vec![gpui::TextRun {
			font: font("monospace"),
			..TextStyle::default().to_run(8)
		}])),
		as_wide_as_it_is()
			.font_family("monospace")
			.child(highlighted("iiiiiiii", 0..8, FontStyle::Italic)),
		div().child(highlighted("Red and black", 0..3, red())),
		div().text_bg(yellow()).child("Marked"),
		div().child(highlighted("Plain marked", 6..12, HighlightStyle {
			background_color: Some(yellow()),
			..HighlightStyle::default()
		})),
		div().child(highlighted("Underlined", 0..10, HighlightStyle {
			underline: Some(UnderlineStyle {
				thickness: px(1.),
				..UnderlineStyle::default()
			}),
			..HighlightStyle::default()
		})),
		div().child(highlighted("Struck", 0..6, HighlightStyle {
			strikethrough: Some(StrikethroughStyle {
				thickness: px(1.),
				..StrikethroughStyle::default()
			}),
			..HighlightStyle::default()
		})),
		div().underline().child(
			StyledText::new("Not underlined").with_runs(vec![TextStyle::default().to_run(14)]),
		),
	]
}

impl Text {
	fn restyled_styles(&self) -> [Div; 3] {
		[
			as_wide_as_it_is()
				.when(self.restyled, |text| text.font_weight(FontWeight::BOLD))
				.child(PANGRAM),
			as_wide_as_it_is()
				.when(self.restyled, |text| text.line_height(px(40.)))
				.child("Higher"),
			div()
				.when(self.restyled, |text| text.text_center().underline())
				.child("Centered"),
		]
	}

	fn restyled_spacing(&self) -> Div {
		as_wide_as_it_is()
			.when(self.restyled, |text| text.letter_spacing(px(2.)))
			.child(PANGRAM)
	}

	/// Texts whose own letters are filled with a brush, the fourth of them once it is restyled, the
	/// fifth cut at its end and the last underlined.
	fn brushed(&self) -> [Div; 6] {
		let large = || {
			as_wide_as_it_is()
				.text_size(px(32.))
				.font_weight(FontWeight::BLACK)
		};
		let across = |from: Hsla, to: Hsla| {
			Brush::linear_gradient(90., [
				linear_color_stop(from, 0.),
				linear_color_stop(to, 1.),
			])
		};
		let lime = || Hsla::from(rgb(0x00_ff00));
		let parts = StyledText::new("Fill black lime end").with_highlights([
			(5..10, HighlightStyle::color(black())),
			(11..15, HighlightStyle {
				brush: Some(across(lime(), lime())),
				..HighlightStyle::default()
			}),
		]);
		[
			large()
				.text_bg(yellow())
				.text_brush(across(red(), blue()))
				.child("Brushed\nlines"),
			large().text_brush(across(red(), blue())).child(parts),
			large()
				.text_brush(Brush::image(SharedUri::from(GREEN)))
				.child(highlighted("Image faint", 6..11, HighlightStyle {
					brush: Some(Brush::image(SharedUri::from(GREEN)).opacity(0.5)),
					..HighlightStyle::default()
				})),
			large()
				.when(self.restyled, |text| {
					text.text_brush(across(lime(), lime()))
				})
				.child(StyledText::new("Filled").selectable()),
			div()
				.truncate()
				.text_bg(yellow())
				.text_brush(across(red(), blue()))
				.child(highlighted(LONG, 0..6, HighlightStyle {
					background_color: Some(lime().opacity(0.5)),
					..HighlightStyle::default()
				})),
			large()
				.text_bg(lime().opacity(0.5))
				.text_brush(across(red(), blue()))
				.underline()
				.child("Underlined"),
		]
	}

	fn restyled_images(&self) -> Div {
		let text = if self.restyled {
			with_images("Swapped :green:", [(8..15, image(GREEN, 16.))])
		} else {
			with_images("Swap :red:", [(5..10, image(RED, 16.))])
		};
		as_wide_as_it_is().child(text)
	}

	fn restyled_runs(&self) -> [Div; 3] {
		let words = if self.restyled {
			PANGRAM
		} else {
			"SPHINX OF BLACK QUARTZ"
		};
		let bold = if self.restyled { PANGRAM.len() } else { 0 };
		[
			as_wide_as_it_is().child(highlighted(words, 0..words.len(), FontWeight::BOLD)),
			as_wide_as_it_is().child(highlighted(PANGRAM, 0..bold, FontWeight::BOLD)),
			div()
				.when(self.restyled, |text| text.text_bg(yellow()))
				.child("Marked"),
		]
	}
}

fn inline_images() -> [Div; 9] {
	let nowhere = InlineImage::new(Path::new("red.png"), size(px(16.), px(16.)));
	let wide = InlineImage::new(SharedUri::from(BLUE), size(px(32.), px(16.)));
	let no_size = InlineImage::new(SharedUri::from(RED), size(px(0.), px(0.)));
	[
		as_wide_as_it_is().child(with_images("Hi :red: there", [(3..8, image(RED, 16.))])),
		as_wide_as_it_is().child(with_images("Hi :red: there", [(3..8, nowhere)])),
		as_wide_as_it_is().child(with_images("Tall :blue: line", [(5..11, image(BLUE, 40.))])),
		div().child(with_images(WRAPPED, [(
			WRAPPED.len() - 6..WRAPPED.len(),
			image(BLUE, 40.),
		)])),
		div().truncate().child(with_images(CUT, [
			(0..5, image(RED, 16.)),
			(CUT.len() - 5..CUT.len(), image(RED, 16.)),
		])),
		div()
			.text_center()
			.child(with_images(":green:", [(0..7, image(GREEN, 16.))])),
		as_wide_as_it_is().child(
			highlighted("ab:blue:cd", 1..5, red()).with_inline_images([(2..8, image(BLUE, 16.))]),
		),
		as_wide_as_it_is().child(with_images(":red: and :blue:", [
			(0..5, image(RED, 16.)),
			(10..16, wide),
		])),
		as_wide_as_it_is().child(with_images("No :red: room", [(3..8, no_size)])),
	]
}

fn drawn_images() -> [Div; 4] {
	let natural = InlineImage::with_height(SharedUri::from(WIDE_SVG), px(16.));
	let badge = InlineImage::new(SharedUri::from(RED), size(px(32.), px(16.))).background(yellow());
	#[expect(
		deprecated,
		reason = "an overlay is drawn as before until it is removed"
	)]
	let overlay = image(GREEN, 8.).overlay();
	[
		as_wide_as_it_is().child(with_images("Hi :wide: there", [(3..9, natural)])),
		as_wide_as_it_is().child(with_images("Hi :red: there", [(
			3..8,
			image(RED, 16.).scale_with_font(),
		)])),
		as_wide_as_it_is().child(with_images("Hi :badge: there", [(3..10, badge)])),
		as_wide_as_it_is().child(with_images(":blue::zw: after", [
			(0..6, image(BLUE, 16.)),
			(6..10, overlay),
		])),
	]
}

fn layered_images() -> [Div; 5] {
	let layer =
		|uri: &'static str, side| ImageLayer::new(SharedUri::from(uri), size(px(side), px(side)));
	let dot = image(BLUE, 16.)
		.layer(layer(RED, 6.).anchor(Anchor::BottomRight))
		.scale_with_font();
	let badge = layer(RED, 8.)
		.anchor(Anchor::TopRight)
		.offset(point(px(4.), px(-3.)));
	let icon = || image(BLUE, 16.).layer(badge.clone());
	let flag = ImageLayer::with_height(SharedUri::from(WIDE_SVG), px(12.))
		.anchor(Anchor::LeftCenter)
		.offset(point(px(4.), px(0.)));
	let pin = image(BLUE, 16.).layer(flag).fit_layers();
	let stack = image(BLUE, 16.)
		.layer(ImageLayer::new(SharedUri::from(RED), size(px(14.), px(12.))).background(yellow()))
		.layer(layer(GREEN, 4.));
	[
		as_wide_as_it_is().child(with_images("Hi :dot: there", [(3..8, dot)])),
		as_wide_as_it_is().child(with_images(":badge::green:", [
			(0..7, icon()),
			(7..14, image(GREEN, 16.)),
		])),
		as_wide_as_it_is().child(with_images(":badge::green:", [
			(0..7, icon().fit_layers().align(InlineAlignment::Top)),
			(7..14, image(GREEN, 16.)),
		])),
		as_wide_as_it_is().child(with_images("Hi :pin: there", [(3..8, pin)])),
		as_wide_as_it_is().child(with_images("Hi :stack: there", [(3..10, stack)])),
	]
}

/// The painted texts, and the four `inputs`, whose highlights of the word "Painted" are those of
/// the first four texts.
fn painted(inputs: &[Entity<TextInputState>; 4], cx: &App) -> [Div; 12] {
	let from_red = || [linear_color_stop(red(), 0.), linear_color_stop(blue(), 1.)];
	let filled = |brush| HighlightStyle {
		brush: Some(brush),
		..HighlightStyle::default()
	};
	let shadow = TextShadow {
		color: red(),
		offset: point(px(2.), px(2.)),
		blur_radius: px(0.),
	};
	let on_yellow = HighlightStyle {
		brush: Some(Brush::linear_gradient(90., [
			linear_color_stop(green(), 0.),
			linear_color_stop(blue(), 1.),
		])),
		shadows: vec![shadow],
		background_color: Some(yellow()),
		..HighlightStyle::default()
	};
	let painted = [
		filled(Brush::linear_gradient(90., from_red())),
		filled(Brush::radial_gradient(point(0.5, 0.5), 0.5, from_red())),
		filled(Brush::image(SharedUri::from(GREEN))),
		HighlightStyle {
			shadows: vec![shadow, TextShadow {
				color: blue(),
				offset: point(px(-2.), px(-2.)),
				blur_radius: px(0.),
			}],
			..HighlightStyle::default()
		},
	];
	let large = || {
		as_wide_as_it_is()
			.text_size(px(32.))
			.font_weight(FontWeight::BLACK)
	};
	// The highlight stays on the word as the user types before it.
	let [linear_input, radial_input, image_input, shadowed_input] = array::from_fn(|index| {
		let state = &inputs[index];
		let start = state.read(cx).text().find(PAINTED);
		let highlights = start.map(|start| (start..start + PAINTED.len(), painted[index].clone()));
		large().child(text_input(state).highlights(highlights).w(px(320.)))
	});
	let [linear, radial, image, shadowed] = painted;
	let [linear, radial, image, shadowed, backed] = [linear, radial, image, shadowed, on_yellow]
		.map(|highlight| large().child(highlighted(PAINTED, 0..7, highlight)));
	let wrapped = div().w(px(300.)).text_center().child(highlighted(
		"Plain shadowed\nwords",
		6..20,
		HighlightStyle {
			shadows: vec![shadow],
			background_color: Some(yellow()),
			..HighlightStyle::default()
		},
	));
	let [farthest_circle, farthest_ellipse] = [
		filled(Brush::radial_gradient(point(0.25, 0.5), 1., from_red()).farthest_corner()),
		filled(
			Brush::radial_gradient(point(0.5, 0.5), 1., from_red())
				.ellipse()
				.farthest_corner(),
		),
	]
	.map(|highlight| large().child(highlighted("WIDE RADIAL", 0..11, highlight)));
	[
		linear,
		radial,
		image,
		shadowed,
		backed,
		wrapped,
		farthest_circle,
		farthest_ellipse,
		linear_input,
		radial_input,
		image_input,
		shadowed_input,
	]
}

fn with_images<const N: usize>(
	text: &'static str, images: [(Range<usize>, InlineImage); N],
) -> StyledText {
	StyledText::new(text).with_inline_images(images)
}

fn image(uri: &'static str, side: f32) -> InlineImage {
	InlineImage::new(SharedUri::from(uri), size(px(side), px(side)))
}

fn highlighted(
	text: &'static str, range: Range<usize>, highlight: impl Into<HighlightStyle>,
) -> StyledText {
	StyledText::new(text).with_highlights([(range, highlight.into())])
}

// Flex row leaves text at its intrinsic width instead of stretching it to the container width.
fn as_wide_as_it_is() -> Div {
	div().flex()
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Text>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Text {
			restyled: false,
			decorated_input: painted_input(cx),
			painted_inputs: array::from_fn(|_| painted_input(cx)),
		})
	})
}

fn painted_input(cx: &mut App) -> Entity<TextInputState> {
	cx.new(|cx| {
		let mut input = TextInputState::new(cx);
		input.set_text(PAINTED, cx);
		input
	})
}
