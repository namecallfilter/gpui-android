//! The actions that a selectable text's selection menu has after Android's own.

use std::fmt::{self, Debug, Formatter};
use std::ops::Range;
use std::rc::Rc;

use super::text_input::byte_at;
use crate::listeners::{ElementListener, ListenerFn};
use crate::{App, SharedString, Window};

/// The actions that a selectable text's selection menu has after Android's own copy, share and
/// select all, which [`StyledTextExt::selection`](super::StyledTextExt::selection) gives a text.
///
/// # Examples
///
/// ```
/// use gpui::StyledText;
/// use gpui::android::{SelectionConfig, StyledTextExt};
///
/// let quote = StyledText::new("Mind the gap").selection(
/// 	SelectionConfig::new().action("Look up", |selected, _, _| {
/// 		println!("looking up {}", selected.text)
/// 	}),
/// );
/// ```
#[derive(Clone, Debug, Default)]
pub struct SelectionConfig {
	actions: Vec<SelectionAction>,
}

#[derive(Clone)]
struct SelectionAction {
	label: SharedString,
	listener: Rc<ListenerFn<SelectedText>>,
}

impl Debug for SelectionAction {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("SelectionAction")
			.field("label", &self.label)
			.finish_non_exhaustive()
	}
}

/// The part of a text that the user chose a selection action for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SelectedText {
	/// Where it is in the text, in bytes.
	pub range: Range<usize>,
	/// Its text, in which an inline image is the text of its range.
	pub text: SharedString,
}

/// The action of a text's selection menu that the user chose, by its index among the text's, and
/// the selection it was chosen for, in UTF-16 code units, as a host counts a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChosenAction {
	pub(crate) action: usize,
	pub(crate) selection: Range<u32>,
}

impl SelectionConfig {
	/// A selection menu with no actions but Android's own.
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// Adds an action labelled `label` after the actions before it, which calls `listener` with
	/// the selection when the user chooses it, and then ends the selection.
	///
	/// # Panics
	///
	/// Panics if `label` is empty or has a line break.
	#[must_use]
	pub fn action(
		mut self, label: impl Into<SharedString>,
		listener: impl Fn(&SelectedText, &mut Window, &mut App) + 'static,
	) -> Self {
		let label = label.into();
		assert!(
			!label.is_empty() && !label.contains(['\n', '\r']),
			"invalid selection action label {label:?}"
		);
		self.actions.push(SelectionAction {
			label,
			listener: Rc::new(listener),
		});
		self
	}

	/// The labels of the actions, one on each line.
	pub(crate) fn labels(&self) -> String {
		let labels: Vec<&str> = self
			.actions
			.iter()
			.map(|action| action.label.as_str())
			.collect();
		labels.join("\n")
	}

	/// The listener of a selectable `text` for the actions.
	pub(crate) fn listener(&self, text: SharedString) -> ElementListener<ChosenAction> {
		let listeners: Vec<_> = self
			.actions
			.iter()
			.map(|action| Rc::clone(&action.listener))
			.collect();
		ElementListener::new(move |chosen: &ChosenAction, window, cx| {
			let listener = listeners
				.get(chosen.action)
				.expect("a host reports only the actions that it was given the labels of");
			let range =
				byte_at(&text, chosen.selection.start)..byte_at(&text, chosen.selection.end);
			let selected = SelectedText {
				text: text[range.clone()].to_owned().into(),
				range,
			};
			listener(&selected, window, cx);
		})
	}
}
