//! Texts whose letters can't be seen, but for the red that is behind some of each. Beside each text
//! are red boxes where `measure_text` says that those letters are, which are to look the same. A tap
//! on a text says which of its bytes is under it.

use std::ops::Range;

use gpui::android::{AccessibleElement, InlineImage, SafeAreaElement, StyledTextExt, WindowExt};
use gpui::prelude::*;
use gpui::{
	App, Application, HighlightStyle, MouseButton, MouseUpEvent, Pixels, Result, SharedString,
	StyledText, TextAlign, TextOverflow, TextStyle, TextStyleRefinement, WhiteSpace, Window,
	WindowHandle, WindowOptions, div, px, red, size, transparent_black, white,
};

/// A whole number of pixels on a phone's screen, so that both columns are rounded alike.
const ROOM: Pixels = px(152.);

const SQUARE: &str = "data:image/png;base64,\
                      iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGOISP0EAALIAbDfJSJbAAAAAElFTkSuQmCC";

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Letters {
	tapped: SharedString,
}

/// A text of which the letters in `marked` are on red.
struct Sample {
	text: &'static str,
	marked: Range<usize>,
	image: Option<(Range<usize>, InlineImage)>,
	style: TextStyleRefinement,
}

impl Sample {
	fn new(text: &'static str, marked: Range<usize>) -> Self {
		Self {
			text,
			marked,
			image: None,
			style: TextStyleRefinement {
				color: Some(transparent_black()),
				..TextStyleRefinement::default()
			},
		}
	}

	fn image(mut self, range: Range<usize>, image: InlineImage) -> Self {
		self.image = Some((range, image));
		self
	}

	fn style(mut self, style: impl FnOnce(&mut TextStyleRefinement)) -> Self {
		style(&mut self.style);
		self
	}

	fn text(&self) -> StyledText {
		let on_red = HighlightStyle {
			background_color: Some(red()),
			..HighlightStyle::default()
		};
		StyledText::new(self.text)
			.with_highlights([(self.marked.clone(), on_red)])
			.with_inline_images(self.image.clone())
	}
}

fn samples() -> [Sample; 8] {
	[
		Sample::new("One two three four five six seven eight nine", 5..32),
		// "Hello world" in Hebrew, between words that are read the other way.
		Sample::new(
			"Say \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} to all 7",
			2..8,
		),
		Sample::new(
			"\u{5e9}\u{5dc}\u{5d5}\u{5dd} 42 \u{5e2}\u{5d5}\u{5dc}\u{5dd} and more",
			4..14,
		),
		Sample::new("Each bold child held each kind old lord", 34..39).style(|style| {
			style.white_space = Some(WhiteSpace::Nowrap);
			style.text_overflow = Some(TextOverflow::TruncateMiddle("~~~".into()));
		}),
		Sample::new(":box: beside the words that it moves", 6..16)
			.image(0..5, InlineImage::new(SQUARE, size(px(30.), px(40.)))),
		Sample::new("In the middle of lines with room between letters", 7..30).style(|style| {
			style.text_align = Some(TextAlign::Center);
			style.letter_spacing = Some(px(2.).into());
			style.font_size = Some(px(13.).into());
			style.line_height = Some(px(22.).into());
		}),
		// An "e" with its accent as a character of its own, and a family joined of three people.
		Sample::new(
			"e\u{301}\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467} are home with their dog",
			3..21,
		),
		// Only on screen does the image have its width.
		Sample::new(":box: up", 6..7).image(0..5, InlineImage::with_height(SQUARE, px(30.))),
	]
}

impl Render for Letters {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let rows = samples().into_iter().enumerate().map(|(index, sample)| {
			let measured = window.measure_text(
				sample.text(),
				&TextStyle::default().refined(sample.style.clone()),
				Some(ROOM),
			);
			let text = sample.text();
			let layout = text.layout().clone();
			let mut shown = div()
				.w(ROOM)
				.accessibility(|a| a.label(format!("Text {index}")))
				.on_mouse_up(
					MouseButton::Left,
					cx.listener(move |letters, up: &MouseUpEvent, _, cx| {
						let under = layout.index_for_position(up.position);
						letters.tapped = format!("Text {index}: {under:?}").into();
						cx.notify();
					}),
				)
				.child(text);
			*shown.text_style() = sample.style;
			let boxes = measured.bounds_for_range(sample.marked);
			div().flex().gap_x(px(16.)).child(shown).child(
				div()
					.relative()
					.w(ROOM)
					.h(measured.metrics().size.height)
					.accessibility(|a| a.label(format!("Boxes {index}")))
					.children(boxes.into_iter().map(|bounds| {
						div()
							.absolute()
							.left(bounds.left())
							.top(bounds.top())
							.w(bounds.size.width)
							.h(bounds.size.height)
							.bg(red())
					})),
			)
		});
		let rows: Vec<_> = rows.collect();
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(8.))
			.bg(white())
			.child(self.tapped.clone())
			.children(rows)
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Letters>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Letters {
			tapped: "Tap a letter".into(),
		})
	})
}
