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
	/// For where the element is in its window, as a
	/// [`PictureInPicture::source_rect_hint`](super::PictureInPicture::source_rect_hint) or an
	/// overlay drawn over it wants, see [`on_layout_in_window`](Self::on_layout_in_window).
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
			.listeners_mut()
			.layout
			.push(ElementListener::new(listener));
		self
	}

	/// Bind the given callback to where the host draws the element in its window. It runs once the
	/// host has laid the element out, and again before the host draws a frame in which that
	/// changed: as the element, or an element it is in, is laid out again, scrolled or translated.
	/// Its bounds are in pixels from the top of the window and the edge that a line of text starts
	/// at, which is the left in a left-to-right layout and the right in a right-to-left one, as
	/// [`PictureInPicture::source_rect_hint`](super::PictureInPicture::source_rect_hint) is
	/// measured. A scale makes them as large as it shows the element. Only the element's own
	/// listeners run, from the first added to the last, unless one of them calls
	/// [`App::stop_propagation`].
	///
	/// As an element scrolls or a transition moves it, the listener runs at each frame it moves
	/// in, so one that only needs the element's size or its place in its parent is better added
	/// with [`on_layout`](Self::on_layout). What it changes is shown a frame later, and the host
	/// reports this frame as it does the one [`on_layout`](Self::on_layout) is told of.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{AppExt, MeasuredElement, PictureInPicture};
	/// use gpui::prelude::*;
	/// use gpui::{Bounds, Pixels, Window, div};
	///
	/// struct Player;
	///
	/// impl Render for Player {
	/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
	/// 		div()
	/// 			.size_full()
	/// 			.child(div().mt_16().w_full().h_56().on_layout_in_window(
	/// 				|video: &Bounds<Pixels>, _, cx| {
	/// 					cx.set_picture_in_picture_on_leave(Some(PictureInPicture {
	/// 						aspect_ratio: 16. / 9.,
	/// 						source_rect_hint: Some(*video),
	/// 					}));
	/// 				},
	/// 			))
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_layout_in_window(
		mut self, listener: impl Fn(&Bounds<Pixels>, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.layout_in_window
			.push(ElementListener::new(listener));
		self
	}
}

impl<E: InteractiveElement> MeasuredElement for E {}
