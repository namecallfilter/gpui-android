//! Exercises `StyledText` and `InteractiveText` inside a scrollable page: clickable links and
//! mentions in clickable cards, wrapped/RTL text, inline images, text selection with an action of
//! the app's, inline elements, a mention that a long press presses, a link that holds an element,
//! and `line_clamp` truncation.

use std::ops::Range;

use gpui::android::{
	ImageLayer, InlineElement, InlineImage, InteractiveTextExt, SafeAreaElement, SelectionConfig,
	StyledTextExt, TextWithElements,
};
use gpui::prelude::*;
use gpui::{
	Anchor, App, Application, Div, HighlightStyle, InteractiveText, Result, SharedString, Stateful,
	StyledText, UnderlineStyle, Window, WindowHandle, WindowOptions, div, point, px, rgb, size,
	white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const SQUARE: &str = "data:image/png;base64,\
                      iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGOISP0EAALIAbDfJSJbAAAAAElFTkSuQmCC";

const MENTION: &str = "@ann wrote this";
const TERMS: &str = "Read the terms\nof service that apply here";
const WAVE: &str = ":wave: wave back";
// "Link and more words", in Hebrew.
const HEBREW: &str = "\u{5e7}\u{5d9}\u{5e9}\u{5d5}\u{5e8} \u{5d5}\u{5e2}\u{5d5}\u{5d3} \
                      \u{5de}\u{5d9}\u{5dc}\u{5d9}\u{5dd}";
const QUOTE: &str = "Hold a word\nto copy it";
const LIKE: &str = "Tap the button\nto :like: this";
const CUT: &str = "Only one line\nshows, not :new:";
const SHARED: &str = "@bo shared :new: posts";

/// The app's one screen.
#[derive(Debug)]
pub struct Paragraphs {
	clicked: Vec<SharedString>,
	/// Whether the lines of the paragraph with the button end at the right side.
	at_right: bool,
}

impl Paragraphs {
	fn names(
		what: &'static str, cx: &Context<Self>,
	) -> impl Fn(usize, &mut Window, &mut App) + 'static {
		let paragraphs = cx.entity();
		move |_, _, cx| {
			paragraphs.update(cx, |paragraphs, cx| {
				paragraphs.clicked.push(what.into());
				cx.notify();
			});
		}
	}

	/// A selection action that names what it was chosen for.
	fn shout(cx: &Context<Self>) -> SelectionConfig {
		let paragraphs = cx.entity();
		SelectionConfig::new().action("Shout", move |selected, _, cx| {
			paragraphs.update(cx, |paragraphs, cx| {
				let shouted = selected.text.to_uppercase();
				paragraphs.clicked.push(shouted.into());
				cx.notify();
			});
		})
	}

	fn card(cx: &Context<Self>) -> Stateful<Div> {
		let open = cx.listener(|paragraphs: &mut Self, _, _, cx| {
			paragraphs.clicked.push("Card opened".into());
			cx.notify();
		});
		div()
			.id("card")
			.flex()
			.flex_none()
			.p_4()
			.bg(rgb(0xe0_e0e0))
			.on_click(open)
			.child(linked(
				"mention",
				StyledText::new(MENTION),
				0..4,
				Self::names("Mention", cx),
			))
	}

	fn like(cx: &Context<Self>) -> TextWithElements {
		let like = cx.listener(|paragraphs: &mut Self, _, _, cx| {
			paragraphs.clicked.push("Liked".into());
			cx.notify();
		});
		let button = div()
			.id("like")
			.flex()
			.size_full()
			.items_center()
			.justify_center()
			.bg(rgb(0x1a_5fb4))
			.text_color(white())
			.on_click(like)
			.child("Like");
		StyledText::new(LIKE)
			.with_inline_elements([(18..24, InlineElement::new(button, size(px(56.), px(28.))))])
	}

	fn shared(cx: &Context<Self>) -> TextWithElements {
		let paragraphs = cx.entity();
		let clicked = move |index: usize, _: &mut Window, cx: &mut App| {
			paragraphs.update(cx, |paragraphs, cx| {
				paragraphs
					.clicked
					.push(["Bo", "New", "Posts"][index].into());
				cx.notify();
			});
		};
		let paragraphs = cx.entity();
		let held = move |_, _: &mut Window, cx: &mut App| {
			paragraphs.update(cx, |paragraphs, cx| {
				paragraphs.clicked.push("Bo held".into());
				cx.notify();
			});
		};
		let badge = div().size_full().bg(rgb(0xe0_e0e0)).child("new");
		#[expect(
			clippy::single_range_in_vec_init,
			reason = "`on_long_press` takes a list of ranges, and the mention is the one"
		)]
		let mention = vec![0..3];
		InteractiveText::new("shared", StyledText::new(SHARED))
			.on_click(vec![0..3, 11..16, 17..SHARED.len()], clicked)
			.on_long_press(mention, held)
			.with_inline_elements([(11..16, InlineElement::new(badge, size(px(40.), px(20.))))])
	}
}

fn cut() -> TextWithElements {
	let badge = div().size_full().bg(rgb(0xe0_e0e0)).child("New");
	StyledText::new(CUT).with_inline_elements([(
		25..CUT.len(),
		InlineElement::new(badge, size(px(40.), px(20.))),
	)])
}

fn linked(
	id: &'static str, text: StyledText, range: Range<usize>,
	clicked: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> InteractiveText {
	let link = HighlightStyle {
		color: Some(rgb(0x1a_5fb4).into()),
		underline: Some(UnderlineStyle {
			thickness: px(1.),
			..UnderlineStyle::default()
		}),
		..HighlightStyle::default()
	};
	InteractiveText::new(id, text.with_highlights([(range.clone(), link)]))
		.on_click(vec![range], clicked)
}

impl Render for Paragraphs {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let line = if self.clicked.is_empty() {
			"Nothing clicked yet".into()
		} else {
			self.clicked.join(", ")
		};
		let clear = cx.listener(|paragraphs: &mut Self, _, _, cx| {
			paragraphs.clicked.clear();
			paragraphs.at_right = false;
			cx.notify();
		});
		let dot = ImageLayer::new(SQUARE, size(px(8.), px(8.)))
			.anchor(Anchor::TopRight)
			.offset(point(px(2.), px(-2.)));
		let square = InlineImage::new(SQUARE, size(px(24.), px(24.))).layer(dot);
		let wave = StyledText::new(WAVE)
			.with_inline_images([(0..6, square)])
			.selectable();
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.child(div().id("clicked").p_4().on_click(clear).child(line))
			.child(
				div()
					.id("page")
					.flex()
					.flex_col()
					.flex_1()
					.gap_4()
					.p_4()
					.overflow_y_scroll()
					.child(Self::card(cx))
					.child(div().flex_none().w(px(160.)).child(linked(
						"terms",
						StyledText::new(TERMS),
						9..TERMS.len(),
						Self::names("Terms", cx),
					)))
					.child(div().flex().flex_none().child(linked(
						"wave",
						wave,
						0..6,
						Self::names("Wave", cx),
					)))
					.child(div().flex().flex_none().child(linked(
						"hebrew",
						StyledText::new(HEBREW),
						0..10,
						Self::names("Hebrew link", cx),
					)))
					.child(
						div()
							.flex()
							.flex_none()
							.child(StyledText::new(QUOTE).selection(Self::shout(cx))),
					)
					.child(
						div()
							.id("sides")
							.flex_none()
							.when(self.at_right, Styled::text_right)
							.on_click(cx.listener(|paragraphs: &mut Self, _, _, cx| {
								paragraphs.at_right = !paragraphs.at_right;
								cx.notify();
							}))
							.child(Self::like(cx)),
					)
					.child(div().flex().flex_none().child(Self::shared(cx)))
					.child(div().flex().flex_none().line_clamp(1).child(cut()))
					.child(div().flex_none().h(px(1200.))),
			)
	}
}

/// Opens the app's window, with nothing clicked.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Paragraphs>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Paragraphs {
			clicked: Vec::new(),
			at_right: false,
		})
	})
}
