//! How the on-screen keyboard helps with what is typed in a text input.

use gpui_android_wire::KeyboardFlag;

/// How the on-screen keyboard helps with what is typed in a
/// [`text_input`](super::text_input), beside its [`InputType`](super::InputType), as Compose's
/// `KeyboardOptions` say. Each option is one that Android's keyboards may follow or not.
///
/// The default has the keyboard capitalize nothing, correct nothing, and offer and learn words as
/// it does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct KeyboardOptions {
	pub(crate) flags: u32,
	pub(crate) android_input_type_flags: u32,
	pub(crate) android_ime_flags: u32,
}

/// What a keyboard capitalizes as the user types.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Capitalization {
	/// Nothing.
	#[default]
	None,
	/// Each character.
	Characters,
	/// The first character of each word.
	Words,
	/// The first character of each sentence.
	Sentences,
}

impl KeyboardOptions {
	/// Lets a [`InputType::Number`](super::InputType::Number) input take a decimal point, if
	/// `decimal`.
	#[must_use]
	pub fn decimal(self, decimal: bool) -> Self {
		self.with(KeyboardFlag::DecimalNumbers, decimal)
	}

	/// Lets a [`InputType::Number`](super::InputType::Number) input take a sign, if `signed`.
	#[must_use]
	pub fn signed(self, signed: bool) -> Self {
		self.with(KeyboardFlag::SignedNumbers, signed)
	}

	/// What the keyboard capitalizes in a text.
	#[must_use]
	pub fn capitalization(self, capitalization: Capitalization) -> Self {
		let flag = match capitalization {
			Capitalization::None => None,
			Capitalization::Characters => Some(KeyboardFlag::CapitalizeCharacters),
			Capitalization::Words => Some(KeyboardFlag::CapitalizeWords),
			Capitalization::Sentences => Some(KeyboardFlag::CapitalizeSentences),
		};
		let cleared = self
			.with(KeyboardFlag::CapitalizeCharacters, false)
			.with(KeyboardFlag::CapitalizeWords, false)
			.with(KeyboardFlag::CapitalizeSentences, false);
		flag.map_or(cleared, |flag| cleared.with(flag, true))
	}

	/// Has the keyboard correct the words of a text that it finds misspelled, if `autocorrect`.
	#[must_use]
	pub fn autocorrect(self, autocorrect: bool) -> Self {
		self.with(KeyboardFlag::Autocorrect, autocorrect)
	}

	/// Lets the keyboard offer words that complete what is typed in a text, if `suggestions`,
	/// which it does unless this says otherwise.
	#[must_use]
	pub fn suggestions(self, suggestions: bool) -> Self {
		self.with(KeyboardFlag::NoSuggestions, !suggestions)
	}

	/// Shows a [`InputType::Password`](super::InputType::Password) input's text, if `visible`,
	/// still as a password that the keyboard offers no words for and learns nothing of. A text
	/// input with it is one that keyboards offer no words for, which some do in spite of
	/// [`suggestions`](Self::suggestions).
	#[must_use]
	pub fn visible_password(self, visible: bool) -> Self {
		self.with(KeyboardFlag::VisiblePassword, visible)
	}

	/// Lets the keyboard learn from what is typed, to offer it later, if `learning`, which it does
	/// unless this says otherwise. An app turns it off for an incognito mode.
	#[must_use]
	pub fn personalized_learning(self, learning: bool) -> Self {
		self.with(KeyboardFlag::NoPersonalizedLearning, !learning)
	}

	/// Adds `flags` of Android's `InputType`, such as `TYPE_TEXT_FLAG_CAP_WORDS`, to the input
	/// type of the input's view, for what these options do not say.
	#[must_use]
	pub fn android_input_type_flags(mut self, flags: u32) -> Self {
		self.android_input_type_flags = flags;
		self
	}

	/// Adds `flags` of Android's `EditorInfo.imeOptions`, such as `IME_FLAG_NO_FULLSCREEN`, to
	/// the action of the input's view, for what these options do not say.
	#[must_use]
	pub fn android_ime_flags(mut self, flags: u32) -> Self {
		self.android_ime_flags = flags;
		self
	}

	fn with(mut self, flag: KeyboardFlag, set: bool) -> Self {
		let bit = 1 << flag as u32;
		if set {
			self.flags |= bit;
		} else {
			self.flags &= !bit;
		}
		self
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn an_input_capitalizes_one_way_at_a_time() {
		let words = KeyboardOptions::default()
			.capitalization(Capitalization::Characters)
			.capitalization(Capitalization::Words);
		assert_eq!(words.flags, 1 << KeyboardFlag::CapitalizeWords as u32);
		assert_eq!(
			words.capitalization(Capitalization::None),
			KeyboardOptions::default()
		);
	}
}
