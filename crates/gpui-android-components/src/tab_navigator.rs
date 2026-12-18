//! Tabs, each with a navigator of its own, of which the app shows one.

use std::fmt;
use std::rc::Rc;

use gpui::android::{BackEvent, BackHandlingElement, Bound, DrivenElement, DrivenValue};
use gpui::prelude::*;
use gpui::{AnyView, Entity, Subscription, Window, div};

use crate::navigator::{dismissal, dismissed_by};
use crate::{Navigator, Route};

/// Tabs that each have a [`Navigator`] of their own, whose stack stays as it is while another tab is
/// shown, as Android's Navigation keeps a back stack for each destination of a navigation bar.
///
/// The tabs show the navigator of the selected tab. The others stay mounted, invisible, so that
/// their screens keep their state, such as how far they are scrolled and what their fields hold,
/// for when the user selects their tab again. An invisible tab takes no touch and holds no focus,
/// and its screens take no back. The app shows the bar of the tabs itself, such as a
/// [`ShortNavigationBar`](crate::ShortNavigationBar) or a
/// [`WideNavigationRail`](crate::WideNavigationRail), whose items [`select`](Self::select) the
/// tabs.
///
/// [`new`](Self::new) makes the navigator of every tab, and so the view of every tab's root, at
/// once. [`lazy`](Self::lazy) makes only the first tab's, and makes each other tab's the first time
/// that [`select`](Self::select), [`open`](Self::open) or [`tab`](Self::tab) reaches the tab, so
/// that a tab whose screen loads data or holds a heavy controller costs nothing until the user
/// goes to it. A tab of lazy tabs that is not made yet has nothing mounted. Once made, it stays
/// mounted, as every tab of tabs that [`new`](Self::new) makes does.
///
/// The selected tab's navigator takes back while its stack has more than one screen, and so does
/// any element of its screens that takes back. While a tab other than the first is selected, back
/// that nothing in the tab takes selects the first tab, as Android's Navigation goes back to the
/// start destination of a navigation bar. Android's predictive back gesture then moves the selected
/// tab out with the finger, as a [`Navigator`] moves its top screen out, over the first tab, which
/// shows under it while the gesture is under way. A cancelled gesture moves the tab back, and a
/// completed one selects the first tab. With the first tab selected, back that nothing in the tab
/// takes is left to the system.
///
/// [`open`](Self::open) opens a deep link: it selects the tab whose stack starts with the route at
/// the bottom of the route's [`stack`](Route::stack), and sets the tab's stack to it. The tabs
/// notify whenever one of their navigators does, so an app that keeps the stacks of its tabs with
/// [`SaveState`](gpui::android::SaveState) observes the tabs alone.
pub struct TabNavigator<R> {
	tabs: Vec<Tab<R>>,
	view: Rc<ViewOf<R>>,
	selected: usize,
	/// How far back moves the selected tab out, over the first.
	dismissed: Entity<DrivenValue>,
}

type ViewOf<R> = dyn Fn(&R, &mut Context<Navigator<R>>) -> AnyView;

#[derive(Debug)]
enum Tab<R> {
	/// A tab of lazy tabs that nothing has reached yet, with the route at the bottom of its stack.
	Waiting(R),
	Made {
		navigator: Entity<Navigator<R>>,
		_changes: Subscription,
	},
}

impl<R: fmt::Debug> fmt::Debug for TabNavigator<R> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TabNavigator")
			.field("tabs", &self.tabs)
			.field("selected", &self.selected)
			.finish_non_exhaustive()
	}
}

impl<R: 'static> TabNavigator<R> {
	/// Tabs that have a navigator for each of `roots`, the route at the bottom of its stack, that
	/// makes the view of each route with `view`, and that show the first. Every tab's navigator,
	/// with the view of its root, is made now.
	///
	/// # Panics
	///
	/// Panics if `roots` is empty.
	pub fn new(
		roots: impl IntoIterator<Item = R>,
		view: impl Fn(&R, &mut Context<Navigator<R>>) -> AnyView + 'static, cx: &mut Context<Self>,
	) -> Self {
		let mut tabs = Self::lazy(roots, view, cx);
		for index in 1..tabs.tabs.len() {
			tabs.tab(index, cx);
		}
		tabs
	}

	/// Tabs as [`new`](Self::new) makes them, but that make the navigator of a tab other than the
	/// first, with the view of its root, only the first time that [`select`](Self::select),
	/// [`open`](Self::open) or [`tab`](Self::tab) reaches the tab.
	///
	/// # Panics
	///
	/// Panics if `roots` is empty.
	pub fn lazy(
		roots: impl IntoIterator<Item = R>,
		view: impl Fn(&R, &mut Context<Navigator<R>>) -> AnyView + 'static, cx: &mut Context<Self>,
	) -> Self {
		let tabs: Vec<Tab<R>> = roots.into_iter().map(Tab::Waiting).collect();
		assert!(!tabs.is_empty(), "tabs have a tab");
		let mut tabs = Self {
			tabs,
			view: Rc::new(view),
			selected: 0,
			dismissed: dismissal(cx),
		};
		tabs.tab(0, cx);
		tabs
	}

	/// The navigators of the tabs, in their order, with `None` for each tab of
	/// [`lazy`](Self::lazy) tabs that is not made yet.
	pub fn tabs(&self) -> impl ExactSizeIterator<Item = Option<&Entity<Navigator<R>>>> {
		self.tabs.iter().map(|tab| match tab {
			Tab::Waiting(_) => None,
			Tab::Made { navigator, .. } => Some(navigator),
		})
	}

	/// The navigator of the tab at `index`, which this makes first, without selecting the tab, if
	/// it is a tab of [`lazy`](Self::lazy) tabs that is not made yet.
	///
	/// # Panics
	///
	/// Panics if there is no tab at `index`.
	pub fn tab(&mut self, index: usize, cx: &mut Context<Self>) -> Entity<Navigator<R>> {
		assert!(
			index < self.tabs.len(),
			"there is no tab {index} of {}",
			self.tabs.len()
		);
		let (navigator, changes) = match self.tabs.remove(index) {
			Tab::Waiting(root) => {
				let view = Rc::clone(&self.view);
				let navigator =
					cx.new(|cx| Navigator::new(root, move |route, cx| view(route, cx), cx));
				let changes = cx.observe(&navigator, |_, _, cx| cx.notify());
				cx.notify();
				(navigator, changes)
			}
			Tab::Made {
				navigator,
				_changes: changes,
			} => (navigator, changes),
		};
		self.tabs.insert(index, Tab::Made {
			navigator: navigator.clone(),
			_changes: changes,
		});
		navigator
	}

	/// The index of the tab that is shown.
	#[must_use]
	pub const fn selected(&self) -> usize {
		self.selected
	}

	/// Shows the tab at `index`, which this makes first if it is a tab of [`lazy`](Self::lazy) tabs
	/// that is not made yet.
	///
	/// # Panics
	///
	/// Panics if there is no tab at `index`.
	pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
		self.tab(index, cx);
		self.selected = index;
		cx.notify();
	}

	/// Selects the tab whose stack starts with the route at the bottom of the
	/// [`stack`](Route::stack) of `route`, and sets the tab's stack to it, as
	/// [`set_stack`](Navigator::set_stack) does, making the tab first if it is a tab of
	/// [`lazy`](Self::lazy) tabs that is not made yet. Returns `false`, and changes nothing, if no
	/// tab's stack starts with that route.
	pub fn open(&mut self, route: R, cx: &mut Context<Self>) -> bool
	where
		R: Route + PartialEq,
	{
		let stack = route.stack();
		let Some(index) = self.tabs.iter().position(|tab| {
			let first = match tab {
				Tab::Waiting(root) => Some(root),
				Tab::Made { navigator, .. } => navigator.read(cx).routes().next(),
			};
			first == stack.first()
		}) else {
			return false;
		};
		self.tab(index, cx)
			.update(cx, |navigator, cx| navigator.set_stack(stack, cx));
		self.select(index, cx);
		true
	}
}

impl<R: 'static> Render for TabNavigator<R> {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let selected = self.selected;
		// The host gives back to the shown handler that was registered last, and a handler that
		// keeps its listener keeps its place. This one never drops its listener, so it stays below
		// every handler in the tabs' screens however often the tabs switch.
		let back = div()
			.id("back")
			.when(selected == 0, Styled::invisible)
			.on_back(cx.listener(|tabs: &mut Self, event: &BackEvent, _, cx| {
				if event.settled {
					tabs.dismissed
						.update(cx, |dismissed, cx| dismissed.set(0., cx));
				}
				tabs.select(0, cx);
			}))
			.back_value(&self.dismissed);
		let dismissed = &self.dismissed;
		let tabs = self.tabs().enumerate().map(|(index, tab)| {
			let shown = div().absolute().inset_0().children(tab.cloned());
			if index == 0 {
				shown.when(selected != 0, |first| {
					first.bind(dismissed, Bound::hidden_at(0.))
				})
			} else {
				dismissed_by(shown, dismissed).when(index != selected, Styled::invisible)
			}
		});
		div().relative().size_full().child(back).children(tabs)
	}
}
