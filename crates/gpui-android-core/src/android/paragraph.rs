//! How the lines of a paragraph are read and broken.

use serde::{Deserialize, Serialize};

/// Which way a text's paragraphs are read, which decides the order of the parts of a line that are
/// in scripts of either direction, and the side that its lines start at.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextDirection {
	/// Each paragraph as its first letter that has a direction is, and one that has none, such as a
	/// number, as the [layout](super::LayoutDirection) is. It is for a text whose language the app
	/// does not know, such as what a user wrote.
	#[default]
	Content,
	/// From left to right, whatever the text starts with, such as an English sentence whose first
	/// word is a name in Arabic.
	LeftToRight,
	/// From right to left, whatever the text starts with.
	RightToLeft,
	/// As the [layout](super::LayoutDirection) is, whatever the text starts with. It is for a text
	/// in the language of the app.
	Layout,
}

/// Whether a line can end within a word.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Hyphens {
	/// Only in a word that is longer than a line, which has no hyphen then. A soft hyphen (U+00AD) in
	/// a word does nothing.
	#[default]
	None,
	/// At a soft hyphen (U+00AD) and between two syllables, after which the line has a hyphen. Android
	/// knows the syllables of the languages that it has a dictionary for, and takes every text to be in
	/// the language of the app. With [`LineBreak::Simple`] only a word that is longer than a line has a
	/// hyphen.
	Auto,
}

/// How the lines of a paragraph are chosen.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LineBreak {
	/// Each line has as many words as fit. It is the fastest, and what is typed at the end of a text
	/// never moves the lines before.
	#[default]
	Simple,
	/// The lines of the whole paragraph are chosen together, so that few of them are much shorter
	/// than the others. It is for paragraphs that are read, and takes longer.
	HighQuality,
	/// The lines are about as long as each other. It is for headings and other short texts, and takes
	/// longer.
	Balanced,
}
