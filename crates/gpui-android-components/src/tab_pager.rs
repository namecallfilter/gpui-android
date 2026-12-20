//! A tab row over pages that a swipe or a tab goes through, one at a time.

use std::fmt;

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, Entity, Interactivity, StyleRefinement, Window, div, px};

use crate::{HorizontalPager, PagerState, Tab, TabRow};

/// A [`TabRow`] over a [`HorizontalPager`] with a page for each tab, of which the pager shows one
/// at a time: that of the selected tab. A click on a tab scrolls the pages to its page with an animation, and a swipe
/// along the pages moves them with the finger and settles them on a page, whose tab the row then
/// selects. A fling goes on to the next page or the one before, the way the finger went, and a
/// swipe that is let go of slowly settles on the page that fills more of the pager. The host
/// moves and settles the pages, whether or not the app thread is free.
///
/// The pager's children are its pages, in the order of its tabs. Each is laid out in the size of
/// the pager under the row, which its style can take with `size_full`. All of them stay mounted,
/// so that each keeps its state, such as how far it is scrolled, while another is shown, and
/// those out of sight take no touch. A view in a page that scrolls up and down still scrolls, and
/// one that scrolls sideways does not, as the pager takes a sideways swipe first.
///
/// The pager is a column of the row and the pages, which take the rest of its height. It keeps its
/// row's state by its `id`, as the row does. The app keeps the pager's [`PagerState`] in an
/// entity. The style that it gives the pager is the pager's own.
#[derive(IntoElement)]
#[must_use]
pub struct TabPager {
	id: ElementId,
	state: Entity<PagerState>,
	row: fn(ElementId, usize) -> TabRow,
	tabs: Vec<Tab>,
	pages: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for TabPager {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("TabPager")
			.field("id", &self.id)
			.field("state", &self.state)
			.field("tabs", &self.tabs)
			.finish_non_exhaustive()
	}
}

impl TabPager {
	/// A pager under a [primary](TabRow::primary) tab row.
	pub fn primary(id: impl Into<ElementId>, state: &Entity<PagerState>) -> Self {
		Self::new(id.into(), state, |id, selected| {
			TabRow::primary(id, selected)
		})
	}

	/// A pager under a [secondary](TabRow::secondary) tab row.
	pub fn secondary(id: impl Into<ElementId>, state: &Entity<PagerState>) -> Self {
		Self::new(id.into(), state, |id, selected| {
			TabRow::secondary(id, selected)
		})
	}

	/// A pager under a [scrollable row of primary tabs](TabRow::primary_scrollable).
	pub fn primary_scrollable(id: impl Into<ElementId>, state: &Entity<PagerState>) -> Self {
		Self::new(id.into(), state, |id, selected| {
			TabRow::primary_scrollable(id, selected)
		})
	}

	/// A pager under a [scrollable row of secondary tabs](TabRow::secondary_scrollable).
	pub fn secondary_scrollable(id: impl Into<ElementId>, state: &Entity<PagerState>) -> Self {
		Self::new(id.into(), state, |id, selected| {
			TabRow::secondary_scrollable(id, selected)
		})
	}

	fn new(id: ElementId, state: &Entity<PagerState>, row: fn(ElementId, usize) -> TabRow) -> Self {
		Self {
			id,
			state: state.clone(),
			row,
			tabs: Vec::new(),
			pages: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Puts `tab` at the end of the row. A click on it scrolls the pages to its page, after
	/// anything that its own `on_click` does.
	pub fn tab(mut self, tab: Tab) -> Self {
		self.tabs.push(tab);
		self
	}

	/// Puts `tabs` at the end of the row, in order.
	pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
		self.tabs.extend(tabs);
		self
	}
}

impl ParentElement for TabPager {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.pages.extend(elements);
	}
}

impl Styled for TabPager {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for TabPager {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for TabPager {}

impl RenderOnce for TabPager {
	fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
		let count = self.pages.len();
		let selected = self
			.state
			.read(cx)
			.current_page()
			.min(count.saturating_sub(1));
		let tabs = self.tabs.into_iter().enumerate().map(|(page, tab)| {
			let state = self.state.clone();
			tab.then_on_click(move |_, _, cx| {
				state.update(cx, |state, cx| {
					state.animate_scroll_to_page(page, cx).detach();
				});
			})
		});
		let row = (self.row)("tabs".into(), selected).tabs(tabs);
		let mut root = div().id(self.id).flex().flex_col();
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		root.child(row).child(
			HorizontalPager::new("pages", &self.state)
				.flex_1()
				.min_h(px(0.))
				.w_full()
				.children(self.pages),
		)
	}
}
