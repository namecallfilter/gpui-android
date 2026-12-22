//! Texts whose letters can't be seen, but for the red that is behind some of each. Beside each text
//! are red boxes where `measure_text` says that those letters are, which are to look the same. A tap
//! on a text says which of its bytes is under it. The letters on red of an input are selected, and it
//! has its boxes from the host. After it are inputs that end in more spaces than fit on a line, each
//! beside a red line where the host says that its cursor is, and then texts of which each has another
//! direction, justification, line breaks or hyphens, and an input in each direction.

use std::ops::Range;

use gpui::android::{
	AccessibleElement, Hyphens, ImageLayer, InlineImage, LineBreak, SafeAreaElement,
	SelectionLayout, StyledExt, StyledTextExt, TextDirection, TextInputState, TextShadow,
	WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	Anchor, App, Application, Bounds, Div, Entity, HighlightStyle, MouseButton, MouseUpEvent,
	Pixels, Result, SharedString, StyledText, TextAlign, TextOverflow, TextStyle,
	TextStyleRefinement, UnderlineStyle, WhiteSpace, Window, WindowHandle, WindowOptions, div,
	point, px, red, relative, size, transparent_black, white,
};

/// A whole number of pixels on a phone's screen, so that both columns are rounded alike.
const ROOM: Pixels = px(152.);

/// How high a line of each of the [`paragraphs`] is.
const LINE: Pixels = px(24.);

// "Hello world" in Hebrew, among words that are read the other way.
const INPUT: &str = "One two \u{5e9}\u{5dc}\u{5d5}\u{5dd} 42 \u{5e2}\u{5d5}\u{5dc}\u{5dd} three four five six \
                     seven eight nine ten";
const SELECTED: Range<usize> = 4..60;

/// "One" and the Hebrew for it, which the inputs that end in spaces start with.
const SPACED: [&str; 2] = ["One", "\u{5d0}\u{5d7}\u{5d3}"];

const SQUARE: &str = "data:image/png;base64,\
                      iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGOISP0EAALIAbDfJSJbAAAAAElFTkSuQmCC";

const RED_SQUARE: &str = "data:image/png;base64,\
                          iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";

const DIRECTIONS: [TextDirection; 4] = [
	TextDirection::Content,
	TextDirection::LeftToRight,
	TextDirection::RightToLeft,
	TextDirection::Layout,
];

// "Hello" in Hebrew, after and before words that are read the other way, over two lines.
const LATIN_FIRST: &str = "Say \u{5e9}\u{5dc}\u{5d5}\u{5dd} to everyone at home";
const HEBREW_FIRST: &str = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} say all of us at home";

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
	input: Entity<TextInputState>,
	selected: Vec<Bounds<Pixels>>,
	spaced: [Entity<TextInputState>; 2],
	cursors: [Option<Bounds<Pixels>>; 2],
	directed: Entity<TextInputState>,
}

/// A text of which the letters in `marked` are on red, or as `mark` says.
struct Sample {
	text: &'static str,
	marked: Range<usize>,
	mark: HighlightStyle,
	image: Option<(Range<usize>, InlineImage)>,
	style: TextStyleRefinement,
}

impl Sample {
	fn new(text: &'static str, marked: Range<usize>) -> Self {
		Self {
			text,
			marked,
			mark: on_red(),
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
		StyledText::new(self.text)
			.with_highlights([(self.marked.clone(), self.mark.clone())])
			.with_inline_images(self.image.clone())
	}
}

fn on_red() -> HighlightStyle {
	HighlightStyle {
		background_color: Some(red()),
		..HighlightStyle::default()
	}
}

fn boxes(label: String, boxes: Vec<Bounds<Pixels>>) -> Div {
	div()
		.relative()
		.w(ROOM)
		.accessibility(|a| a.label(label))
		.children(boxes.into_iter().map(|bounds| {
			div()
				.absolute()
				.left(bounds.left())
				.top(bounds.top())
				.w(bounds.size.width)
				.h(bounds.size.height)
				.bg(red())
		}))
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
		Sample::new(":box: beside the words that it moves", 6..16).image(
			0..5,
			InlineImage::new(SQUARE, size(px(20.), px(30.)))
				.layer(
					ImageLayer::new(SQUARE, size(px(15.), px(15.)))
						.anchor(Anchor::TopRight)
						.offset(point(px(10.), px(-10.))),
				)
				.fit_layers(),
		),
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
		// Only on screen do the image and its layer have their widths.
		Sample::new(":box: up", 6..7).image(
			0..5,
			InlineImage::with_height(SQUARE, px(20.))
				.layer(ImageLayer::with_height(SQUARE, px(30.)))
				.fit_layers(),
		),
	]
}

/// The texts of each way to lay a paragraph out.
fn paragraphs() -> Vec<Sample> {
	let mut paragraphs = vec![
		Sample::new("Tea or milk :box: or some juice for everyone", 12..17)
			.image(12..17, InlineImage::new(RED_SQUARE, size(LINE, LINE)))
			.style(|style| style.text_align = Some(TextAlign::Justify)),
		Sample::new(
			"One two\u{a0}three four five six seven eight nine ten",
			0..49,
		)
		.style(|style| style.text_align = Some(TextAlign::Justify)),
	];
	for direction in DIRECTIONS {
		for (text, first_word) in [(LATIN_FIRST, 0..3), (HEBREW_FIRST, 0..8)] {
			paragraphs.push(
				Sample::new(text, first_word).style(|style| style.text_direction = Some(direction)),
			);
		}
	}
	for line_break in [LineBreak::Simple, LineBreak::Balanced] {
		paragraphs.push(
			Sample::new("One two three four five six", 0..27)
				.style(|style| style.line_break = Some(line_break)),
		);
	}
	// Android divides no word before the last line if it can choose.
	let divided = |hyphens: Hyphens| {
		Sample::new(
			"Something ex\u{ad}tra\u{ad}or\u{ad}di\u{ad}nar\u{ad}i\u{ad}ly long day at the sea",
			10..37,
		)
		.style(|style| {
			style.hyphens = Some(hyphens);
			style.line_break = Some(LineBreak::HighQuality);
		})
	};
	let mut shadowed = divided(Hyphens::Auto);
	shadowed.mark = HighlightStyle {
		shadows: vec![TextShadow {
			color: red(),
			..TextShadow::default()
		}],
		..HighlightStyle::default()
	};
	let mut underlined = divided(Hyphens::Auto);
	underlined.mark = HighlightStyle {
		underline: Some(UnderlineStyle {
			color: Some(red()),
			thickness: px(1.),
			wavy: false,
		}),
		..HighlightStyle::default()
	};
	paragraphs.extend([
		divided(Hyphens::None),
		divided(Hyphens::Auto),
		shadowed,
		underlined,
	]);
	let dot = ImageLayer::new(RED_SQUARE, size(px(10.), px(10.)))
		.anchor(Anchor::TopRight)
		.offset(point(px(-4.), px(5.)));
	paragraphs.push(
		Sample::new(":box:", 0..5)
			.image(
				0..5,
				InlineImage::new(SQUARE, size(px(40.), px(20.))).layer(dot),
			)
			.style(|style| style.text_direction = Some(TextDirection::Layout)),
	);
	for paragraph in &mut paragraphs {
		paragraph.style.line_height = Some(LINE.into());
	}
	paragraphs
}

impl Render for Letters {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let all = samples().into_iter().chain(paragraphs());
		let rows =
			all.enumerate().map(|(index, sample)| {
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
				let marked = measured.bounds_for_range(sample.marked);
				div().flex().gap_x(px(16.)).child(shown).child(
					boxes(format!("Boxes {index}"), marked).h(measured.metrics().size.height),
				)
			});
		let mut rows: Vec<_> = rows.collect();
		let paragraphs = rows.split_off(samples().len());
		let directed = DIRECTIONS.map(|direction| {
			text_input(&self.directed)
				.w(ROOM)
				.text_direction(direction)
				.line_break(LineBreak::Balanced)
				.hyphens(Hyphens::Auto)
		});
		let selected = cx.listener(|letters: &mut Self, layout: &SelectionLayout, _, cx| {
			letters.selected.clone_from(&layout.selection);
			cx.notify();
		});
		let input = text_input(&self.input)
			.highlights([(SELECTED, on_red())])
			.on_selection_layout(selected)
			.multi_line()
			.max_lines(2)
			.w(ROOM)
			.p(px(4.))
			// As high as the letters' background, which is only the height of the font.
			.line_height(relative(1.171_875))
			.text_color(transparent_black());
		let spaced = self.spaced.iter().zip(self.cursors).enumerate();
		let spaced = spaced.map(|(index, (state, cursor))| {
			let moved = cx.listener(move |letters: &mut Self, layout: &SelectionLayout, _, cx| {
				letters.cursors[index] = layout.cursor;
				cx.notify();
			});
			let input = text_input(state)
				.on_selection_layout(moved)
				.multi_line()
				.w(ROOM)
				.p(px(4.));
			let line = cursor
				.map(|at| Bounds::new(at.origin, size(at.size.width + px(1.), at.size.height)));
			let cursor = boxes(format!("Cursor {index}"), Vec::from_iter(line));
			div().flex().gap_x(px(16.)).child(input).child(cursor)
		});
		let spaced: Vec<_> = spaced.collect();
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
			.child(
				div()
					.flex()
					.gap_x(px(16.))
					.child(input)
					.child(boxes("Selected".into(), self.selected.clone())),
			)
			.children(spaced)
			.children(paragraphs)
			.children(directed)
	}
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Letters>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Letters {
			tapped: "Tap a letter".into(),
			input: cx.new(|cx| {
				let mut input = TextInputState::new(cx);
				input.set_text(INPUT, cx);
				input.set_selection(SELECTED, cx);
				input
			}),
			selected: Vec::new(),
			spaced: SPACED.map(|word| {
				cx.new(|cx| {
					let mut spaced = TextInputState::new(cx);
					spaced.set_text(format!("{word}{:60}", ""), cx);
					let end = spaced.text().len();
					spaced.set_selection(end..end, cx);
					spaced
				})
			}),
			cursors: [None; 2],
			directed: cx.new(|cx| {
				let mut directed = TextInputState::new(cx);
				directed.set_text(LATIN_FIRST, cx);
				directed
			}),
		})
	})
}
