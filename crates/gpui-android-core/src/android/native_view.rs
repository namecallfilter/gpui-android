use serde::Serialize;

use crate::element::seal::Sealed;
use crate::element::{ElementKind, NativeViewNodeElement, NodeElement};
use crate::node_props::NativeViewProps;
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
/// outside of them. The host hands each view it lets go of for good, as the element leaves or the
/// host's view stops showing the window, to the factory's `NativeViewFactory.dispose`. A factory
/// whose `NativeViewFactory.keepsTouches` is `true`, as a map's or a canvas's should be, keeps each
/// touch that starts on its view from the drags and pinches of the elements around it.
#[derive(Debug)]
pub struct NativeView {
	interactivity: Interactivity,
	view: NativeViewProps,
}

impl NativeView {
	/// Gives the factory `arguments`, which have to be a JSON object, as a struct with named fields
	/// is. The host hands them to the factory's `NativeViewFactory.create` and
	/// `NativeViewFactory.update` as it makes each view, and to `update` again each time they change.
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
			self.view.name
		);
		self.view.arguments = value.to_string().into();
		self
	}

	/// Has the host know the element's view by `key`, which no other native view in the window has
	/// at the same time. When the element moves to another place in the window, under another
	/// parent or among other siblings, where GPUI makes it again, the host gives the new element
	/// the view of the old one of the same name rather than having the factory make another. The
	/// app's Kotlin code finds the view by its key with `GpuiView.findNativeView`.
	///
	/// Android detaches the view from the window as it moves and attaches it again, so what the
	/// view plays or shows goes on only if it outlasts that. A `ComposeView`, for one, disposes
	/// its composition as it is detached unless it is given a `ViewCompositionStrategy` such as
	/// `DisposeOnViewTreeLifecycleDestroyed`.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::native_view;
	/// use gpui::div;
	/// use gpui::prelude::*;
	///
	/// let full_screen = false;
	/// let player = native_view("player").key("trailer");
	/// let screen = if full_screen {
	/// 	div().size_full().child(player)
	/// } else {
	/// 	div().child("Trailer").child(div().p_4().child(player))
	/// };
	/// ```
	#[must_use]
	pub fn key(mut self, key: impl Into<SharedString>) -> Self {
		self.view.key = key.into();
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
		view: NativeViewProps {
			name: name.into(),
			..NativeViewProps::default()
		},
	}
}

impl Styled for NativeView {
	fn style(&mut self) -> &mut StyleRefinement {
		self.interactivity.style_mut()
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
		AnyElement(ElementKind::Node(NodeElement::NativeView(Box::new(
			NativeViewNodeElement {
				interactivity: self.interactivity,
				view: self.view,
			},
		))))
	}
}
