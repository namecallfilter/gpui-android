use serde::Serialize;

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::{
	AnyElement, Element, InteractiveElement, Interactivity, SharedString, StyleRefinement, Styled,
};

/// An element that shows a view which the app's own Android code makes, such as a video player.
///
/// The view comes from the factory that the app registered under the element's name with
/// `GpuiView.registerNativeView` before the host showed the element. The host calls the factory
/// with the Activity's `Context` when it makes the element's view, which is again for each new
/// Activity and for a list row that comes back after the list let go of it, and the view belongs
/// to the host from then on. What the app wants to keep across views, such as the player, it keeps
/// outside of them.
#[derive(Debug)]
pub struct NativeView {
	interactivity: Interactivity,
	name: SharedString,
	arguments: SharedString,
}

impl NativeView {
	/// Gives the factory `arguments`, which have to be a JSON object, as a struct with named fields
	/// is. The host hands them to the factory's `NativeViewFactory.update` with each view it makes,
	/// and again each time they change.
	///
	/// # Panics
	///
	/// Panics if `arguments` are not a JSON object.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::native_view;
	/// use serde::Serialize;
	///
	/// #[derive(Serialize)]
	/// struct Page<'a> {
	/// 	url: &'a str,
	/// }
	///
	/// let page = native_view("com.example.web").arguments(&Page {
	/// 	url: "https://example.com",
	/// });
	/// ```
	#[must_use]
	pub fn arguments(mut self, arguments: &impl Serialize) -> Self {
		let value =
			serde_json::to_value(arguments).expect("the arguments of a native view have JSON");
		assert!(
			value.is_object(),
			"the arguments of native view {:?} are a JSON object, not {value}",
			self.name
		);
		self.arguments = value.to_string().into();
		self
	}
}

/// Creates an element that shows the view of the factory registered as `name`. An empty name
/// shows no view.
///
/// The element is as large as its style makes it. Along a length that its style and its parent
/// leave open, it is as long as the view measures with `View.measure`.
///
/// The host fails with an error that names `name` if no factory is registered as it.
///
/// # Examples
///
/// ```
/// use gpui::android::native_view;
/// use gpui::{Styled, px};
///
/// let mut player = native_view("player").w(px(320.));
/// player.style().aspect_ratio = Some(16. / 9.);
/// ```
#[must_use]
pub fn native_view(name: impl Into<SharedString>) -> NativeView {
	NativeView {
		interactivity: Interactivity::default(),
		name: name.into(),
		arguments: SharedString::default(),
	}
}

impl Styled for NativeView {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.interactivity.base_style
	}
}

impl InteractiveElement for NativeView {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl Sealed for NativeView {}

impl Element for NativeView {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::NativeView {
			interactivity: self.interactivity,
			name: self.name,
			arguments: self.arguments,
		}))
	}
}
