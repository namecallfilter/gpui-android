use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::{AnyElement, App, Element, Entity, SharedString};

/// A text that the app changes from anywhere, which the elements made of it show without a render
/// of the views that show them: the batch after a change sets the text of their nodes and nothing
/// else. It suits a text that changes often, such as a playback position, a download's progress or
/// a count of unread messages.
///
/// The app makes one with [`new`](Self::new) and keeps it, and a view shows it by giving a clone of
/// it as a child, where it is a text that takes its style from the elements around it, as a string
/// does. One live text can be shown by any number of elements, in any of the app's windows, and
/// each holds a handle to it, so no element outlives the text it shows.
///
/// ```
/// use gpui::android::LiveText;
/// use gpui::prelude::*;
/// use gpui::{App, Window, div, px};
///
/// struct Player {
/// 	position: LiveText,
/// }
///
/// impl Player {
/// 	fn played(&self, seconds: u32, cx: &mut App) {
/// 		let position = format!("{}:{:02}", seconds / 60, seconds % 60);
/// 		// The player is not rendered again: only the text changes on the host.
/// 		self.position.set(position, cx);
/// 	}
/// }
///
/// impl Render for Player {
/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
/// 		div().text_size(px(12.)).child(self.position.clone())
/// 	}
/// }
/// ```
///
/// A live text can also carry an [accessibility label](Self::set_accessibility_label), which
/// screen readers speak in place of a compact text, such as "2.3 seconds behind" for `2.3s`. It
/// reaches the host with the text, and so with no render either.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LiveText {
	current: Entity<Current>,
}

#[derive(Debug)]
struct Current {
	shown: Shown,
	/// Counts the changes of what is shown, which a node compares with the count it was given it
	/// at. Only inequality is asked of it, so it wraps.
	revision: u32,
}

/// What the node of a live text shows: its text, and what accessibility services read in its
/// place, which is nothing if empty.
#[derive(Debug, Clone)]
pub(crate) struct Shown {
	pub(crate) text: SharedString,
	pub(crate) accessibility_label: SharedString,
}

/// What a text node keeps of the live text it shows: the text, and the revision of it that the
/// node's props have.
#[derive(Debug)]
pub(crate) struct TextBinding {
	text: LiveText,
	revision: u32,
}

impl LiveText {
	/// A live text that shows `text` until it is [set](Self::set) to another.
	pub fn new(text: impl Into<SharedString>, cx: &mut App) -> Self {
		use crate::AppContext as _;

		let current = Current {
			shown: Shown {
				text: text.into(),
				accessibility_label: SharedString::default(),
			},
			revision: 0,
		};
		Self {
			current: cx.new(|_| current),
		}
	}

	/// The text as it is now. A view that reads it while rendering is rendered again each time it
	/// changes, as one that reads an entity is. A view that only shows it is not.
	#[must_use]
	pub fn get(&self, cx: &App) -> SharedString {
		self.current.read(cx).shown.text.clone()
	}

	/// Changes the text to `text`, unless it is that already. The elements that show it have it on
	/// the host from the next batch, and the views that read it with [`get`](Self::get) are
	/// rendered again.
	pub fn set(&self, text: impl Into<SharedString>, cx: &mut App) {
		let text = text.into();
		if cx.read_untracked(&self.current).shown.text == text {
			return;
		}
		self.current.update(cx, |current, cx| {
			current.shown.text = text;
			current.revision = current.revision.wrapping_add(1);
			cx.notify();
		});
	}

	/// Changes what accessibility services read in place of the text to `label`, unless it is
	/// that already. An empty label is none, and services then read the text, as they do until a
	/// label is set. The label stays as the text changes, so one that describes the text is set
	/// again with it: the two, set in the same update, reach the host in one change. No view is
	/// rendered again for it.
	///
	/// The label is that of the text's own node. A [label](crate::android::Accessibility::label)
	/// on an element around the text is read in place of all the text in that element, this
	/// label too.
	pub fn set_accessibility_label(&self, label: impl Into<SharedString>, cx: &mut App) {
		let label = label.into();
		if cx.read_untracked(&self.current).shown.accessibility_label == label {
			return;
		}
		self.current.update(cx, |current, _| {
			current.shown.accessibility_label = label;
			current.revision = current.revision.wrapping_add(1);
		});
	}
}

impl Sealed for LiveText {}

impl Element for LiveText {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::LiveText(self)))
	}
}

impl TextBinding {
	/// Binds a node to `text`, and returns what the node shows now.
	pub(crate) fn new(text: LiveText, cx: &App) -> (Self, Shown) {
		let current = cx.read_untracked(&text.current);
		let shown = current.shown.clone();
		let revision = current.revision;
		(Self { text, revision }, shown)
	}

	/// Whether the text changed since the node was given it.
	pub(crate) fn is_outdated(&self, cx: &App) -> bool {
		cx.read_untracked(&self.text.current).revision != self.revision
	}

	/// What the node is to show now, if it changed since the node was given it, which the node is
	/// then taken to have.
	pub(crate) fn take_change(&mut self, cx: &App) -> Option<Shown> {
		let current = cx.read_untracked(&self.text.current);
		if current.revision == self.revision {
			return None;
		}
		self.revision = current.revision;
		Some(current.shown.clone())
	}
}
