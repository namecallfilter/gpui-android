// Adapted from gpui 0.3.0, `src/key_dispatch.rs` and `src/window.rs`: how the keys typed are matched
// with the bindings, and in which order an action and a key reach their listeners. What the host is
// told of a key is written for this engine.

use std::any::{Any, TypeId};
use std::fmt::{self, Debug, Formatter};
use std::mem;
use std::rc::Rc;
use std::time::Duration;

use gpui_android_wire::NodeId;
use gpui_util::collections::FxHashMap;
use smallvec::SmallVec;

use crate::android::{KeyClaims, KeyId};
use crate::app::{WindowId, dispatch};
use crate::keymap::Keymap;
use crate::listeners::{ElementListener, KeyListeners};
use crate::window::Presentation;
use crate::{
	Action, App, AsKeystroke, KeyBinding, KeyContext, KeyDownEvent, KeyUpEvent, Keystroke, Task,
	WeakFocusHandle,
};

/// How long the first keys of a binding wait for the rest of it.
const PENDING: Duration = Duration::from_secs(1);

type ActionListener = dyn Fn(&dyn Any, &mut App);

/// The key bindings of an app, and the keys that the host has offered it.
#[derive(Default)]
pub(crate) struct KeyDispatch {
	keymap: Keymap,
	/// The app's own listeners of each type of action, in the order they were added.
	action_listeners: FxHashMap<TypeId, Vec<Rc<ActionListener>>>,
	/// Whether an element listens to keys in each window that has been rendered, as it last was.
	listens: FxHashMap<WindowId, bool>,
	/// Whether the keys that the app could use have changed since the host was told of them.
	claims_changed: bool,
	pending: Option<PendingKeys>,
	/// What became of the keys the host offered, which it is yet to be told.
	answers: Vec<(KeyId, bool)>,
}

/// The keys that went down so far of a binding that has more.
struct PendingKeys {
	keys: Vec<OfferedKey>,
	window: WindowId,
	focus: Option<WeakFocusHandle>,
	_timer: Task<()>,
}

/// A key that went down, which the host keeps from Android until the app answers.
pub(crate) struct OfferedKey {
	pub(crate) id: KeyId,
	pub(crate) event: KeyDownEvent,
}

impl AsKeystroke for OfferedKey {
	fn as_keystroke(&self) -> &Keystroke {
		&self.event.keystroke
	}
}

impl KeyDispatch {
	pub(crate) fn bind(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
		self.keymap.add_bindings(bindings);
		self.claims_changed = true;
	}

	pub(crate) fn clear_bindings(&mut self) {
		self.keymap.clear();
		self.claims_changed = true;
	}

	pub(crate) fn on_action<A: Action>(&mut self, listener: impl Fn(&A, &mut App) + 'static) {
		let listener = move |action: &dyn Any, cx: &mut App| {
			let action = action
				.downcast_ref()
				.expect("a listener is kept by the type of its action");
			listener(action, cx);
		};
		self.action_listeners
			.entry(TypeId::of::<A>())
			.or_default()
			.push(Rc::new(listener));
	}

	/// Records whether an element of `window`, which was just rendered, listens to keys.
	pub(crate) fn rendered(&mut self, window: WindowId, listens: bool) {
		self.claims_changed |= self.listens.insert(window, listens) != Some(listens);
	}

	/// Records that the app removed `window`: none of its elements listens to keys, and the keys
	/// that went down in it of a binding that has more wait no longer.
	pub(crate) fn removed(&mut self, window: WindowId) {
		self.rendered(window, false);
		if let Some(pending) = self.pending.take_if(|pending| pending.window == window) {
			self.used(pending.keys);
		}
	}

	/// The keys that the app could use, if they have changed since this last returned them. An app
	/// that has rendered no window could use none.
	pub(crate) fn take_changed_claims(&mut self) -> Option<KeyClaims> {
		if self.listens.is_empty() {
			return None;
		}
		mem::take(&mut self.claims_changed).then(|| {
			if self.listens.values().any(|listens| *listens) {
				KeyClaims::All
			} else {
				KeyClaims::Only(self.keymap.keystrokes().cloned().collect())
			}
		})
	}

	/// What became of each key since this last returned them: whether the app used it.
	pub(crate) fn take_answers(&mut self) -> Vec<(KeyId, bool)> {
		mem::take(&mut self.answers)
	}

	pub(crate) fn unused(&mut self, key: KeyId) {
		self.answers.push((key, false));
	}

	fn used(&mut self, keys: impl IntoIterator<Item = OfferedKey>) {
		self.answers
			.extend(keys.into_iter().map(|key| (key.id, true)));
	}
}

impl Debug for KeyDispatch {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("KeyDispatch")
			.field("keymap", &self.keymap)
			.field("listens", &self.listens)
			.finish_non_exhaustive()
	}
}

/// Runs the bindings that `key` is the last key of, or else the key listeners of the element that
/// has focus and those around it. While a binding has more keys than went down so far, they wait
/// for the next one, or for [`PENDING`] to pass.
pub(crate) fn key_down(key: OfferedKey, presentation: &mut Presentation, cx: &mut App) {
	let window = presentation.window_mut().id();
	let focus = presentation.window_mut().focus_state().target().cloned();
	let mut keys = Vec::new();
	if let Some(pending) = cx.keys.pending.take() {
		if pending.window != window || (pending.focus.is_some() && pending.focus != focus) {
			cx.keys.used(pending.keys);
		} else {
			keys = pending.keys;
		}
	}
	keys.push(key);
	let contexts = key_contexts(presentation);
	loop {
		let (bindings, pending) = cx.keys.keymap.bindings_for_input(&keys, &contexts);
		if pending {
			let timer = cx.spawn(async move |cx| {
				cx.background_executor().timer(PENDING).await;
				cx.update(|cx| cx.flush_pending_keys(window));
			});
			cx.keys.pending = Some(PendingKeys {
				keys,
				window,
				focus,
				_timer: timer,
			});
			return;
		}
		if keys.len() == 1 || !bindings.is_empty() {
			settle(keys, &bindings, presentation, cx);
			return;
		}
		let before = keys.len() - 1;
		settle_first(&mut keys, before, &contexts, presentation, cx);
	}
}

/// Settles the keys that waited for the rest of a binding as if there were none.
pub(crate) fn flush_pending(presentation: &mut Presentation, cx: &mut App) {
	let Some(PendingKeys {
		mut keys, focus, ..
	}) = cx.keys.pending.take()
	else {
		return;
	};
	if focus.as_ref() != presentation.window_mut().focus_state().target() {
		cx.keys.used(keys);
		return;
	}
	let contexts = key_contexts(presentation);
	while !keys.is_empty() {
		let all = keys.len();
		settle_first(&mut keys, all, &contexts, presentation, cx);
	}
}

/// Takes from `keys` the longest run of its first `most` that is all of a binding, or the first key
/// alone if there is none, and settles it.
fn settle_first(
	keys: &mut Vec<OfferedKey>, most: usize, contexts: &[KeyContext],
	presentation: &mut Presentation, cx: &mut App,
) {
	let (count, bindings) = (1..=most)
		.rev()
		.map(|count| {
			let (bindings, _) = cx.keys.keymap.bindings_for_input(&keys[..count], contexts);
			(count, bindings)
		})
		.find(|(_, bindings)| !bindings.is_empty())
		.unwrap_or((1, SmallVec::new()));
	let settled = keys.drain(..count).collect();
	settle(settled, &bindings, presentation, cx);
}

/// Dispatches the actions of `bindings`, which `keys` are all the keys of, until a listener takes
/// one. If none does, the last of the keys goes to the key listeners, and back to Android if none of
/// them stops it.
fn settle(
	mut keys: Vec<OfferedKey>, bindings: &[KeyBinding], presentation: &mut Presentation,
	cx: &mut App,
) {
	let OfferedKey { id, event } = keys.pop().expect("the keys of a binding are at least one");
	cx.keys.used(keys);
	let node = presentation.focused_key_node();
	let used = bindings
		.iter()
		.any(|binding| dispatch_action(binding.action(), node, presentation, cx))
		|| !dispatch_key(&event, node, presentation, cx, |listeners| {
			[&listeners.capture_down, &listeners.down]
		});
	cx.keys.answers.push((id, used));
}

/// Runs the key listeners of the element that has focus and those around it for a key that came up.
pub(crate) fn key_up(event: &KeyUpEvent, presentation: &mut Presentation, cx: &mut App) {
	let node = presentation.focused_key_node();
	dispatch_key(event, node, presentation, cx, |listeners| {
		[&listeners.capture_up, &listeners.up]
	});
}

/// Runs the listeners that `of` gives of each element that a key reaches at `node`: the first of
/// the two, which capture, from the outermost element in, and then the second from there out.
/// Returns whether none stopped the event's propagation.
fn dispatch_key<E>(
	event: &E, node: Option<NodeId>, presentation: &mut Presentation, cx: &mut App,
	of: fn(&KeyListeners) -> [&Vec<ElementListener<E>>; 2],
) -> bool {
	let (window, targets) = presentation.window_and_event_targets();
	let path = targets.key_path(node);
	let keys = path
		.iter()
		.filter_map(|target| target.listeners.keys.as_deref());
	cx.propagate_event = true;
	dispatch(keys.clone().flat_map(|keys| of(keys)[0]), event, window, cx);
	if cx.propagate_event {
		dispatch(keys.rev().flat_map(|keys| of(keys)[1]), event, window, cx);
	}
	cx.propagate_event
}

/// The key contexts that a key finds around it, from the outermost in.
fn key_contexts(presentation: &mut Presentation) -> Vec<KeyContext> {
	let node = presentation.focused_key_node();
	let (_, targets) = presentation.window_and_event_targets();
	let path = targets.key_path(node);
	let contexts = path.iter().filter_map(|target| target.key_context.clone());
	contexts.collect()
}

/// Runs the listeners of `action` at `node`: those that capture it, from the outermost element in,
/// then the others from there out, and then the app's own, from the last added to the first.
/// Returns whether one took it, as one does that does not let it propagate.
pub(crate) fn dispatch_action(
	action: &dyn Action, node: Option<NodeId>, presentation: &mut Presentation, cx: &mut App,
) -> bool {
	let action = action.as_any();
	let action_type = action.type_id();
	let (window, targets) = presentation.window_and_event_targets();
	let path = targets.key_path(node);
	let keys = path
		.iter()
		.filter_map(|target| target.listeners.keys.as_deref());

	cx.propagate_event = true;
	let capture = keys.clone().flat_map(|keys| &keys.capture_action);
	for (_, listener) in capture.filter(|(of, _)| *of == action_type) {
		listener.call(action, window, cx);
		if !cx.propagate_event {
			return true;
		}
	}

	let bubble = keys.rev().flat_map(|keys| &keys.action);
	for (_, listener) in bubble.filter(|(of, _)| *of == action_type) {
		cx.propagate_event = false; // Actions stop propagation by default during the bubble phase
		listener.call(action, window, cx);
		if !cx.propagate_event {
			return true;
		}
	}

	dispatch_global_action(action, cx)
}

/// Runs the app's own listeners of `action`, as [`dispatch_action`] does.
pub(crate) fn dispatch_global_action(action: &dyn Any, cx: &mut App) -> bool {
	let action_type = action.type_id();
	let count = cx
		.keys
		.action_listeners
		.get(&action_type)
		.map_or(0, Vec::len);
	for index in (0..count).rev() {
		// The listener may add others, after those there are.
		let listener = Rc::clone(&cx.keys.action_listeners[&action_type][index]);
		cx.propagate_event = false;
		listener(action, cx);
		if !cx.propagate_event {
			return true;
		}
	}
	false
}
