use gpui::android::{AccessibleElement, BackHandlingElement, Role, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClickEvent, EventEmitter, FocusHandle, Focusable, PromptButton,
	PromptResponse, SharedString, Window, div, rgb, rgba, white,
};

use crate::BLUE;

const SCRIM: u32 = 0x0000_0066;

/// A prompt in the style of iOS: its message over its answers at the bottom of the window, which it
/// dims, and the answer that cancels on its own under them.
#[derive(Debug)]
pub struct ActionSheet {
	message: SharedString,
	answers: Vec<PromptButton>,
	focus: FocusHandle,
}

impl ActionSheet {
	pub(crate) fn new(message: &str, answers: &[PromptButton], cx: &mut Context<Self>) -> Self {
		Self {
			message: message.to_owned().into(),
			answers: answers.to_vec(),
			focus: cx.focus_handle(),
		}
	}
}

impl EventEmitter<PromptResponse> for ActionSheet {}

impl Focusable for ActionSheet {
	fn focus_handle(&self, _cx: &App) -> FocusHandle {
		self.focus.clone()
	}
}

impl Render for ActionSheet {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let answer = |(index, answer): (usize, &PromptButton)| -> AnyElement {
			div()
				.id(index)
				.test_tag(format!("answer-{index}"))
				.p_3()
				.text_center()
				.text_color(rgb(BLUE))
				.accessibility(|a| a.role(Role::Button))
				.on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
					cx.emit(PromptResponse(index));
				}))
				.child(answer.label().clone())
				.into_any_element()
		};
		let (cancels, others): (Vec<_>, Vec<_>) =
			(self.answers.iter().enumerate()).partition(|(_, answer)| answer.is_cancel());
		let cancel = cancels.first().map(|&(index, _)| index);
		let card = || div().rounded_xl().bg(white());
		div()
			.track_focus(&self.focus)
			.size_full()
			.flex()
			.flex_col()
			.justify_end()
			.gap_2()
			.safe_area_padding()
			.p_2()
			.bg(rgba(SCRIM))
			.on_back(cx.listener(move |_, _, _, cx| {
				if let Some(cancel) = cancel {
					cx.emit(PromptResponse(cancel));
				}
			}))
			.child(
				card()
					.child(div().p_3().text_center().child(self.message.clone()))
					.children(others.into_iter().map(answer)),
			)
			.children(
				cancels
					.into_iter()
					.map(|cancel| card().child(answer(cancel))),
			)
	}
}
