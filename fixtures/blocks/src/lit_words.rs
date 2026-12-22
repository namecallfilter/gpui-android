use std::ops::Range;

use gpui::android::{
	AccessibleElement, PointerAction, PointerEvent, PointerEventElement, PointerOptions,
};
use gpui::prelude::*;
use gpui::{HighlightStyle, StyledText, TextLayout, Window, div, rgb};

use crate::GREEN;

const WORDS: &str = "The early bird catches the worm";

/// A text whose word under a finger lights up, and is named below it, as the finger moves over them.
#[derive(Debug, Default)]
pub struct LitWords {
	lit: Range<usize>,
}

impl LitWords {
	fn touched(&mut self, layout: &TextLayout, event: &PointerEvent, cx: &mut Context<Self>) {
		let finger = match event.action {
			PointerAction::Down | PointerAction::Move => event.pointers.first(),
			_ => None,
		};
		let under = finger.and_then(|finger| layout.index_for_position(finger.position).ok());
		let lit = under.map_or(0..0, word_at);
		if self.lit != lit {
			self.lit = lit;
			cx.notify();
		}
	}
}

/// The word that the byte `at` is in, or the one before a space.
fn word_at(at: usize) -> Range<usize> {
	let start = WORDS[..at].rfind(' ').map_or(0, |space| space + 1);
	let end = WORDS[at..]
		.find(' ')
		.map_or(WORDS.len(), |after| at + after);
	start..end
}

impl Render for LitWords {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let lit = HighlightStyle {
			background_color: Some(rgb(GREEN).into()),
			..HighlightStyle::default()
		};
		let words = StyledText::new(WORDS).with_highlights([(self.lit.clone(), lit)]);
		let layout = words.layout().clone();
		let touched = cx.listener(move |words: &mut Self, event: &PointerEvent, _, cx| {
			words.touched(&layout, event, cx);
		});
		let caption = match &WORDS[self.lit.clone()] {
			"" => "Touch a word".to_owned(),
			word => format!("Touched: {word}"),
		};
		div()
			.test_tag("words")
			.on_pointer_event(PointerOptions::default(), touched)
			.child(words)
			.child(caption)
	}
}
