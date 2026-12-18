use crate::Keystroke;

/// What a host calls a key that it offers the app, with a
/// [`HostEvent::KeyDown`](crate::android::HostEvent::KeyDown), and that the app answers for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyId(pub u32);

/// The keys that the app could use when they go down. A host keeps the others to itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyClaims {
	/// Every key: an element listens to keys.
	All,
	/// The keystrokes of the app's key bindings, in whatever context they are.
	Only(Vec<Keystroke>),
}

impl KeyClaims {
	/// Whether the app could use `typed`.
	#[must_use]
	pub fn claim(&self, typed: &Keystroke) -> bool {
		match self {
			Self::All => true,
			Self::Only(keystrokes) => keystrokes.iter().any(|bound| typed.should_match(bound)),
		}
	}
}
