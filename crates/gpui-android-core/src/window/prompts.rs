// Adapted from gpui 0.3.0, `src/window/prompts.rs`. How a window keeps its prompts is written for
// this engine.

use std::mem;
use std::rc::Rc;

use futures_channel::oneshot;

use crate::android::{BackHandlingElement, overlay};
use crate::{
	AnyElement, AnyView, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
	InteractiveElement, IntoElement, ParentElement, PromptButton, PromptLevel, Render,
	StatefulInteractiveElement, Styled, Task, Window, div, opaque_grey, white,
};

/// The event emitted when a prompt's option is selected.
/// The usize is the index of the selected option, from the actions
/// passed to the prompt.
#[derive(Debug)]
pub struct PromptResponse(pub usize);

/// A prompt that can be rendered in the window.
pub trait Prompt: EventEmitter<PromptResponse> + Focusable {}

impl<V: EventEmitter<PromptResponse> + Focusable> Prompt for V {}

/// A handle to a prompt that can be used to interact with it.
#[derive(Debug)]
pub struct PromptHandle {
	sender: oneshot::Sender<usize>,
}

impl PromptHandle {
	pub(super) fn new(sender: oneshot::Sender<usize>) -> Self {
		Self { sender }
	}

	/// Construct a new prompt handle from a view of the appropriate types.
	///
	/// The view gets focus, and what had it before gets it back once the view answers.
	pub fn with_view<V: Prompt + Render>(
		self, view: Entity<V>, window: &mut Window, cx: &mut App,
	) -> RenderablePromptHandle {
		let mut sender = Some(self.sender);
		let previous_focus = window.focused(cx);
		let window_handle = window.window_handle();
		cx.subscribe(&view, move |_: Entity<V>, response: &PromptResponse, cx| {
			let Some(sender) = sender.take() else {
				return;
			};
			// The app can have dropped the receiver, and removed the window.
			_ = sender.send(response.0);
			_ = window_handle.update(cx, |_, window, cx| {
				window.prompts.show(None);
				if let Some(previous_focus) = &previous_focus {
					window.focus(previous_focus, cx);
				}
			});
		})
		.detach();
		window.focus(&view.focus_handle(cx), cx);
		RenderablePromptHandle { view: view.into() }
	}
}

/// A prompt handle capable of being rendered in a window.
#[derive(Debug)]
pub struct RenderablePromptHandle {
	view: AnyView,
}

/// Use this function in conjunction with [`App::set_prompt_builder`] to force
/// GPUI to always use the fallback prompt renderer.
pub fn fallback_prompt_renderer(
	level: PromptLevel, message: &str, detail: Option<&str>, actions: &[PromptButton],
	handle: PromptHandle, window: &mut Window, cx: &mut App,
) -> RenderablePromptHandle {
	let renderer = cx.new(|cx| FallbackPromptRenderer {
		_level: level,
		message: message.to_owned(),
		detail: detail.map(ToOwned::to_owned),
		actions: actions.to_vec(),
		focus: cx.focus_handle(),
	});
	handle.with_view(renderer, window, cx)
}

/// The default GPUI fallback for rendering prompts, when the platform doesn't support it.
///
/// The system's back selects the first cancel button, and does nothing if there is none.
#[derive(Debug)]
pub struct FallbackPromptRenderer {
	_level: PromptLevel,
	message: String,
	detail: Option<String>,
	actions: Vec<PromptButton>,
	focus: FocusHandle,
}

impl Render for FallbackPromptRenderer {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let prompt = div()
			.cursor_default()
			.track_focus(&self.focus)
			.w_72()
			.bg(white())
			.rounded_lg()
			.overflow_hidden()
			.p_3()
			.child(
				div()
					.w_full()
					.flex()
					.flex_row()
					.justify_around()
					.child(div().overflow_hidden().child(self.message.clone())),
			)
			.children(self.detail.clone().map(|detail| {
				div()
					.w_full()
					.flex()
					.flex_row()
					.justify_around()
					.text_sm()
					.mb_2()
					.child(div().child(detail))
			}))
			.children(self.actions.iter().enumerate().map(|(ix, action)| {
				div()
					.flex()
					.flex_row()
					.justify_around()
					.border_1()
					.border_color(opaque_grey(0.2, 0.5))
					.mt_1()
					.rounded_xs()
					.cursor_pointer()
					.text_sm()
					.child(action.label().clone())
					.id(ix)
					.on_click(cx.listener(move |_, _, _, cx| {
						cx.emit(PromptResponse(ix));
						cx.stop_propagation();
					}))
			}));

		let cancel = self.actions.iter().position(PromptButton::is_cancel);
		div()
			.size_full()
			.on_back(cx.listener(move |_, _, _, cx| {
				if let Some(cancel) = cancel {
					cx.emit(PromptResponse(cancel));
				}
			}))
			.child(
				div()
					.size_full()
					.bg(opaque_grey(0.5, 0.6))
					.absolute()
					.top_0()
					.left_0(),
			)
			.child(
				div()
					.size_full()
					.absolute()
					.top_0()
					.left_0()
					.flex()
					.flex_col()
					.justify_around()
					.child(
						div()
							.w_full()
							.flex()
							.flex_row()
							.justify_around()
							.child(prompt),
					),
			)
	}
}

impl EventEmitter<PromptResponse> for FallbackPromptRenderer {}

impl Focusable for FallbackPromptRenderer {
	fn focus_handle(&self, _: &App) -> FocusHandle {
		self.focus.clone()
	}
}

/// What [`App::set_prompt_builder`] was given.
pub(crate) type PromptBuilder = Rc<
	dyn Fn(
		PromptLevel,
		&str,
		Option<&str>,
		&[PromptButton],
		PromptHandle,
		&mut Window,
		&mut App,
	) -> RenderablePromptHandle,
>;

/// The prompts that a window shows.
#[derive(Default)]
pub(crate) struct Prompts {
	/// The one that the app renders, over everything else in the window.
	rendered: Option<RenderablePromptHandle>,
	/// Whether `rendered` changed since the window was last rendered.
	changed: bool,
	/// Each waits for the answer to a dialog of the host's, which goes once its task is dropped.
	dialogs: Vec<Task<()>>,
}

impl Prompts {
	pub(super) fn show(&mut self, prompt: Option<RenderablePromptHandle>) {
		self.rendered = prompt;
		self.changed = true;
	}

	pub(super) fn is_rendered(&self) -> bool {
		self.rendered.is_some()
	}

	pub(super) fn has_changed(&self) -> bool {
		self.changed
	}

	/// Whether the prompt that the app renders changed since the last call.
	pub(super) fn take_changed(&mut self) -> bool {
		mem::take(&mut self.changed)
	}

	/// Keeps `dialog` for as long as the window is there or until it is answered.
	pub(super) fn wait_for(&mut self, dialog: Task<()>) {
		self.dialogs.retain(|dialog| !dialog.is_ready());
		self.dialogs.push(dialog);
	}

	/// The element that shows the prompt that the app renders, if there is one.
	pub(crate) fn element(&self) -> Option<AnyElement> {
		let prompt = self.rendered.as_ref()?;
		// A view that says nothing of its size fills the one cell.
		let over_all = overlay()
			.modal()
			.z_index(i32::MAX)
			.grid()
			.grid_cols(1)
			.grid_rows(1);
		Some(over_all.child(prompt.view.clone()).into_any_element())
	}
}
