//! The system's back, which a desktop window has none of.

use super::DrivenValue;
use crate::listeners::ElementListener;
use crate::{App, Entity, InteractiveElement, Window};

/// What an [`on_back`](BackHandlingElement::on_back) listener is told of a back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackEvent {
	/// Whether the back ends a predictive back gesture that Android showed the progress of, from
	/// Android 14 on, rather than coming at once: from the back button, or from a gesture that
	/// Android shows no progress of.
	pub gesture: bool,
	/// Whether the gesture moved the element's [back value](BackHandlingElement::back_value) and
	/// the host settled it at 1 or -1, which the value's number is by the time the listeners run,
	/// whether or not the app observes it, unless the host had yet to apply a command the app gave
	/// the value. A back that leaves the value where it was has this false: one from the back
	/// button, from a version of Android without the gesture, or from a gesture that started with
	/// the value away from 0 and so did not move it.
	pub settled: bool,
}

/// What this engine adds to [`InteractiveElement`]: the system's back.
pub trait BackHandlingElement: InteractiveElement {
	/// Bind the given callback to the system's back.
	///
	/// While the element is shown, the host takes back from Android, which would otherwise leave
	/// the app, and the listener always handles it: to leave the app, it
	/// [finishes the Activity](super::WindowExt::finish_activity). An element that is hidden, or
	/// in a hidden one, does not take back. Of the elements that take it, back goes to the one that
	/// was given a listener last, and on a new Activity too, and only its own listeners run, from
	/// the first added to the last, unless one of them calls [`App::stop_propagation`].
	///
	/// The host says which element back goes to as Android asks, so that its predictive back
	/// gesture shows back leaving the app only when it does. Back goes to the elements as the host
	/// shows them, which a render that the host has yet to apply has not changed.
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::BackHandlingElement;
	/// use gpui::prelude::*;
	/// use gpui::{Window, div};
	///
	/// struct Pages {
	/// 	open: usize,
	/// }
	///
	/// impl Render for Pages {
	/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
	/// 		let page = div().child(format!("Page {}", self.open));
	/// 		if self.open == 0 {
	/// 			return page;
	/// 		}
	/// 		page.on_back(cx.listener(|pages: &mut Self, _, _, cx| {
	/// 			// Back reaches the listener again until the host applies the batch that removes it.
	/// 			pages.open = pages.open.saturating_sub(1);
	/// 			cx.notify();
	/// 		}))
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_back(mut self, listener: impl Fn(&BackEvent, &mut Window, &mut App) + 'static) -> Self {
		self.interactivity()
			.listeners_mut()
			.back
			.push(ElementListener::new(listener));
		self
	}

	/// Has the system's predictive back gesture move `value` while back goes to the element, as
	/// [`DrivenValue::back`] says, whether or not the app thread is free. A later value replaces
	/// this one.
	///
	/// # Panics
	///
	/// Panics when the element renders if `value` is not [back-linked](DrivenValue::back), or the
	/// element has no [`on_back`](Self::on_back) listener.
	#[must_use]
	fn back_value(mut self, value: &Entity<DrivenValue>) -> Self {
		self.interactivity().extras_mut().back_value = Some(value.clone());
		self
	}
}

impl<E: InteractiveElement> BackHandlingElement for E {}
