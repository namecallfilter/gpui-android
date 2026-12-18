//! A text the user edits. GPUI has no such element, because desktop apps paint their own: here the
//! host's own editor shows it.

use std::ops::Range;

use gpui_android_wire::{BatchSeq, BatchWriter, NodeId, TextRange};
pub use gpui_android_wire::{ImeAction, InputType};

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement, index};
use crate::{
	AnyElement, App, Context, Element, Entity, EventEmitter, FocusHandle, HighlightStyle, Hsla,
	InteractiveElement, Interactivity, SharedString, StyleRefinement, Styled,
};

/// The text of a [`text_input`] and what is selected of it, which the user and the app both
/// change.
///
/// The host counts the user's edits of the text, and tells the app of each with the text it
/// leaves and that count, the text's revision. A text or a selection the app sets is based on the
/// revision it last heard of, and the host keeps what the user has typed since instead, so that
/// clearing the input after a submit cannot erase what the user typed in the meantime, and moving
/// the cursor cannot break into what the keyboard is composing. A text that the app
/// [replaces](Self::replace_text) replaces what the user has typed all the same. The host counts
/// the edits of each input apart, so a state is the text of one input at a time.
///
/// The app hears of the text and the selection when the host has them, so a view that shows them
/// is rendered again once the user has typed or moved the cursor. A view whose render reads the
/// state is rendered again when it changes.
#[derive(Debug)]
pub struct TextInputState {
	text: SharedString,
	/// What is selected of `text`, in UTF-16 code units as a host counts it: the cursor where it
	/// is empty.
	selection: TextRange,
	/// The revision of the host's text that `text` is, or that the app's own `text` replaces.
	revision: u32,
	/// How many times the app has set the text or the selection.
	sets: u64,
	/// What `sets` was once the app last [replaced](Self::replace_text) the text, or 0.
	forced_at: u64,
	focus_handle: FocusHandle,
}

/// What a [`TextInputState`] emits.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextInputEvent {
	/// The user changed the text.
	Changed,
	/// The user submitted `text`, which the input had then: with the action key of the on-screen
	/// keyboard, or with the Enter key in an input of one line. The app does not hear of a
	/// submit of a text it had already set or replaced by then.
	Submit { text: SharedString },
}

impl EventEmitter<TextInputEvent> for TextInputState {}

impl TextInputState {
	/// A state with no text, as `cx.new(TextInputState::new)` makes it.
	pub fn new(cx: &mut Context<Self>) -> Self {
		Self {
			text: SharedString::default(),
			selection: TextRange { start: 0, end: 0 },
			revision: 0,
			sets: 0,
			forced_at: 0,
			focus_handle: cx.focus_handle(),
		}
	}

	/// The text, as the host last said it is or the app set it since.
	#[must_use]
	pub fn text(&self) -> &SharedString {
		&self.text
	}

	/// What is selected of the text, as a range of its bytes: the cursor where it is empty. It is
	/// what the host last said, or what the app set since.
	#[must_use]
	pub fn selection(&self) -> Range<usize> {
		byte_at(&self.text, self.selection.start)..byte_at(&self.text, self.selection.end)
	}

	/// Sets the text, unless the user has typed in the input since the app last heard of its
	/// text: the input keeps what the user typed, and the state has it again once the host says
	/// so. The text is the state's at once, and the input's at the end of the turn. A text that is
	/// the state's already is not set again.
	///
	/// It puts the cursor at the end of the text, and the input ends what the keyboard is
	/// composing if the text is not what it has.
	#[track_caller]
	pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
		let text = text.into();
		if text != self.text {
			self.set(text, cx);
		}
	}

	/// Selects `selection`, a range of the bytes of the text, or puts the cursor at its start if
	/// it is empty, unless the user has typed in the input since the app last heard of its text,
	/// as [`set_text`](Self::set_text) does. The selection is the state's at once, and the
	/// input's at the end of the turn, after a text that the app set in the same turn. A text
	/// other than the state's that the app sets after it puts the cursor at that text's end.
	///
	/// # Panics
	///
	/// Panics if `selection` starts after it ends, ends past the text, or starts or ends between
	/// the bytes of a character.
	#[track_caller]
	pub fn set_selection(&mut self, selection: Range<usize>, cx: &mut Context<Self>) {
		let units = |byte: usize| {
			let before = self.text.get(..byte).unwrap_or_else(|| {
				panic!(
					"selection {selection:?} ends past {:?} or inside a character",
					self.text
				)
			});
			utf16_len(before)
		};
		assert!(
			selection.start <= selection.end,
			"selection {selection:?} starts after it ends"
		);
		self.selection = TextRange {
			start: units(selection.start),
			end: units(selection.end),
		};
		self.sets += 1;
		cx.notify();
	}

	/// Sets the text as [`set_text`](Self::set_text) does, but whatever the user has typed in the
	/// input, and even if it is the state's already, whose selection the input then has. The app
	/// does not hear of what the user typed before the input has this text.
	#[track_caller]
	pub fn replace_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
		self.set(text.into(), cx);
		self.forced_at = self.sets;
	}

	/// Makes `text` the state's, for the input to have at the end of the turn, with the cursor at
	/// its end if it is not the state's already.
	#[track_caller]
	fn set(&mut self, text: SharedString, cx: &mut Context<Self>) {
		if text != self.text {
			let end = utf16_len(&text);
			self.selection = TextRange { start: end, end };
		}
		self.text = text;
		self.sets += 1;
		cx.notify();
	}

	/// The handle that the input of this state tracks, unless its element is given another.
	#[must_use]
	pub fn focus_handle(&self) -> &FocusHandle {
		&self.focus_handle
	}
}

/// A text the user edits, in the host's own editor.
///
/// Its text, its selection and its revisions are its [`TextInputState`]'s. It is one line long
/// unless it is [`multi_line`](Self::multi_line), and as wide as its text or its hint unless its
/// style gives it a width. Its text is in its inherited text style, inside its padding, and it
/// draws no background of its own. It tracks the state's focus handle unless it is given another,
/// and the on-screen keyboard shows when the app focuses it.
#[derive(Debug)]
pub struct TextInput {
	pub(crate) interactivity: Interactivity,
	pub(crate) state: Entity<TextInputState>,
	pub(crate) hint: SharedString,
	pub(crate) hint_color: Option<Hsla>,
	pub(crate) multi_line: bool,
	pub(crate) max_lines: Option<usize>,
	pub(crate) input_type: InputType,
	pub(crate) ime_action: ImeAction,
	pub(crate) cursor_color: Option<Hsla>,
	pub(crate) selection_color: Option<Hsla>,
	pub(crate) read_only: bool,
	pub(crate) disabled: bool,
	pub(crate) autofill_hints: SharedString,
	pub(crate) highlights: Vec<(Range<usize>, HighlightStyle)>,
	pub(crate) mask: SharedString,
}

/// A text input that shows the text of `state`.
#[must_use]
pub fn text_input(state: &Entity<TextInputState>) -> TextInput {
	TextInput {
		interactivity: Interactivity::default(),
		state: state.clone(),
		hint: SharedString::default(),
		hint_color: None,
		multi_line: false,
		max_lines: None,
		input_type: InputType::Text,
		ime_action: ImeAction::Done,
		cursor_color: None,
		selection_color: None,
		read_only: false,
		disabled: false,
		autofill_hints: SharedString::default(),
		highlights: Vec::new(),
		mask: SharedString::default(),
	}
}

impl TextInput {
	/// What the input shows while it has no text.
	#[must_use]
	pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
		self.hint = hint.into();
		self
	}

	/// The color of the input's hint, which is its text color at 70% of that color's opacity
	/// unless this says otherwise.
	#[must_use]
	pub fn hint_color(mut self, color: impl Into<Hsla>) -> Self {
		self.hint_color = Some(color.into());
		self
	}

	/// Gives the input as many lines as its text needs, up to its
	/// [`max_lines`](Self::max_lines), each started by the Enter key, which then submits nothing.
	/// The input grows and shrinks with its text as the user types, in the frame that shows the
	/// edit. On Android an input of a number or a phone number has one line.
	#[must_use]
	pub fn multi_line(mut self) -> Self {
		self.multi_line = true;
		self
	}

	/// The most lines that a [`multi_line`](Self::multi_line) input grows to, past which it
	/// scrolls its text to keep the cursor in sight. With none, which is the default, it grows
	/// with all of its text. It is the input's own: the line clamp of its text style is not.
	///
	/// # Panics
	///
	/// Panics if `lines` is 0.
	#[must_use]
	pub fn max_lines(mut self, lines: usize) -> Self {
		assert!(lines > 0, "a text input shows at least one line");
		self.max_lines = Some(lines);
		self
	}

	/// What is typed in the input, which is [`InputType::Text`] unless this says otherwise.
	#[must_use]
	pub fn input_type(mut self, input_type: InputType) -> Self {
		self.input_type = input_type;
		self
	}

	/// The action key of the on-screen keyboard for an input of one line, which is
	/// [`ImeAction::Done`] unless this says otherwise.
	#[must_use]
	pub fn ime_action(mut self, action: ImeAction) -> Self {
		self.ime_action = action;
		self
	}

	/// The color of the input's cursor and of the handles that select its text, which are its text
	/// color unless this says otherwise.
	#[must_use]
	pub fn cursor_color(mut self, color: impl Into<Hsla>) -> Self {
		self.cursor_color = Some(color.into());
		self
	}

	/// The color behind the text that is selected in the input, which is its text color at 40% of
	/// that color's opacity unless this says otherwise.
	#[must_use]
	pub fn selection_color(mut self, color: impl Into<Hsla>) -> Self {
		self.selection_color = Some(color.into());
		self
	}

	/// Lets the user select and copy the input's text but not change it, if `read_only`. The app
	/// can still set the text, and the on-screen keyboard does not show for the input.
	#[must_use]
	pub fn read_only(mut self, read_only: bool) -> Self {
		self.read_only = read_only;
		self
	}

	/// Keeps the input from taking a touch, focus or an edit, if `disabled`. Its looks are the
	/// app's to change.
	#[must_use]
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// What Android's autofill services may fill the input with, each of `hints` a value that
	/// fits it, such as an email address for a username. With no hints, which is the default, the
	/// services make out what the input is for themselves.
	#[must_use]
	pub fn autofill_hints(mut self, hints: impl IntoIterator<Item = AutofillHint>) -> Self {
		let mut names = String::new();
		for hint in hints {
			if !names.is_empty() {
				names.push(' ');
			}
			names.push_str(hint.android_name());
		}
		self.autofill_hints = names.into();
		self
	}

	/// Draws each of `highlights` over the range of bytes of the state's text that it comes with,
	/// in the input's text style with what the highlight changes of it, as
	/// [`StyledText::with_highlights`](crate::StyledText::with_highlights) does. The ranges are in
	/// the order they are in the text, and no two of them overlap.
	///
	/// The highlights are of the text the app renders the input with. The host moves them with
	/// what the user types until the app renders the input again, and a character typed at the
	/// edge of one is not in it.
	///
	/// # Panics
	///
	/// The input panics as it is shown if a range starts before the one before it ends, ends past
	/// the state's text, or starts or ends between the bytes of a character.
	#[must_use]
	pub fn highlights(
		mut self, highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
	) -> Self {
		self.highlights = highlights.into_iter().collect();
		self
	}

	/// Formats the text to `mask` as the user types. Each `#` of the mask is a place for a digit,
	/// each `A` one for a letter and each `*` one for either, and each other character is the
	/// mask's own, which the input shows up to the last place that is filled. A character that
	/// fits no place left is dropped, and the cursor stays after the character that the user typed
	/// before it. While the on-screen keyboard composes a word, the input waits for it to finish.
	///
	/// A text that the app sets is formatted too. The app hears of the formatted text, with the
	/// mask's own characters in it, as of an edit of the user's. An empty mask, which is the
	/// default, formats nothing.
	#[must_use]
	pub fn mask(mut self, mask: impl Into<SharedString>) -> Self {
		self.mask = mask.into();
		self
	}
}

/// A kind of value that an autofill service fills a [`text_input`] with, from what it keeps for
/// the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AutofillHint {
	/// The username of an account that the user signs in to.
	Username,
	/// The password of an account that the user signs in to.
	Password,
	/// The username of an account that the user makes.
	NewUsername,
	/// The password of an account that the user makes, or the new password of one.
	NewPassword,
	EmailAddress,
	/// A phone number, with its country code if it has one.
	PhoneNumber,
	/// A person's full name.
	PersonName,
	PostalAddress,
	PostalCode,
	CreditCardNumber,
	CreditCardSecurityCode,
	CreditCardExpirationDate,
	/// A code that the user is sent in an SMS to sign in with.
	SmsOtpCode,
}

impl AutofillHint {
	fn android_name(self) -> &'static str {
		match self {
			Self::Username => "username",
			Self::Password => "password",
			Self::NewUsername => "newUsername",
			Self::NewPassword => "newPassword",
			Self::EmailAddress => "emailAddress",
			Self::PhoneNumber => "phoneNumber",
			Self::PersonName => "personName",
			Self::PostalAddress => "postalAddress",
			Self::PostalCode => "postalCode",
			Self::CreditCardNumber => "creditCardNumber",
			Self::CreditCardSecurityCode => "creditCardSecurityCode",
			Self::CreditCardExpirationDate => "creditCardExpirationDate",
			Self::SmsOtpCode => "smsOTPCode",
		}
	}
}

impl Styled for TextInput {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.interactivity.base_style
	}
}

impl InteractiveElement for TextInput {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for TextInput {}

impl Element for TextInput {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::TextInput(Box::new(self))))
	}
}

/// What a host tells of the text of a text input, when `seq` was the last batch it had applied.
#[derive(Debug)]
pub(crate) struct TextReport {
	pub(crate) seq: BatchSeq,
	/// The revision of the text that the report tells of.
	pub(crate) revision: u32,
	pub(crate) change: TextChange,
}

/// What the user did to the text of a text input.
#[derive(Debug)]
pub(crate) enum TextChange {
	/// Edited it to `text`, leaving `selection` selected.
	Edited { text: String, selection: TextRange },
	/// Selected this part of it, which they did not change.
	Selected(TextRange),
	/// Submitted it, which is this.
	Submitted(String),
}

/// What the tree keeps of a node that is a text input.
#[derive(Debug)]
pub(crate) struct InputNode {
	state: Entity<TextInputState>,
	/// The state's `sets` as of the last text the node was given, or of the last edit of the
	/// user's that the state took in place of a text it had yet to give.
	given: u64,
	/// The batch that gave the node its last text, and the revision that text was based on.
	set_in: BatchSeq,
	base: u32,
	/// The batch that gave the node the last text that replaced whatever the user had typed.
	forced_in: BatchSeq,
}

impl InputNode {
	/// Gives `node`, the record of the text input `id` that shows `state`, the text that `writer`
	/// gives the node. A node that showed no state or another one is given the state's text and
	/// selection whatever it has, and one that showed this state them if the app set them since.
	pub(crate) fn reconcile(
		node: &mut Option<Self>, id: NodeId, state: &Entity<TextInputState>,
		writer: &mut BatchWriter, cx: &App,
	) {
		let shown = state.read(cx);
		match node {
			Some(node) if node.state == *state => {
				if node.given != shown.sets {
					let forced = shown.forced_at > node.given;
					node.give(id, shown, forced, writer);
				}
			}
			_ => {
				let new = node.insert(Self {
					state: state.clone(),
					given: 0,
					set_in: BatchSeq(0),
					base: 0,
					forced_in: BatchSeq(0),
				});
				new.give(
					id, shown, // forced=
					true, writer,
				);
			}
		}
	}

	/// Gives the node `id`, a new node on a host that has none of the tree, the state's text and
	/// selection.
	pub(crate) fn snapshot(&mut self, id: NodeId, writer: &mut BatchWriter, cx: &App) {
		self.give(
			id,
			self.state.read(cx),
			// forced=
			true,
			writer,
		);
	}

	/// Gives the node `id` the state's text and selection, whatever the user has typed if
	/// `forced`.
	fn give(&mut self, id: NodeId, state: &TextInputState, forced: bool, writer: &mut BatchWriter) {
		let seq = writer.header().seq;
		writer.set_text(id, state.revision, forced, &state.text, state.selection);
		self.given = state.sets;
		self.set_in = seq;
		self.base = state.revision;
		if forced {
			self.forced_in = seq;
		}
	}

	/// Records what the host told of the node's text, unless it tells of a text that the app
	/// set or replaced since: the text the host had then, before it had the app's, or one the app
	/// had heard of when it set its own. A selection is recorded only with the text it is of.
	pub(crate) fn reported(&mut self, report: TextReport, cx: &mut App) {
		self.state.update(cx, |state, cx| {
			let unsent = state.sets != self.given;
			let replaced = state.forced_at > self.given
				|| report.seq < self.forced_in
				|| unsent && report.revision <= state.revision
				|| report.seq < self.set_in && report.revision <= self.base;
			if replaced {
				return;
			}
			match report.change {
				TextChange::Edited { text, selection } => {
					state.text = text.into();
					state.selection = selection;
					state.revision = report.revision;
					// The host would keep this edit over a text the app set before it heard of it.
					self.given = state.sets;
					cx.emit(TextInputEvent::Changed);
					cx.notify();
				}
				TextChange::Selected(selection) => {
					if report.revision == state.revision {
						state.selection = selection;
						cx.notify();
					}
				}
				TextChange::Submitted(text) => {
					cx.emit(TextInputEvent::Submit { text: text.into() });
				}
			}
		});
	}
}

/// How long `text` is in UTF-16 code units, as a host counts a text.
pub(super) fn utf16_len(text: &str) -> u32 {
	u32::try_from(text.encode_utf16().count()).expect("a text on the wire is shorter than 4 GiB")
}

/// The byte of `text` that is `units` UTF-16 code units into it: the end of the text if it is
/// shorter, and the start of the character that the units end inside if they do.
fn byte_at(text: &str, units: u32) -> usize {
	let units = index(units);
	let mut counted = 0;
	text.char_indices()
		.find(|&(_, char)| {
			counted += char.len_utf16();
			counted > units
		})
		.map_or(text.len(), |(byte, _)| byte)
}
