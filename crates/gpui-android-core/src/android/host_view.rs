use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{InteractiveElement, SharedString};

/// What this engine adds to [`InteractiveElement`]: what the app's own code on the host does to the
/// element's view, for what the engine does not draw.
///
/// The element is drawn by a view of its own, where one with neither a decorator nor an effect can
/// be drawn by the view that it is in, as most elements are.
pub trait HostViewElement: InteractiveElement {
	/// Gives the element's view to the decorator that the app's code on the host registered as
	/// `name` with `GpuiHost.registerViewDecorator`, with `arguments` as a JSON object, to set on
	/// the view what the element's own styles do not say, such as its `OutlineProvider` or a
	/// listener of its own. The host calls it after it applies the element's props, each time it
	/// applies any, in the order of the decorators' names, so that what it sets stays over what
	/// they set. A prop that moves through a transition or a bound value is set again on each of
	/// its frames, as are the view's background and outline clipping when it is one of the
	/// element's box props, until the next time the host applies props. What a decorator set stays
	/// when the element no longer names it.
	///
	/// # Panics
	///
	/// Panics if `arguments` are not serialized as a JSON object, as a struct or a map with string
	/// keys is.
	#[must_use]
	fn decorate(mut self, name: impl Into<String>, arguments: &impl Serialize) -> Self {
		self.interactivity()
			.extras_mut()
			.host_view
			.decorate(name.into(), arguments, "a decorator");
		self
	}

	/// Draws the element's view, with all that is in it, through the `RenderEffect` that the
	/// factory the app's code on the host registered as `name` with
	/// `GpuiHost.registerRenderEffect` makes with `arguments` as a JSON object, such as one of an
	/// AGSL shader, after the element's [blur](super::StyledExt::blur). The host has the factory
	/// make it again when the arguments change and when the view's size does. A later effect
	/// replaces this one.
	///
	/// Android draws a view through an effect from Android 12 on, and only on a canvas that the GPU
	/// draws. On Android 10 and 11 the element is drawn as it is.
	///
	/// # Panics
	///
	/// Panics if `arguments` are not serialized as a JSON object, as a struct or a map with string
	/// keys is.
	#[must_use]
	fn render_effect(mut self, name: impl Into<String>, arguments: &impl Serialize) -> Self {
		let effect = json!({
			"name": name.into(),
			"arguments": object(arguments, "a render effect"),
		});
		self.interactivity().extras_mut().host_view.render_effect = effect.to_string().into();
		self
	}
}

impl<E: InteractiveElement> HostViewElement for E {}

/// The decorators that an element's view is given to, by name with their arguments, and the
/// effect that it is drawn through as its wire prop has it, or nothing.
#[derive(Debug, Default)]
pub(crate) struct HostView {
	decorators: Map<String, Value>,
	pub(crate) render_effect: SharedString,
}

impl HostView {
	/// Gives the view to `of`, which the host knows as `name`, with `arguments`, in place of
	/// those it had.
	///
	/// # Panics
	///
	/// Panics if `arguments` are not serialized as a JSON object.
	pub(crate) fn decorate(&mut self, name: String, arguments: &impl Serialize, of: &str) {
		self.decorators.insert(name, object(arguments, of));
	}

	/// Has the decorators of `other` too, in place of those of the same names, and its effect in
	/// place of this one's if it has one.
	pub(crate) fn merge(&mut self, other: Self) {
		let Self {
			decorators,
			render_effect,
		} = other;
		self.decorators.extend(decorators);
		if !render_effect.is_empty() {
			self.render_effect = render_effect;
		}
	}

	/// The decorators as the JSON object of their arguments by their names, or nothing if there
	/// are none.
	pub(crate) fn decorators_json(&self) -> SharedString {
		if self.decorators.is_empty() {
			SharedString::default()
		} else {
			serde_json::to_string(&self.decorators)
				.expect("a map of JSON values is JSON")
				.into()
		}
	}
}

/// `arguments`, which are those of what `of` names, as a JSON object.
///
/// # Panics
///
/// Panics if `arguments` are not serialized as a JSON object.
pub(super) fn object(arguments: &impl Serialize, of: &str) -> Value {
	serde_json::to_value(arguments)
		.ok()
		.filter(Value::is_object)
		.unwrap_or_else(|| panic!("the arguments of {of} are a JSON object"))
}
