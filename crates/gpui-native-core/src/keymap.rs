// Adapted from gpui 0.2.2, `src/keymap.rs`.

mod binding;
mod context;

pub use binding::KeyBinding;
pub use context::{ContextEntry, KeyBindingContextPredicate, KeyContext};
use gpui_util::collections::FxHashSet;
use smallvec::SmallVec;

use crate::{AsKeystroke, Keystroke, Unbind, is_no_action, is_unbind};

/// A collection of key bindings for the user's application.
#[derive(Debug, Default)]
pub(crate) struct Keymap {
	bindings: Vec<KeyBinding>,
}

fn binding_is_unbound(disabled_binding: &KeyBinding, binding: &KeyBinding) -> bool {
	disabled_binding.keystrokes() == binding.keystrokes()
		&& disabled_binding
			.action()
			.as_any()
			.downcast_ref::<Unbind>()
			.is_some_and(|unbind| unbind.0.as_ref() == binding.action().name())
}

impl Keymap {
	/// Add more bindings to the keymap.
	pub(crate) fn add_bindings(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
		self.bindings.extend(bindings);
	}

	/// Reset this keymap to its initial state.
	pub(crate) fn clear(&mut self) {
		self.bindings.clear();
	}

	/// Every keystroke that is part of a binding, whatever its context.
	pub(crate) fn keystrokes(&self) -> impl Iterator<Item = &Keystroke> {
		self.bindings.iter().flat_map(KeyBinding::keystrokes)
	}

	/// Returns a list of bindings that match the given input, and a boolean indicating whether or
	/// not more bindings might match if the input was longer. Bindings are returned in precedence
	/// order (higher precedence first, reverse of the order they were added to the keymap).
	///
	/// Precedence is defined by the depth in the tree (matches on the Editor take precedence over
	/// matches on the Pane, then the Workspace, etc.). Bindings with no context are treated as the
	/// same as the deepest context.
	///
	/// In the case of multiple bindings at the same depth, the ones added to the keymap later take
	/// precedence. User bindings are added after built-in bindings so that they take precedence.
	///
	/// If a binding is disabled with [`NoAction`](crate::NoAction) or [`Unbind`] it will not be
	/// returned. Disabled bindings are evaluated with the same precedence rules so you can disable a rule in
	/// a given context only.
	pub(crate) fn bindings_for_input(
		&self, input: &[impl AsKeystroke], context_stack: &[KeyContext],
	) -> (SmallVec<[KeyBinding; 1]>, bool) {
		let mut matched_bindings = SmallVec::<[(usize, usize, &KeyBinding); 1]>::new();
		let mut pending_bindings = SmallVec::<[(usize, &KeyBinding); 1]>::new();

		for (ix, binding) in self.bindings.iter().enumerate().rev() {
			let Some(depth) = binding.enabled_depth(context_stack) else {
				continue;
			};
			let Some(pending) = binding.match_keystrokes(input) else {
				continue;
			};

			if pending {
				pending_bindings.push((ix, binding));
			} else {
				matched_bindings.push((depth, ix, binding));
			}
		}

		matched_bindings.sort_by(|(depth_a, ix_a, _), (depth_b, ix_b, _)| {
			depth_b.cmp(depth_a).then(ix_b.cmp(ix_a))
		});

		let mut bindings: SmallVec<[_; 1]> = SmallVec::new();
		let mut first_binding_index = None;
		let mut unbound_bindings: Vec<&KeyBinding> = Vec::new();

		for (_, ix, binding) in matched_bindings {
			if is_no_action(binding.action()) {
				break;
			}
			if is_unbind(binding.action()) {
				unbound_bindings.push(binding);
				continue;
			}
			if unbound_bindings
				.iter()
				.any(|disabled_binding| binding_is_unbound(disabled_binding, binding))
			{
				continue;
			}
			bindings.push(binding.clone());
			first_binding_index.get_or_insert(ix);
		}

		let mut pending = FxHashSet::default();
		for (ix, binding) in pending_bindings.into_iter().rev() {
			if let Some(binding_ix) = first_binding_index
				&& binding_ix > ix
			{
				continue;
			}
			if is_no_action(binding.action()) || is_unbind(binding.action()) {
				pending.remove(binding.keystrokes());
				continue;
			}
			pending.insert(binding.keystrokes());
		}

		(bindings, !pending.is_empty())
	}
}
