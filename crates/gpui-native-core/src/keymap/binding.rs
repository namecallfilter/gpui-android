// Adapted from gpui 0.2.2, `src/keymap/binding.rs`.

use std::fmt::{self, Debug, Formatter};
use std::rc::Rc;

use smallvec::SmallVec;

use crate::{
	Action, App, AsKeystroke, InvalidKeystrokeError, KeyBindingContextPredicate, KeyContext,
	Keystroke, SharedString,
};

/// A keybinding and its associated metadata, from the keymap.
pub struct KeyBinding {
	action: Box<dyn Action>,
	keystrokes: SmallVec<[Keystroke; 2]>,
	context_predicate: Option<Rc<KeyBindingContextPredicate>>,
	/// The json input string used when building the keybinding, if any.
	action_input: Option<SharedString>,
}

impl Clone for KeyBinding {
	fn clone(&self) -> Self {
		KeyBinding {
			action: self.action.boxed_clone(),
			keystrokes: self.keystrokes.clone(),
			context_predicate: self.context_predicate.clone(),
			action_input: self.action_input.clone(),
		}
	}
}

impl KeyBinding {
	/// Constructs a static keybinding with explicit modifiers. Use [`Self::load`] for dynamic input
	/// or to resolve `secondary-` using the host OS.
	///
	/// `keystrokes` are separated by spaces, each as [`Keystroke::parse`] reads it, and are pressed
	/// one after the other. `context` is what the [key contexts](KeyContext) around the focused
	/// element have to be, as [`KeyBindingContextPredicate::parse`] reads it.
	///
	/// # Panics
	///
	/// Panics if `keystrokes` or `context` does not parse.
	#[must_use]
	pub fn new<A: Action>(keystrokes: &'static str, action: A, context: Option<&str>) -> Self {
		let context_predicate = context.map(|context| {
			let predicate = KeyBindingContextPredicate::parse(context);
			Rc::new(predicate.unwrap_or_else(|error| panic!("the context {context:?}: {error}")))
		});
		let keystrokes = keystrokes
			.split_whitespace()
			.map(|source| Keystroke::parse(source).unwrap_or_else(|error| panic!("{error}")))
			.collect();
		Self {
			action: Box::new(action),
			keystrokes,
			context_predicate,
			action_input: None,
		}
	}

	/// Load a keybinding from the given raw data.
	///
	/// `use_key_equivalents` changes nothing: it is for the keyboard layouts of macOS.
	///
	/// # Errors
	///
	/// Returns an error if `keystrokes` does not parse.
	pub fn load(
		keystrokes: &str, action: Box<dyn Action>,
		context_predicate: Option<Rc<KeyBindingContextPredicate>>, _use_key_equivalents: bool,
		action_input: Option<SharedString>, cx: &App,
	) -> Result<Self, InvalidKeystrokeError> {
		let os = cx.platform_info().os;
		let keystrokes = keystrokes
			.split_whitespace()
			.map(|source| Keystroke::parse_with_os(source, os))
			.collect::<Result<_, _>>()?;
		Ok(Self {
			action,
			keystrokes,
			context_predicate,
			action_input,
		})
	}

	/// Check if the given keystrokes match this binding. Returns whether the binding has more
	/// keystrokes after them if they do.
	#[must_use]
	pub fn match_keystrokes(&self, typed: &[impl AsKeystroke]) -> Option<bool> {
		if self.keystrokes.len() < typed.len() {
			return None;
		}

		for (target, typed) in self.keystrokes.iter().zip(typed.iter()) {
			if !typed.as_keystroke().should_match(target) {
				return None;
			}
		}

		Some(self.keystrokes.len() > typed.len())
	}

	/// Get the keystrokes associated with this binding.
	#[must_use]
	pub fn keystrokes(&self) -> &[Keystroke] {
		self.keystrokes.as_slice()
	}

	/// Get the action associated with this binding.
	#[must_use]
	pub fn action(&self) -> &dyn Action {
		self.action.as_ref()
	}

	/// Get the predicate used to match this binding.
	#[must_use]
	pub fn predicate(&self) -> Option<Rc<KeyBindingContextPredicate>> {
		self.context_predicate.clone()
	}

	/// Get the action input associated with the action for this binding.
	#[must_use]
	pub fn action_input(&self) -> Option<SharedString> {
		self.action_input.clone()
	}

	/// Check if the binding is enabled, given a certain key context.
	/// Returns the deepest depth at which the binding matches, or None if it doesn't match.
	pub(super) fn enabled_depth(&self, contexts: &[KeyContext]) -> Option<usize> {
		if let Some(predicate) = &self.context_predicate {
			predicate.depth_of(contexts)
		} else {
			Some(contexts.len())
		}
	}
}

impl Debug for KeyBinding {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("KeyBinding")
			.field("keystrokes", &self.keystrokes)
			.field("context_predicate", &self.context_predicate)
			.field("action", &self.action.name())
			.finish_non_exhaustive()
	}
}
