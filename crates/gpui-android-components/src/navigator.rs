// Adapted from AndroidX Navigation 3 1.2.2, `navigation3/navigation3-ui/src/androidMain/kotlin/androidx/navigation3/ui/NavDisplay.android.kt`.
//
// Copyright 2025 The Android Open Source Project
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

//! A stack of screens, each the view of a route, that the app pushes and pops.

use std::any::{self, Any};
use std::time::Duration;
use std::{fmt, iter, mem};

use futures_channel::oneshot;
use gpui::android::{
	BackEvent, BackHandlingElement, Bound, DrivenElement, DrivenValue, Settled, Timing,
};
use gpui::prelude::*;
use gpui::{AnyView, App, Entity, EntityId, Task, Window, div, relative};

use crate::motion::FAST_OUT_SLOW_IN;

/// Navigation 3's `DEFAULT_TRANSITION_DURATION_MILLISECOND`.
const MOTION_DURATION: Duration = Duration::from_millis(700);
/// Navigation 3's predictive pop target scale.
const DISMISSED_SCALE: f32 = 0.7;
/// Navigation 3's predictive pop spring (Material's default effects spring).
const SETTLE_STIFFNESS: f32 = 1600.;
const SETTLE_DAMPING_RATIO: f32 = 1.;

/// A stack of screens, each the view of a route, that the app pushes, pops, replaces, pops to the
/// first and sets.
///
/// A route is a value of the app's own that names a screen, such as a variant of an enum. The
/// navigator makes the view of each route that it is given with the function that it is made with,
/// and keeps the route with the view. [`routes`](Self::routes) lists the routes of the stack, which
/// an app keeps with [`SaveState`](gpui::android::SaveState) to give them back to
/// [`set_stack`](Self::set_stack) in the process that Android starts again after it killed the
/// app's. `set_stack` also opens a deep link, with the stack that
/// [`Route::stack`](crate::Route::stack) makes of the route that [`Links`](crate::Links) finds for
/// the link.
///
/// The navigator makes the view of a screen as it first renders it. The screens under the top stay
/// mounted, hidden once an [opaque](Self::opaque) screen over them is in, so that a pop shows the
/// screen under the top as it was, with its state and how far it was scrolled. A hidden screen
/// holds no focus, so a text field on a screen that another covers loses its focus and the
/// keyboard once the other is in, and nothing has focus once a pop shows the screen again.
///
/// Each screen has a value that says how far it is dismissed, from 0, where it is shown, to 1, or
/// -1 for a back gesture from the right edge, and its route's [`RouteTransition`] says what the
/// value does to it: by default, the screen is scaled down to 0.7 and faded out as the value goes
/// to either end. A push puts the screen on top dismissed and moves it in over 700 ms; a pop moves
/// the top screen out over 700 ms and then unmounts it. While the stack has more than one screen,
/// the top screen takes the system's back, which pops it unless
/// [`on_back_request`](Self::on_back_request) says otherwise, and Android's predictive back
/// gesture moves its value with the finger. A completed gesture that has moved the screen out has it only unmounted; a
/// gesture that starts while the screen moves in leaves its value alone, and pops it as the back
/// key does. A back that the host took before a change to the stack reached it pops the screen on
/// top now, unless it is a completed gesture, which unmounts the screen it moved out. With one
/// screen on the stack, back is left to the system.
///
/// A screen that moves out, of a pop or of a replace, still takes touches until it is unmounted. A
/// change to the stack while it moves out unmounts it at once.
///
/// A screen that [`push_for_result`](Self::push_for_result) pushes returns a result to the screen
/// that pushed it when [`pop_with_result`](Self::pop_with_result) pops it, and none when anything
/// else takes it off the stack, such as back.
///
/// A screen that pushes or pops holds the navigator with a [`WeakEntity`](gpui::WeakEntity), as
/// the navigator holds the screen, so that neither keeps the other alive.
///
/// # Examples
///
/// ```
/// use gpui::prelude::*;
/// use gpui::{App, Entity, WeakEntity, Window, div};
/// use gpui_android_components::Navigator;
///
/// #[derive(PartialEq)]
/// enum Page {
/// 	Home,
/// 	Details,
/// }
///
/// struct Home {
/// 	navigator: WeakEntity<Navigator<Page>>,
/// }
///
/// impl Render for Home {
/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
/// 		let navigator = self.navigator.clone();
/// 		div().id("open").child("Open").on_click(move |_, _, cx| {
/// 			// Nothing is pushed once the navigator is gone.
/// 			let _ = navigator.update(cx, |navigator, cx| {
/// 				navigator.push(Page::Details, cx);
/// 			});
/// 		})
/// 	}
/// }
///
/// struct Details;
///
/// impl Render for Details {
/// 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
/// 		div().size_full().child("Details")
/// 	}
/// }
///
/// fn navigator(cx: &mut App) -> Entity<Navigator<Page>> {
/// 	cx.new(|cx| {
/// 		Navigator::new(
/// 			Page::Home,
/// 			|page, cx| match page {
/// 				Page::Home => {
/// 					let navigator = cx.weak_entity();
/// 					cx.new(|_| Home { navigator }).into()
/// 				}
/// 				Page::Details => cx.new(|_| Details).into(),
/// 			},
/// 			cx,
/// 		)
/// 	})
/// }
/// ```
pub struct Navigator<R> {
	view: ViewOf<R>,
	transition: Box<dyn Fn(&R) -> RouteTransition>,
	opaque: Box<dyn Fn(&R) -> bool>,
	back_request: Option<BackRequest<R>>,
	/// The screens under the top, from the first up.
	below: Vec<Screen<R>>,
	top: Screen<R>,
	/// A screen that has left the stack, drawn until its motion ends.
	going: Option<Going>,
}

type ViewOf<R> = Box<dyn Fn(&R, &mut Window, &mut Context<Navigator<R>>) -> AnyView>;
type BackRequest<R> = Box<dyn Fn(&R, &mut Window, &mut App) -> bool>;

impl<R: fmt::Debug> fmt::Debug for Navigator<R> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Navigator")
			.field("below", &self.below)
			.field("top", &self.top)
			.field("going", &self.going)
			.finish_non_exhaustive()
	}
}

#[derive(Debug)]
struct Screen<R> {
	route: R,
	shown: Shown,
	/// The `oneshot::Sender` of the result that the screen was pushed for, if it was.
	result: Option<Box<dyn Any>>,
}

#[derive(Debug)]
struct Shown {
	/// The view, which the navigator makes as it first renders the screen.
	view: Option<AnyView>,
	dismissed: Entity<DrivenValue>,
	transition: RouteTransition,
	opaque: bool,
}

#[derive(Debug)]
enum Going {
	/// A screen that a pop moves out, drawn above the stack.
	Popped(Shown),
	/// A screen that a replace covered, drawn under the top while the top moves in.
	Replaced(Shown),
}

impl Going {
	fn shown(&self) -> &Shown {
		match self {
			Self::Popped(shown) | Self::Replaced(shown) => shown,
		}
	}
}

impl<R: 'static> Navigator<R> {
	/// A navigator that shows the screen of `first`, the route at the bottom of its stack, and makes
	/// the view of each route with `view`.
	pub fn new(
		first: R, view: impl Fn(&R, &mut Context<Self>) -> AnyView + 'static,
		cx: &mut Context<Self>,
	) -> Self {
		Self::new_with_window(first, move |route, _, cx| view(route, cx), cx)
	}

	/// A navigator that shows the screen of `first`, as [`new`](Self::new) does, and makes the view
	/// of each route with `view`, which is given the window the navigator renders in.
	pub fn new_with_window(
		first: R, view: impl Fn(&R, &mut Window, &mut Context<Self>) -> AnyView + 'static,
		cx: &mut Context<Self>,
	) -> Self {
		Self {
			view: Box::new(view),
			transition: Box::new(|_| RouteTransition::default()),
			opaque: Box::new(|_| true),
			back_request: None,
			below: Vec::new(),
			top: Screen {
				route: first,
				shown: Shown {
					view: None,
					dismissed: dismissal(cx),
					transition: RouteTransition::default(),
					opaque: true,
				},
				result: None,
			},
			going: None,
		}
	}

	/// Moves the screen of each route as `transition` gives it for the route, in place of
	/// [`RouteTransition::default`].
	#[must_use]
	pub fn transition(mut self, transition: impl Fn(&R) -> RouteTransition + 'static) -> Self {
		self.top.shown.transition = transition(&self.top.route);
		self.transition = Box::new(transition);
		self
	}

	/// Says which routes' screens are opaque, which hide the screens under them once they are in.
	/// The screen of a route that is not, such as a dialog's, leaves the screens under it in sight.
	/// Every screen is opaque unless this says otherwise.
	#[must_use]
	pub fn opaque(mut self, opaque: impl Fn(&R) -> bool + 'static) -> Self {
		self.top.shown.opaque = opaque(&self.top.route);
		self.opaque = Box::new(opaque);
		self
	}

	/// Asks `request`, with the route of the top screen, whether a back pops it: the back pops the
	/// screen only if `request` returns true, so that the app can ask first and pop the screen
	/// itself later. While `request` is set, the top screen does not follow Android's predictive
	/// back gesture, which would move it out before `request` is asked.
	#[must_use]
	pub fn on_back_request(
		mut self, request: impl Fn(&R, &mut Window, &mut App) -> bool + 'static,
	) -> Self {
		self.back_request = Some(Box::new(request));
		self
	}

	/// The route of the top screen.
	#[must_use]
	pub fn current(&self) -> &R {
		&self.top.route
	}

	/// How many screens the stack has, which is at least one.
	#[must_use]
	#[expect(
		clippy::len_without_is_empty,
		reason = "a navigator's stack always has a screen"
	)]
	pub fn len(&self) -> usize {
		self.below.len() + 1
	}

	/// Whether [`pop`](Self::pop) would pop the top screen: whether a screen is under it.
	#[must_use]
	pub fn can_pop(&self) -> bool {
		!self.below.is_empty()
	}

	/// The routes of the stack, from the first up to the one on top.
	pub fn routes(&self) -> impl Iterator<Item = &R> {
		self.below
			.iter()
			.chain(iter::once(&self.top))
			.map(|screen| &screen.route)
	}

	/// Puts the screen of `route` on top of the stack and moves it in.
	pub fn push(&mut self, route: R, cx: &mut Context<Self>) {
		let screen = self.screen(route, cx);
		self.push_screen(screen, cx);
	}

	/// Pushes the screen of `route`, as [`push`](Self::push) does, and returns a task that finishes
	/// with the result that [`pop_with_result`](Self::pop_with_result) pops the screen with, or
	/// with `None` once anything else takes the screen off the stack.
	pub fn push_for_result<T: 'static>(
		&mut self, route: R, cx: &mut Context<Self>,
	) -> Task<Option<T>> {
		let (result, returned) = oneshot::channel::<T>();
		let mut screen = self.screen(route, cx);
		screen.result = Some(Box::new(result));
		self.push_screen(screen, cx);
		cx.foreground_executor()
			.spawn(async move { returned.await.ok() })
	}

	/// Moves the top screen out and then unmounts it, unless it is the only one, which stays.
	pub fn pop(&mut self, cx: &mut Context<Self>) {
		let Some(next) = self.below.pop() else {
			return;
		};
		let top = mem::replace(&mut self.top, next);
		self.leave(top.shown, cx);
	}

	/// Pops the top screen, as [`pop`](Self::pop) does, and returns `result` to the screen that
	/// pushed it with [`push_for_result`](Self::push_for_result). A screen that was pushed
	/// otherwise takes no result.
	///
	/// # Panics
	///
	/// Panics if the top screen was pushed for a result of another type than `T`.
	pub fn pop_with_result<T: 'static>(&mut self, result: T, cx: &mut Context<Self>) {
		if let Some(sender) = self.top.result.take() {
			let sender = sender.downcast::<oneshot::Sender<T>>().unwrap_or_else(|_| {
				panic!(
					"the top screen was pushed for a result of another type than {}",
					any::type_name::<T>()
				)
			});
			// The screen that pushed this one may have dropped the task that waits for the result.
			let _ = sender.send(result);
		}
		self.pop(cx);
	}

	/// Puts the screen of `route` on top of the stack in place of the top screen, which it covers
	/// as it moves in, and which is unmounted once it is in.
	pub fn replace(&mut self, route: R, cx: &mut Context<Self>) {
		let screen = self.screen(route, cx);
		let entered = Self::enter(&screen.shown, cx);
		let covered = mem::replace(&mut self.top, screen);
		Self::unmount_when_settled(entered, covered.shown.dismissed.entity_id(), cx);
		self.going = Some(Going::Replaced(covered.shown));
		cx.notify();
	}

	/// Unmounts the screens between the first and the top at once, without showing them, and
	/// moves the top screen out, which shows the first.
	pub fn pop_to_root(&mut self, cx: &mut Context<Self>) {
		self.below.truncate(1);
		self.pop(cx);
	}

	/// Pops to the highest screen whose route `until` is true of, as
	/// [`pop_to_root`](Self::pop_to_root) pops to the first, and returns whether there is one. The
	/// stack stays as it is if the top screen is that one, or if there is none.
	pub fn pop_until(&mut self, until: impl Fn(&R) -> bool, cx: &mut Context<Self>) -> bool {
		if until(&self.top.route) {
			return true;
		}
		let Some(index) = self.below.iter().rposition(|screen| until(&screen.route)) else {
			return false;
		};
		self.below.truncate(index + 1);
		self.pop(cx);
		true
	}

	/// Puts the screens of `routes`, from the first up, in place of the stack at once, with no
	/// motion. The screens of the routes that the stack and `routes` start with stay as they are,
	/// and the other screens of the stack are unmounted.
	///
	/// # Panics
	///
	/// Panics if `routes` is empty.
	pub fn set_stack(&mut self, routes: Vec<R>, cx: &mut Context<Self>)
	where
		R: PartialEq,
	{
		assert!(!routes.is_empty(), "a navigator's stack has a screen");
		let kept = self
			.routes()
			.zip(&routes)
			.take_while(|(shown, route)| shown == route)
			.count();
		let mut added = routes.into_iter().skip(kept);
		if kept <= self.below.len() {
			self.below.truncate(kept);
			self.top = match added.next() {
				Some(route) => self.screen(route, cx),
				None => self
					.below
					.pop()
					.expect("`routes` are the first `kept` routes of the stack, which are below"),
			};
		}
		for route in added {
			let screen = self.screen(route, cx);
			self.below.push(mem::replace(&mut self.top, screen));
		}
		self.going = None;
		cx.notify();
	}

	fn screen(&self, route: R, cx: &mut App) -> Screen<R> {
		Screen {
			shown: Shown {
				view: None,
				dismissed: dismissal(cx),
				transition: (self.transition)(&route),
				opaque: (self.opaque)(&route),
			},
			route,
			result: None,
		}
	}

	fn push_screen(&mut self, screen: Screen<R>, cx: &mut Context<Self>) {
		self.going = None;
		Self::enter(&screen.shown, cx).detach();
		let covered = mem::replace(&mut self.top, screen);
		self.below.push(covered);
		cx.notify();
	}

	fn enter(shown: &Shown, cx: &mut Context<Self>) -> Task<Settled> {
		shown.dismissed.update(cx, |dismissed, cx| {
			dismissed.set(1., cx);
			shown.transition.move_to(dismissed, 0., cx)
		})
	}

	fn leave(&mut self, shown: Shown, cx: &mut Context<Self>) {
		let left = shown.dismissed.update(cx, |dismissed, cx| {
			shown.transition.move_to(dismissed, 1., cx)
		});
		Self::unmount_when_settled(left, shown.dismissed.entity_id(), cx);
		self.going = Some(Going::Popped(shown));
		cx.notify();
	}

	/// Unmounts the going screen that the value `dismissed` dismisses once `motion` ends, unless
	/// something has unmounted it first.
	fn unmount_when_settled(motion: Task<Settled>, dismissed: EntityId, cx: &mut Context<Self>) {
		cx.spawn(async move |navigator, cx| {
			motion.await;
			// Nothing is left to unmount once the navigator is gone.
			let _ = navigator.update(cx, |navigator, cx| {
				if navigator
					.going
					.as_ref()
					.is_some_and(|going| going.shown().dismissed.entity_id() == dismissed)
				{
					navigator.going = None;
					cx.notify();
				}
			});
		})
		.detach();
	}

	/// Pops the top screen for a back that settled no value, if the app's back request lets it. A
	/// back gesture that has moved the screen whose value is `dismissed` out, and that the host has
	/// settled there, only unmounts that screen, which a push may have covered since the host took
	/// the back.
	fn back(
		&mut self, dismissed: EntityId, event: BackEvent, window: &mut Window,
		cx: &mut Context<Self>,
	) {
		if !event.settled {
			let pops = self
				.back_request
				.as_ref()
				.is_none_or(|request| request(&self.top.route, window, cx));
			if pops {
				self.pop(cx);
			}
		} else if self.top.shown.dismissed.entity_id() == dismissed {
			if let Some(next) = self.below.pop() {
				self.top = next;
				self.going = None;
				cx.notify();
			}
		} else {
			self.below
				.retain(|below| below.shown.dismissed.entity_id() != dismissed);
			cx.notify();
		}
	}
}

impl<R: 'static> Render for Navigator<R> {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let Self {
			view,
			below,
			top,
			going,
			back_request,
			..
		} = self;
		for screen in below.iter_mut().chain(iter::once(&mut *top)) {
			let route = &screen.route;
			screen
				.shown
				.view
				.get_or_insert_with(|| view(route, window, cx));
		}
		let top = &top.shown;
		let mut drawn: Vec<&Shown> = below.iter().map(|screen| &screen.shown).collect();
		match going {
			Some(Going::Popped(popped)) => drawn.extend([top, &*popped]),
			Some(Going::Replaced(covered)) => drawn.extend([&*covered, top]),
			None => drawn.push(top),
		}
		let takes_back = !below.is_empty();
		let follows_gesture = back_request.is_none();
		let screens = drawn.iter().enumerate().map(|(index, screen)| {
			let id = screen.dismissed.entity_id();
			let shown = div()
				.id(("screen", id.as_u64()))
				.absolute()
				.inset_0()
				.children(screen.view.clone());
			let covering = drawn[index + 1..].iter().find(|over| over.opaque);
			let shown = screen
				.transition
				.bind(shown, &screen.dismissed)
				.when_some(covering, |shown, over| {
					shown.bind(&over.dismissed, Bound::hidden_at(0.))
				});
			if takes_back && id == top.dismissed.entity_id() {
				shown
					.on_back(cx.listener(
						move |navigator: &mut Self, event: &BackEvent, window, cx| {
							navigator.back(id, *event, window, cx);
						},
					))
					.when(follows_gesture, |shown| shown.back_value(&top.dismissed))
			} else {
				shown
			}
		});
		div().relative().size_full().children(screens)
	}
}

/// How the screen of a route moves in and out of a [`Navigator`]: what the screen's value of how
/// far it is dismissed does to it, from 0, where it is shown, to 1, or -1 for a back gesture from
/// the right edge, and how long a push or a pop takes to move the value.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteTransition {
	bounds: Vec<Bound>,
	duration: Duration,
}

impl RouteTransition {
	/// Navigation 3's transition, which scales the screen down to 0.7 and fades it out as it is
	/// dismissed, over 700 ms.
	#[must_use]
	pub fn scale_fade() -> Self {
		let scale = [(-1., DISMISSED_SCALE), (0., 1.), (1., DISMISSED_SCALE)];
		Self::custom(
			[
				Bound::scale_x(scale),
				Bound::scale_y(scale),
				Bound::opacity([(-1., 0.), (0., 1.), (1., 0.)]),
			],
			MOTION_DURATION,
		)
	}

	/// Slides the screen out to the right as it is dismissed, and to the left for a back gesture
	/// from the right edge, over 700 ms.
	#[must_use]
	pub fn slide() -> Self {
		Self::custom(
			[Bound::translate_x([
				(-1., relative(-1.)),
				(0., relative(0.)),
				(1., relative(1.)),
			])],
			MOTION_DURATION,
		)
	}

	/// Fades the screen out as it is dismissed, over 700 ms.
	#[must_use]
	pub fn fade() -> Self {
		Self::custom(
			[Bound::opacity([(-1., 0.), (0., 1.), (1., 0.)])],
			MOTION_DURATION,
		)
	}

	/// No motion: a push shows the screen at once, and a pop unmounts it at once.
	#[must_use]
	pub fn none() -> Self {
		Self::custom([], Duration::ZERO)
	}

	/// Binds each of `bounds` to the screen's value of how far it is dismissed, which a push or a
	/// pop moves over `duration` with Material's standard easing.
	#[must_use]
	pub fn custom(bounds: impl IntoIterator<Item = Bound>, duration: Duration) -> Self {
		Self {
			bounds: bounds.into_iter().collect(),
			duration,
		}
	}

	/// This transition, with a push or a pop taking `duration`.
	#[must_use]
	pub fn duration(self, duration: Duration) -> Self {
		Self { duration, ..self }
	}

	fn bind<E: DrivenElement>(&self, screen: E, dismissed: &Entity<DrivenValue>) -> E {
		self.bounds.iter().fold(screen, |screen, bound| {
			screen.bind(dismissed, bound.clone())
		})
	}

	fn move_to(
		&self, dismissed: &mut DrivenValue, target: f32, cx: &mut Context<DrivenValue>,
	) -> Task<Settled> {
		if self.duration.is_zero() {
			dismissed.set(target, cx);
			return Task::ready(Settled::Completed(target));
		}
		dismissed.animate_to(target, Timing::tween(self.duration, FAST_OUT_SLOW_IN), cx)
	}
}

impl Default for RouteTransition {
	/// [`RouteTransition::scale_fade`], Navigation 3's.
	fn default() -> Self {
		Self::scale_fade()
	}
}

/// A value of how far a screen is dismissed, at 0 where it is shown, that the system's predictive
/// back gesture moves and settles with Navigation 3's spring.
pub(crate) fn dismissal(cx: &mut App) -> Entity<DrivenValue> {
	cx.new(|cx| DrivenValue::back(settle(), cx))
}

/// Has `dismissed` scale `screen` down to 0.7 and fade it out as the value goes from 0 to either
/// end, as Navigation 3's predictive pop does.
pub(crate) fn dismissed_by<E: DrivenElement>(screen: E, dismissed: &Entity<DrivenValue>) -> E {
	RouteTransition::scale_fade().bind(screen, dismissed)
}

fn settle() -> Timing {
	Timing::spring(SETTLE_STIFFNESS, SETTLE_DAMPING_RATIO)
}
