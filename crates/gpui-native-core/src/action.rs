// Adapted from gpui 0.2.2, `src/action.rs`.

use std::any::{Any, TypeId};
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use anyhow::Result;
pub use gpui_macros::{Action, register_action};
pub use no_action::{NoAction, Unbind, is_no_action, is_unbind};
use schemars::{Schema, SchemaGenerator};
use serde_json::{Value, json};

/// Defines and registers unit structs that can be used as actions. For more complex data types,
/// derive `Action`.
///
/// For example:
///
/// ```
/// use gpui::actions;
/// actions!(editor, [MoveUp, MoveDown, MoveLeft, MoveRight, Newline]);
/// ```
///
/// This will create actions with names like `editor::MoveUp`, `editor::MoveDown`, etc.
///
/// The namespace argument `editor` can also be omitted.
#[macro_export]
macro_rules! actions {
	($namespace:path, [ $( $(#[$attr:meta])* $name:ident),* $(,)? ]) => {
		$(
			#[derive(::std::clone::Clone, ::std::cmp::PartialEq, ::std::default::Default, ::std::fmt::Debug, $crate::Action)]
			#[action(namespace = $namespace)]
			$(#[$attr])*
			pub struct $name;
		)*
	};
	([ $( $(#[$attr:meta])* $name:ident),* $(,)? ]) => {
		$(
			#[derive(::std::clone::Clone, ::std::cmp::PartialEq, ::std::default::Default, ::std::fmt::Debug, $crate::Action)]
			$(#[$attr])*
			pub struct $name;
		)*
	};
}

/// Actions are used to implement keyboard-driven UI. When you declare an action, you can bind keys
/// to the action in the keymap and listeners for that action in the element tree.
///
/// To declare a list of simple actions, you can use the [`actions!`](crate::actions) macro, which
/// defines a simple unit struct action for each listed action name in the given namespace.
///
/// # Derive Macro
///
/// More complex data types can also be actions, by using the derive macro for `Action`:
///
/// ```
/// use gpui::Action;
///
/// #[derive(Clone, PartialEq, Action)]
/// #[action(namespace = editor, no_json)]
/// pub struct SelectNext {
/// 	pub replace_newest: bool,
/// }
/// ```
///
/// The derive macro for `Action` requires that the type implement `Clone` and `PartialEq`. It also
/// requires `serde::Deserialize` and `schemars::JsonSchema` unless `#[action(no_json)]` is
/// specified.
///
/// Multiple arguments separated by commas may be specified in `#[action(...)]`:
///
/// - `namespace = some_namespace` sets the namespace.
///
/// - `name = "ActionName"` overrides the action's name. This must not contain `::`.
///
/// - `no_json` causes the `build` method to always error and `action_json_schema` to return `None`,
///   and allows actions not to implement `serde::Serialize` and `schemars::JsonSchema`.
///
/// - `no_register` skips registering the action. This is useful for implementing the `Action` trait
///   while not supporting invocation by name or JSON deserialization.
///
/// - `deprecated_aliases = ["editor::SomeAction"]` specifies deprecated old names for the action.
///   These old names can then still be used to build the action.
///
/// - `deprecated = "Message about why this action is deprecated"` specifies a deprecation message.
pub trait Action: Any + Send {
	/// Clone the action into a new box.
	fn boxed_clone(&self) -> Box<dyn Action>;

	/// Do a partial equality check on this action and the other.
	fn partial_eq(&self, action: &dyn Action) -> bool;

	/// Get the name of this action, for displaying in UI.
	fn name(&self) -> &'static str;

	/// Get the name of this action type (static).
	#[must_use]
	fn name_for_type() -> &'static str
	where
		Self: Sized;

	/// Build this action from a JSON value. This is used to construct actions from the keymap.
	/// A value of `{}` will be passed for actions that don't have any parameters.
	///
	/// # Errors
	///
	/// Returns an error if the value is not one of the action's.
	fn build(value: Value) -> Result<Box<dyn Action>>
	where
		Self: Sized;

	/// Optional JSON schema for the action's input data.
	#[must_use]
	fn action_json_schema(_: &mut SchemaGenerator) -> Option<Schema>
	where
		Self: Sized,
	{
		None
	}

	/// A list of alternate, deprecated names for this action. These names can still be used to
	/// build the action.
	#[must_use]
	fn deprecated_aliases() -> &'static [&'static str]
	where
		Self: Sized,
	{
		&[]
	}

	/// Returns the deprecation message for this action, if any.
	#[must_use]
	fn deprecation_message() -> Option<&'static str>
	where
		Self: Sized,
	{
		None
	}

	/// The documentation for this action, if any. When using the derive macro for actions
	/// this will be automatically generated from the doc comments on the action struct.
	#[must_use]
	fn documentation() -> Option<&'static str>
	where
		Self: Sized,
	{
		None
	}
}

impl Debug for dyn Action {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("dyn Action")
			.field("name", &self.name())
			.finish()
	}
}

impl dyn Action {
	/// Type-erase Action type.
	#[must_use]
	pub fn as_any(&self) -> &dyn Any {
		self as &dyn Any
	}
}

/// Why [`App::build_action`](crate::App::build_action) built no action.
#[derive(Debug)]
pub enum ActionBuildError {
	/// Indicates that an action with this name has not been registered.
	NotFound {
		/// Name of the action that was not found.
		name: Box<str>,
	},
	/// Indicates that an error occurred while building the action, typically a JSON deserialization
	/// error.
	BuildError {
		/// Name of the action that was attempting to be built.
		name: Box<str>,
		/// Error that occurred while building the action.
		error: anyhow::Error,
	},
}

impl Error for ActionBuildError {
	fn source(&self) -> Option<&(dyn Error + 'static)> {
		match self {
			ActionBuildError::NotFound { .. } => None,
			ActionBuildError::BuildError { error, .. } => error.source(),
		}
	}
}

impl Display for ActionBuildError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			ActionBuildError::NotFound { name } => {
				write!(f, "Didn't find an action named \"{name}\"")
			}
			ActionBuildError::BuildError { name, error } => {
				write!(f, "Error while building action \"{name}\": {error}")
			}
		}
	}
}

/// This type must be public so that our macros can build it in other crates.
/// But this is an implementation detail and should not be used directly.
#[doc(hidden)]
#[derive(Debug)]
pub struct MacroActionBuilder(pub fn() -> MacroActionData);

/// This type must be public so that our macros can build it in other crates.
/// But this is an implementation detail and should not be used directly.
#[doc(hidden)]
#[derive(Debug)]
pub struct MacroActionData {
	pub name: &'static str,
	pub type_id: TypeId,
	pub build: fn(json: Value) -> Result<Box<dyn Action>>,
	pub json_schema: fn(&mut SchemaGenerator) -> Option<Schema>,
	pub deprecated_aliases: &'static [&'static str],
	pub deprecation_message: Option<&'static str>,
	pub documentation: Option<&'static str>,
}

inventory::collect!(MacroActionBuilder);

/// Construct an action based on its name and optional JSON parameters.
pub(crate) fn build_action(
	name: &str, params: Option<Value>,
) -> Result<Box<dyn Action>, ActionBuildError> {
	let registered = inventory::iter::<MacroActionBuilder>
		.into_iter()
		.map(|builder| builder.0())
		.find(|action| action.name == name || action.deprecated_aliases.contains(&name))
		.ok_or_else(|| ActionBuildError::NotFound { name: name.into() })?;
	(registered.build)(params.unwrap_or_else(|| json!({}))).map_err(|error| {
		ActionBuildError::BuildError {
			name: name.into(),
			error,
		}
	})
}

mod no_action {
	use schemars::JsonSchema;
	use serde::Deserialize;

	actions!(zed, [
		/// Action with special handling which unbinds the keybinding this is associated with,
		/// if it is the highest precedence match.
		NoAction
	]);

	/// Action with special handling which unbinds later bindings for the same keystrokes when they
	/// dispatch the named action, regardless of that action's context.
	///
	/// In keymap JSON this is written as:
	///
	/// `["zed::Unbind", "editor::NewLine"]`.
	#[expect(
		clippy::unsafe_derive_deserialize,
		reason = "the unsafe code is what `inventory` registers the action with"
	)]
	#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema, gpui::Action)]
	#[action(namespace = zed)]
	pub struct Unbind(pub gpui::SharedString);

	/// Returns whether or not this action represents a removed key binding.
	#[must_use]
	pub fn is_no_action(action: &dyn gpui::Action) -> bool {
		action.as_any().is::<NoAction>()
	}

	/// Returns whether or not this action represents an unbind marker.
	#[must_use]
	pub fn is_unbind(action: &dyn gpui::Action) -> bool {
		action.as_any().is::<Unbind>()
	}
}
