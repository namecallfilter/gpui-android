use crate::listeners::ElementListener;
use crate::{App, Bounds, InteractiveElement, Pixels, Window};

/// What this engine adds to [`InteractiveElement`]: the frame the host lays an element out in.
///
/// GPUI's elements learn their bounds as they are laid out and painted. Here the host lays them
/// out, after the render, and the app is told of the frame of an element only if it asks.
pub trait MeasuredElement: InteractiveElement {
	/// Bind the given callback to the frame the host lays the element out in. It runs once the
	/// host has laid the element out, and again whenever its frame changes, with the frame in
	/// pixels: its origin is where the element is in the element it is in, before that one
	/// scrolls it. Only the element's own listeners run, from the first added to the last, unless
	/// one of them calls [`App::stop_propagation`].
	///
	/// A render that what the listener changes causes follows the one that the element was laid
	/// out from, so what depends on the frame is shown a frame later.
	///
	/// The host reports the frame of the element's node, and an element with no id takes over
	/// the node of the sibling of its kind that had its place, as the other branch of an `if`
	/// does. Its listener is then told of a frame only once that changes, so an element that
	/// needs its own frame from its first render has an id of its own.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::MeasuredElement;
	/// use gpui::prelude::*;
	/// use gpui::{Bounds, Pixels, Window, div};
	///
	/// struct Banner {
	/// 	wide: bool,
	/// }
	///
	/// impl Render for Banner {
	/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
	/// 		let measured = cx.listener(|banner: &mut Self, bounds: &Bounds<Pixels>, _, cx| {
	/// 			banner.wide = bounds.size.width > gpui::px(600.);
	/// 			cx.notify();
	/// 		});
	/// 		div()
	/// 			.on_layout(measured)
	/// 			.child(if self.wide { "A wide banner" } else { "Narrow" })
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_layout(
		mut self, listener: impl Fn(&Bounds<Pixels>, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners
			.layout
			.push(ElementListener::new(listener));
		self
	}
}

impl<E: InteractiveElement> MeasuredElement for E {}
