// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Snackbar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/SnackbarHost.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/SnackbarTokens.kt`.
//
// Copyright 2021 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's snackbars.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use std::{fmt, iter};

use futures_channel::oneshot;
use gpui::android::{
	AccessibleElement, Animated, KeyboardAvoidingElement, LiveRegion, MeasuredElement,
	SafeAreaElement, Sides, StyledExt, TimedContent, TransitionElement, WindowExt, overlay,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, AsyncApp, ElementId, Entity, Interactivity, Pixels, ReadGlobal, SharedString,
	StyleRefinement, Task, WeakEntity, Window, div, px,
};

use crate::interactive::MergedElement;
use crate::{Button, IconButton, IconSlot, Theme, TypeStyleExt};

const SHORT: Duration = Duration::from_secs(4);
const LONG: Duration = Duration::from_secs(10);
const CONTENT_MAX_WIDTH: f32 = 600.;
const MARGIN: f32 = 12.;
const START_PADDING: f32 = 16.;
const END_SPACE: f32 = 8.;
const MESSAGE_VERTICAL_PADDING: f32 = 14.;
const MIN_HEIGHT: f32 = 48.;
const ELEVATION: f32 = 6.;
const HIDDEN_SCALE: f32 = 0.8;

/// The state of a [`SnackbarHost`]: the snackbar that it shows, and those that wait to be shown
/// after it.
///
/// The app keeps the state in an entity, and gives the entity to the host that it renders. It
/// shows a snackbar with [`show`](Self::show). At most one snackbar is shown at a time, and those
/// that the app shows meanwhile wait in a queue, each until those before it go.
#[derive(Debug, Default)]
pub struct SnackbarHostState {
	current: Option<Snackbar>,
	queue: VecDeque<Snackbar>,
}

#[derive(Debug)]
struct Snackbar {
	id: SnackbarId,
	visuals: SnackbarVisuals,
	result: oneshot::Sender<SnackbarResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SnackbarId(u64);

impl SnackbarId {
	fn next() -> Self {
		// A host that is given another state tells the two states' snackbars apart by their ids.
		static NEXT: AtomicU64 = AtomicU64::new(0);
		Self(NEXT.fetch_add(1, Ordering::Relaxed))
	}
}

impl SnackbarHostState {
	/// Shows a snackbar of `visuals`, or queues it to be shown once those shown before it go.
	///
	/// The returned task finishes with what ended the snackbar:
	/// [`SnackbarResult::ActionPerformed`] once the user taps its action, and
	/// [`SnackbarResult::Dismissed`] once the user dismisses it, its time is up or the state is
	/// dropped. Dropping the task before it finishes takes the snackbar off the screen or out of
	/// the queue, so an app that does not wait for the result
	/// [detaches](Task::detach) the task.
	pub fn show(
		&mut self, visuals: SnackbarVisuals, cx: &mut Context<Self>,
	) -> Task<SnackbarResult> {
		let id = SnackbarId::next();
		let (result, receiver) = oneshot::channel();
		self.queue.push_back(Snackbar {
			id,
			visuals,
			result,
		});
		if self.current.is_none() {
			self.show_next(cx);
		}
		// The future holds the withdrawal from the start, as a task that is dropped before it is
		// first run drops its future unpolled.
		let withdrawal = Withdrawal {
			state: cx.weak_entity(),
			id,
			cx: cx.to_async(),
			ended: false,
		};
		cx.foreground_executor().spawn(async move {
			let result = receiver.await;
			withdrawal.disarm();
			// The snackbar goes without a result only with the state.
			result.unwrap_or(SnackbarResult::Dismissed)
		})
	}

	/// What the snackbar that is shown shows, if one is.
	#[must_use]
	pub fn current(&self) -> Option<&SnackbarVisuals> {
		self.current.as_ref().map(|shown| &shown.visuals)
	}

	/// Ends the snackbar that is shown, if one is, with [`SnackbarResult::Dismissed`], and shows
	/// the next in its place.
	pub fn dismiss_current(&mut self, cx: &mut Context<Self>) {
		if let Some(id) = self.current.as_ref().map(|shown| shown.id) {
			self.answer(id, SnackbarResult::Dismissed, cx);
		}
	}

	/// Ends the snackbar that is shown and each that waits in the queue with
	/// [`SnackbarResult::Dismissed`], so that none is shown.
	pub fn clear(&mut self, cx: &mut Context<Self>) {
		for snackbar in self.current.take().into_iter().chain(self.queue.drain(..)) {
			// The app no longer waits for the result once it drops the task.
			let _ = snackbar.result.send(SnackbarResult::Dismissed);
		}
		cx.notify();
	}

	/// Shows the first snackbar of the queue whose task is not dropped, or none, in place of the
	/// one that is shown.
	fn show_next(&mut self, cx: &mut Context<Self>) {
		// A dropped task withdraws its snackbar in a turn of its own, which may not have come yet.
		self.current =
			iter::from_fn(|| self.queue.pop_front()).find(|queued| !queued.result.is_canceled());
		cx.notify();
	}

	/// Ends the snackbar `id` with `result`, if it has not ended, and shows the next in its place.
	fn answer(&mut self, id: SnackbarId, result: SnackbarResult, cx: &mut Context<Self>) {
		if let Some(snackbar) = self.remove(id, cx) {
			// The app no longer waits for the result once it drops the task.
			let _ = snackbar.result.send(result);
		}
	}

	/// Takes the snackbar `id` off the screen, and shows the next in its place, or out of the
	/// queue.
	fn remove(&mut self, id: SnackbarId, cx: &mut Context<Self>) -> Option<Snackbar> {
		if let Some(shown) = self.current.take_if(|shown| shown.id == id) {
			self.show_next(cx);
			return Some(shown);
		}
		let queued = self.queue.iter().position(|queued| queued.id == id)?;
		self.queue.remove(queued)
	}
}

/// Takes a snackbar off the screen or out of the queue once the task that waits for its result
/// is dropped before the snackbar ends.
struct Withdrawal {
	state: WeakEntity<SnackbarHostState>,
	id: SnackbarId,
	cx: AsyncApp,
	/// Whether the snackbar has ended, and so is gone already.
	ended: bool,
}

impl Withdrawal {
	fn disarm(mut self) {
		self.ended = true;
	}
}

impl Drop for Withdrawal {
	fn drop(&mut self) {
		if self.ended {
			return;
		}
		let state = self.state.clone();
		let id = self.id;
		// The future that holds the withdrawal is dropped wherever the executor drops it, which need
		// not be outside an update of the app, so the snackbar goes in a turn of its own.
		self.cx
			.spawn(async move |cx| {
				// Nothing is left to withdraw once the state is gone.
				let _ = state.update(cx, |state, cx| state.remove(id, cx));
			})
			.detach();
	}
}

/// What a snackbar shows, and for how long.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct SnackbarVisuals {
	message: SharedString,
	action_label: Option<SharedString>,
	with_dismiss_action: bool,
	duration: Option<SnackbarDuration>,
}

impl SnackbarVisuals {
	/// A snackbar that shows `message`, with no action, for [`SnackbarDuration::Short`].
	pub fn new(message: impl Into<SharedString>) -> Self {
		Self {
			message: message.into(),
			action_label: None,
			with_dismiss_action: false,
			duration: None,
		}
	}

	/// Shows an action labelled `label`, which ends the snackbar with
	/// [`SnackbarResult::ActionPerformed`]. A snackbar with an action is shown for
	/// [`SnackbarDuration::Indefinite`] unless it is given another [`duration`](Self::duration).
	pub fn action_label(mut self, label: impl Into<SharedString>) -> Self {
		self.action_label = Some(label.into());
		self
	}

	/// Whether the snackbar shows a button that dismisses it, which its host draws with its
	/// [`dismiss_icon`](SnackbarHost::dismiss_icon), and does not show where the host has none.
	/// One is recommended for better accessibility on a snackbar that is shown for
	/// [`SnackbarDuration::Indefinite`].
	pub fn with_dismiss_action(mut self, with_dismiss_action: bool) -> Self {
		self.with_dismiss_action = with_dismiss_action;
		self
	}

	/// Shows the snackbar for `duration`.
	pub fn duration(mut self, duration: SnackbarDuration) -> Self {
		self.duration = Some(duration);
		self
	}

	/// How long the snackbar is shown in `window` before it is dismissed, or `None` if it is
	/// shown until the user acts on it: its duration, made longer as the user's accessibility
	/// timeouts ask for UI with text and icons, and with controls where it has an action.
	fn timeout(&self, window: &Window) -> Option<Duration> {
		let has_action = self.action_label.is_some();
		let duration = self.duration.unwrap_or(if has_action {
			SnackbarDuration::Indefinite
		} else {
			SnackbarDuration::Short
		});
		let timeout = match duration {
			SnackbarDuration::Short => SHORT,
			SnackbarDuration::Long => LONG,
			SnackbarDuration::Indefinite => return None,
		};
		let content = TimedContent {
			icons: true,
			text: true,
			controls: has_action,
		};
		Some(window.recommended_timeout(timeout, content))
	}
}

/// A snackbar that a [`SnackbarHost`] shows, for a [custom](SnackbarHost::snackbar) snackbar to
/// draw and to end.
#[derive(Debug, Clone)]
pub struct SnackbarData {
	id: SnackbarId,
	visuals: SnackbarVisuals,
	state: Entity<SnackbarHostState>,
}

impl SnackbarData {
	/// The snackbar's message.
	#[must_use]
	pub fn message(&self) -> &SharedString {
		&self.visuals.message
	}

	/// The label of the snackbar's action, if it has one.
	#[must_use]
	pub fn action_label(&self) -> Option<&SharedString> {
		self.visuals.action_label.as_ref()
	}

	/// Whether the snackbar shows a button that dismisses it.
	#[must_use]
	pub fn has_dismiss_action(&self) -> bool {
		self.visuals.with_dismiss_action
	}

	/// Ends the snackbar with [`SnackbarResult::ActionPerformed`], as its action does, if it has
	/// not ended.
	pub fn perform_action(&self, cx: &mut App) {
		self.end(SnackbarResult::ActionPerformed, cx);
	}

	/// Ends the snackbar with [`SnackbarResult::Dismissed`], if it has not ended.
	pub fn dismiss(&self, cx: &mut App) {
		self.end(SnackbarResult::Dismissed, cx);
	}

	fn end(&self, result: SnackbarResult, cx: &mut App) {
		self.state
			.update(cx, |state, cx| state.answer(self.id, result, cx));
	}
}

/// How long a snackbar is shown before it is dismissed by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnackbarDuration {
	/// 4 seconds.
	Short,
	/// 10 seconds.
	Long,
	/// Until the user acts on the snackbar or dismisses it.
	Indefinite,
}

/// What ended a snackbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnackbarResult {
	/// The user dismissed the snackbar, or its time was up.
	Dismissed,
	/// The user tapped the snackbar's action.
	ActionPerformed,
}

/// [Material Design snackbar](https://m3.material.io/components/snackbar/overview) host, which
/// shows the snackbars of a [`SnackbarHostState`].
///
/// Snackbars inform users of a process that an app has performed or will perform. They appear
/// temporarily, towards the bottom of the screen. They shouldn't interrupt the user experience, and
/// they don't require user input to disappear. A snackbar can contain a single action. "Dismiss"
/// or "cancel" actions are optional.
///
/// The host shows a snackbar in an overlay, at the bottom of the window's safe area and above the
/// on-screen keyboard, 12 dp inside them and centered across. The snackbar is its message, in the
/// theme's `body_medium`, before its action and its dismiss button, in an `inverse_surface`
/// container 6 dp above what is beneath it. The container is as wide as there is room for, up to
/// 600 dp and its padding, and at least 48 dp tall, and the message wraps where it is too long for
/// a line. A touch beside the snackbar goes to what is beneath it. A host that a
/// [`ShortNavigationBar`](crate::ShortNavigationBar) holds shows its snackbars 12 dp above the bar
/// instead, and an [inline](Self::inline) host is laid out by its parent, as a scaffold's is. The
/// style that the app gives the host is that of the overlay or the inline box that holds the
/// snackbar.
///
/// A snackbar fades in and grows from 80% of its size as it appears, and fades out and shrinks as
/// it goes, while the next one appears in its place. It is dismissed once it has been shown for its
/// [`SnackbarDuration`], or for longer where the user's accessibility timeouts ask for it, as
/// [`WindowExt::recommended_timeout`] gives for UI with text and icons, and with controls where
/// the snackbar has an action. Accessibility services are told of the snackbar politely, as of a
/// live region, as it appears, and that it is a pane titled "Alert", in the user's language, and
/// are offered to dismiss it.
///
/// The host keeps the timer of the snackbar that it shows with [`Window::use_keyed_state`] by its
/// `id`, inside which are the ids of the snackbar's elements. So a snackbar's time passes only
/// while a host shows it, and starts again when a host that was not rendered shows it again.
///
/// # Examples
///
/// ```
/// use gpui::prelude::*;
/// use gpui::{ClickEvent, Entity, Window, div};
/// use gpui_android_components::{
/// 	Button, SnackbarHost, SnackbarHostState, SnackbarResult, SnackbarVisuals,
/// };
///
/// struct Inbox {
/// 	snackbars: Entity<SnackbarHostState>,
/// 	archived: bool,
/// }
///
/// impl Render for Inbox {
/// 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// 		let archive = cx.listener(|inbox: &mut Self, _: &ClickEvent, _, cx| {
/// 			inbox.archived = true;
/// 			cx.notify();
/// 			let visuals = SnackbarVisuals::new("Message archived").action_label("Undo");
/// 			let shown = inbox
/// 				.snackbars
/// 				.update(cx, |snackbars, cx| snackbars.show(visuals, cx));
/// 			cx.spawn(async move |inbox, cx| {
/// 				if shown.await == SnackbarResult::ActionPerformed {
/// 					// Nothing is put back once the inbox is gone.
/// 					let _ = inbox.update(cx, |inbox, cx| {
/// 						inbox.archived = false;
/// 						cx.notify();
/// 					});
/// 				}
/// 			})
/// 			.detach();
/// 		});
/// 		div()
/// 			.size_full()
/// 			.child(Button::filled("archive", "Archive").on_click(archive))
/// 			.child(SnackbarHost::new("snackbars", self.snackbars.clone()))
/// 	}
/// }
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct SnackbarHost {
	id: ElementId,
	state: Entity<SnackbarHostState>,
	dismiss_icon: Option<IconSlot>,
	snackbar: Option<DrawSnackbar>,
	placement: Placement,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type DrawSnackbar = Box<dyn FnOnce(SnackbarData, &mut Window, &mut App) -> AnyElement>;

/// What a [`SnackbarHost`] shows of its snackbar.
enum Content {
	Default(SnackbarVisuals),
	Custom(AnyElement),
}

impl Content {
	/// What a host of `state` shows of its snackbar `id`, of `visuals`: what `draw` draws of it, or
	/// the host's own snackbar.
	fn of(
		id: SnackbarId, visuals: SnackbarVisuals, draw: Option<DrawSnackbar>,
		state: &Entity<SnackbarHostState>, window: &mut Window, cx: &mut App,
	) -> Self {
		match draw {
			Some(draw) => {
				let data = SnackbarData {
					id,
					visuals,
					state: state.clone(),
				};
				Self::Custom(draw(data, window, cx))
			}
			None => Self::Default(visuals),
		}
	}
}

/// Where a [`SnackbarHost`] shows its snackbars.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Placement {
	/// In an overlay at the bottom of the window.
	Window,
	/// Where its parent lays it out, as a scaffold's is.
	Inline,
	/// In an overlay, above a bar whose top is `bar` above the bottom of the window.
	Above { bar: Pixels },
}

impl fmt::Debug for SnackbarHost {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("SnackbarHost")
			.field("id", &self.id)
			.field("state", &self.state)
			.finish_non_exhaustive()
	}
}

impl SnackbarHost {
	/// A host that shows the snackbars of `state`.
	pub fn new(id: impl Into<ElementId>, state: Entity<SnackbarHostState>) -> Self {
		Self {
			id: id.into(),
			state,
			dismiss_icon: None,
			snackbar: None,
			placement: Placement::Window,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Draws the button that dismisses a snackbar, where the snackbar's visuals ask for one, as a
	/// standard icon button of `icon`, which accessibility services read as "Dismiss" in the user's
	/// language. Upstream's is a close icon. A host with no dismiss icon draws no such button.
	pub fn dismiss_icon(mut self, icon: impl Into<IconSlot>) -> Self {
		self.dismiss_icon = Some(icon.into());
		self
	}

	/// Draws the snackbar that the host shows as `snackbar` returns, in place of the host's own,
	/// from its [`SnackbarData`], with which it ends the snackbar. The host centers what it
	/// returns across its width, and shows it, dismisses it once its time is up and tells
	/// accessibility services of it as it does its own snackbars. It does not use its
	/// [dismiss icon](Self::dismiss_icon) then.
	pub fn snackbar<E: IntoElement>(
		mut self, snackbar: impl FnOnce(SnackbarData, &mut Window, &mut App) -> E + 'static,
	) -> Self {
		self.snackbar = Some(Box::new(|data, window, cx| {
			snackbar(data, window, cx).into_any_element()
		}));
		self
	}

	/// Lays the host out where its parent puts it, in place of the overlay at the bottom of the
	/// window, as a [`Scaffold`](crate::Scaffold) lays out its own. The host is as wide as its
	/// parent and as tall as its snackbar and the 12 dp margin around it, with the snackbar at its
	/// bottom, and is 24 dp tall while it shows none, so it belongs in a layer over the content
	/// rather than among the content's children. The parent keeps it clear of the safe area and the
	/// on-screen keyboard.
	///
	/// This shows the snackbars above a bottom bar of the app's own, outside a scaffold, as in an
	/// edge-to-edge screen whose content is drawn under the status bar: the layer is over the bottom
	/// of the content, just above the bar, which pads itself by the safe area at the bottom of the
	/// window, and the layer is padded by the safe area at its left and right. While the keyboard
	/// is up it covers the bar, and may cover the snackbars too, unless the app leaves the bar out
	/// meanwhile and has the layer reach the bottom of the window, padded there by the safe area and
	/// avoiding the keyboard, as a scaffold does. A
	/// [`ShortNavigationBar`](crate::ShortNavigationBar) places a host above itself, given with
	/// [`snackbar_host`](crate::ShortNavigationBar::snackbar_host).
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{SafeAreaElement, Sides};
	/// use gpui::prelude::*;
	/// use gpui::{Entity, Window, div, px};
	/// use gpui_android_components::{SnackbarHost, SnackbarHostState};
	///
	/// struct Feed {
	/// 	snackbars: Entity<SnackbarHostState>,
	/// }
	///
	/// impl Render for Feed {
	/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
	/// 		let snackbars = SnackbarHost::new("snackbars", self.snackbars.clone()).inline();
	/// 		let bar = div()
	/// 			.safe_area_padding_at(Sides::LEFT | Sides::RIGHT | Sides::BOTTOM)
	/// 			.child(div().h(px(80.)).child("Bottom bar"));
	/// 		div()
	/// 			.flex()
	/// 			.flex_col()
	/// 			.size_full()
	/// 			.child(
	/// 				div()
	/// 					.relative()
	/// 					.flex_1()
	/// 					.min_h(px(0.))
	/// 					.child(div().id("stories").size_full().overflow_y_scroll())
	/// 					.child(
	/// 						div()
	/// 							.absolute()
	/// 							.left_0()
	/// 							.right_0()
	/// 							.bottom_0()
	/// 							.safe_area_padding_at(Sides::LEFT | Sides::RIGHT)
	/// 							.child(snackbars),
	/// 					),
	/// 			)
	/// 			.child(bar)
	/// 	}
	/// }
	/// ```
	pub fn inline(mut self) -> Self {
		self.placement = Placement::Inline;
		self
	}

	/// Has `bar`, a bar at the bottom of the window, hold the host, which shows its snackbars in an
	/// overlay 12 dp above the bar's top, or above the keyboard while it is higher. The host is
	/// shown once the bar is laid out, and follows it as it moves.
	pub(crate) fn above<E: ParentElement + MeasuredElement>(
		mut self, bar: E, window: &mut Window, cx: &mut App,
	) -> E {
		let laid_out = window.use_keyed_state(self.id.clone(), cx, |_, _| BarTop(None));
		let top = laid_out.read(cx).0;
		let bar = bar.on_layout_in_window(move |bounds, _, cx| {
			laid_out.update(cx, |top, cx| {
				if top.0 != Some(bounds.top()) {
					top.0 = Some(bounds.top());
					cx.notify();
				}
			});
		});
		match top {
			Some(top) => {
				let bar_top = window.viewport_size().height - top;
				self.placement = Placement::Above { bar: bar_top };
				bar.child(self)
			}
			None => bar,
		}
	}
}

impl Styled for SnackbarHost {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for SnackbarHost {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for SnackbarHost {}

/// Where in the window the host laid out the top of the bar that holds a snackbar host, once it
/// has.
struct BarTop(Option<Pixels>);

/// Dismisses the snackbar that a host shows once its time is up, as upstream's `LaunchedEffect`
/// keyed on the snackbar does.
#[derive(Default)]
struct Timer {
	/// The snackbar that the host shows, if one.
	snackbar: Option<SnackbarId>,
	/// Dismisses it when its time is up, unless it is shown until the user acts on it. Dropping
	/// the task stops the timer.
	_due: Option<Task<()>>,
}

impl RenderOnce for SnackbarHost {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let Self {
			id,
			state,
			dismiss_icon,
			snackbar: draw,
			placement,
			style,
			interactivity,
		} = self;
		let shown = state
			.read(cx)
			.current
			.as_ref()
			.map(|shown| (shown.id, shown.visuals.clone()));
		let timer = window.use_keyed_state(id.clone(), cx, |_, _| Timer::default());
		let shown_visuals = shown.as_ref().map(|(id, visuals)| (*id, visuals));
		time(&timer, shown_visuals, &state, window, cx);
		let shown =
			shown.map(|(id, visuals)| (id, Content::of(id, visuals, draw, &state, window, cx)));
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let strings = window.host_strings();
		let snackbar = shown.map(|(snackbar, content)| {
			let container = div().id(ElementId::Integer(snackbar.0));
			let container = match content {
				Content::Custom(element) => container
					.w_full()
					.flex()
					.flex_col()
					.items_center()
					.child(element),
				Content::Default(visuals) => {
					let dismiss_icon = dismiss_icon.filter(|_| visuals.with_dismiss_action);
					let dismiss_button = dismiss_icon.map(|icon| {
						IconButton::standard("dismiss", strings.dismiss.clone(), icon)
							.content_color(scheme.inverse_on_surface.into())
							.flex_none()
							.on_click(answer(&state, snackbar, SnackbarResult::Dismissed))
					});
					let end = if dismiss_button.is_some() {
						0.
					} else {
						END_SPACE
					};
					container
						.flex()
						.items_center()
						.w_full()
						.max_w(px(CONTENT_MAX_WIDTH + START_PADDING + end))
						.min_h(px(MIN_HEIGHT))
						.pl(px(START_PADDING))
						.pr(px(end))
						.rounded(theme.shapes.extra_small)
						.bg(scheme.inverse_surface)
						.elevation(px(ELEVATION))
						.text_color(scheme.inverse_on_surface)
						.type_style(theme.typography.body_medium)
						.child(
							div()
								.flex_1()
								.min_w(px(0.))
								.py(px(MESSAGE_VERTICAL_PADDING))
								.pr(px(end))
								.child(visuals.message),
						)
						.when_some(visuals.action_label, |container, label| {
							container.child(
								Button::text("action", label)
									.content_color(scheme.inverse_primary.into())
									.flex_none()
									.on_click(answer(
										&state,
										snackbar,
										SnackbarResult::ActionPerformed,
									)),
							)
						})
						.children(dismiss_button)
				}
			};
			container
				.transition(Animated::Opacity, theme.motion.fast_effects)
				.transition(Animated::Scale, theme.motion.fast_spatial)
				.entrance(|style| style.opacity(0.).scale(HIDDEN_SCALE))
				.exit(|style| style.opacity(0.).scale(HIDDEN_SCALE))
				.accessibility(|a| {
					a.live_region(LiveRegion::Polite)
						.pane_title(strings.alert.clone())
				})
				.on_dismiss_action(answer(&state, snackbar, SnackbarResult::Dismissed))
		});
		placement.holding(id, snackbar, &style, interactivity, window)
	}
}

/// Has `timer`, a host's, dismiss the snackbar that the host shows, `shown`, once its time is
/// up, unless the timer already times it.
fn time(
	timer: &Entity<Timer>, shown: Option<(SnackbarId, &SnackbarVisuals)>,
	state: &Entity<SnackbarHostState>, window: &Window, cx: &mut App,
) {
	let shown_id = shown.map(|(id, _)| id);
	if timer.read(cx).snackbar == shown_id {
		return;
	}
	let timeout = shown.and_then(|(id, visuals)| Some((id, visuals.timeout(window)?)));
	let weak_state = state.downgrade();
	timer.update(cx, |timer, cx| {
		let due = timeout.map(|(id, timeout)| {
			cx.spawn(async move |_, cx| {
				cx.background_executor().timer(timeout).await;
				// Nothing is left to dismiss once the state is gone.
				let _ = weak_state.update(cx, |state, cx| {
					state.answer(id, SnackbarResult::Dismissed, cx);
				});
			})
		});
		*timer = Timer {
			snackbar: shown_id,
			_due: due,
		};
	});
}

impl Placement {
	fn holding(
		self, id: ElementId, snackbar: Option<impl IntoElement>, style: &StyleRefinement,
		app: Interactivity, window: &Window,
	) -> AnyElement {
		match self {
			Self::Window => {
				let host = overlay().id(id).safe_area_padding().avoid_keyboard();
				holding(host, snackbar, style, app).into_any_element()
			}
			Self::Inline => holding(div().id(id), snackbar, style, app).into_any_element(),
			Self::Above { bar } => {
				let host = overlay()
					.id(id)
					.safe_area_padding_at(Sides::TOP | Sides::LEFT | Sides::RIGHT);
				let bottom = bar.max(window.keyboard_inset()) + px(MARGIN);
				holding(host, snackbar, style, app)
					.pb(bottom)
					.into_any_element()
			}
		}
	}
}

fn holding<E: Styled + ParentElement + InteractiveElement>(
	host: E, snackbar: Option<impl IntoElement>, style: &StyleRefinement, app: Interactivity,
) -> E {
	let mut host = host
		.p(px(MARGIN))
		.flex()
		.flex_col()
		.justify_end()
		.items_center()
		.children(snackbar);
	host.style().refine(style);
	host.merged(app)
}

fn answer<E: 'static>(
	state: &Entity<SnackbarHostState>, id: SnackbarId, result: SnackbarResult,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
	let state = state.clone();
	move |_, _, cx| state.update(cx, |state, cx| state.answer(id, result, cx))
}
