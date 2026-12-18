//! Tabs, each with a navigator of its own, of which the app shows one.

use std::rc::Rc;

use gpui::android::{BackEvent, BackHandlingElement};
use gpui::prelude::*;
use gpui::{AnyView, Entity, Subscription, Window, div};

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
/// The selected tab's navigator takes back while its stack has more than one screen, and so does
/// any element of its screens that takes back. While a tab other than the first is selected, back
/// that nothing in the tab takes selects the first tab, as Android's Navigation goes back to the
/// start destination of a navigation bar. With the first tab selected, back that nothing in the
/// tab takes is left to the system.
///
/// [`open`](Self::open) opens a deep link: it selects the tab whose stack starts with the route at
/// the bottom of the route's [`stack`](Route::stack), and sets the tab's stack to it. The tabs
/// notify whenever one of their navigators does, so an app that keeps the stacks of its tabs with
/// [`SaveState`](gpui::android::SaveState) observes the tabs alone.
#[derive(Debug)]
pub struct TabNavigator<R> {
	tabs: Vec<Entity<Navigator<R>>>,
	selected: usize,
	_changes: Vec<Subscription>,
}

impl<R: 'static> TabNavigator<R> {
	/// Tabs that have a navigator for each of `roots`, the route at the bottom of its stack, that
	/// makes the view of each route with `view`, and that show the first.
	///
	/// # Panics
	///
	/// Panics if `roots` is empty.
	pub fn new(
		roots: impl IntoIterator<Item = R>,
		view: impl Fn(&R, &mut Context<Navigator<R>>) -> AnyView + 'static, cx: &mut Context<Self>,
	) -> Self {
		let view = Rc::new(view);
		let tabs: Vec<Entity<Navigator<R>>> = roots
			.into_iter()
			.map(|root| {
				let view = Rc::clone(&view);
				cx.new(|cx| Navigator::new(root, move |route, cx| view(route, cx), cx))
			})
			.collect();
		assert!(!tabs.is_empty(), "tabs have a tab");
		let changes = tabs
			.iter()
			.map(|tab| cx.observe(tab, |_, _, cx| cx.notify()))
			.collect();
		Self {
			tabs,
			selected: 0,
			_changes: changes,
		}
	}

	/// The navigators of the tabs, in their order.
	#[must_use]
	pub fn tabs(&self) -> &[Entity<Navigator<R>>] {
		&self.tabs
	}

	/// The index of the tab that is shown.
	#[must_use]
	pub const fn selected(&self) -> usize {
		self.selected
	}

	/// Shows the tab at `index`.
	///
	/// # Panics
	///
	/// Panics if there is no tab at `index`.
	pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
		assert!(
			index < self.tabs.len(),
			"there is no tab {index} of {}",
			self.tabs.len()
		);
		self.selected = index;
		cx.notify();
	}

	/// Selects the tab whose stack starts with the route at the bottom of the
	/// [`stack`](Route::stack) of `route`, and sets the tab's stack to it, as
	/// [`set_stack`](Navigator::set_stack) does. Returns `false`, and changes nothing, if no tab's
	/// stack starts with that route.
	pub fn open(&mut self, route: R, cx: &mut Context<Self>) -> bool
	where
		R: Route + PartialEq,
	{
		let stack = route.stack();
		let Some(index) = self
			.tabs
			.iter()
			.position(|tab| tab.read(cx).routes().next() == stack.first())
		else {
			return false;
		};
		self.tabs[index].update(cx, |navigator, cx| navigator.set_stack(stack, cx));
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
			.on_back(cx.listener(|tabs: &mut Self, _: &BackEvent, _, cx| {
				tabs.select(0, cx);
			}));
		let tabs = self.tabs.iter().enumerate().map(|(index, tab)| {
			div()
				.absolute()
				.inset_0()
				.when(index != selected, Styled::invisible)
				.child(tab.clone())
		});
		div().relative().size_full().child(back).children(tabs)
	}
}
