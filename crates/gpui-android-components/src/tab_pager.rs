//! A tab row over pages that a swipe or a tab goes through, one at a time.

use std::fmt;

use gpui::android::{Bound, Drag, DragEnded, DrivenElement, DrivenValue, Timing};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, ElementId, Entity, Interactivity, StyleRefinement, Subscription, Task,
	Window, div, px, relative,
};

use crate::{Tab, TabRow};

/// How fast a finger flings the pages on to the next, in dp a second: Compose foundation's
/// `MinFlingVelocityDp`, which its pager snaps by.
const VELOCITY_THRESHOLD: f32 = 400.;

/// The stiffness of the spring that settles the pages on one when a finger lets them go:
/// `PagerDefaults.flingBehavior`'s `snapAnimationSpec`, of `Spring.StiffnessMediumLow`.
const SETTLE_STIFFNESS: f32 = 400.;

/// The stiffness of the spring that scrolls the pages to one: `animateScrollToPage`'s default
/// `spring()`, of `Spring.StiffnessMedium`.
const SCROLL_STIFFNESS: f32 = 1500.;

/// The damping ratio of both springs, `Spring.DampingRatioNoBouncy`.
const DAMPING_RATIO: f32 = 1.;

/// The state of a [`TabPager`]: the page that it shows.
///
/// The app keeps the state in an entity, which it gives to the pager it renders, and moves the
/// pages with [`animate_scroll_to_page`](Self::animate_scroll_to_page) and
/// [`scroll_to_page`](Self::scroll_to_page). A click on a tab and a swipe move them too, and the
/// state hears of each.
pub struct PagerState {
	/// The page in sight, which is between two pages while the pages move.
	position: Entity<DrivenValue>,
	current_page: usize,
	_drags: Subscription,
}

impl fmt::Debug for PagerState {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("PagerState")
			.field("current_page", &self.current_page)
			.finish_non_exhaustive()
	}
}

impl PagerState {
	/// The state of pages that show the page at `initial_page`, counted from 0, at first.
	pub fn new(initial_page: usize, cx: &mut Context<Self>) -> Self {
		let position = cx.new(|cx| DrivenValue::free(float(initial_page), cx));
		let drags = cx.subscribe(&position, |state, _, ended: &DragEnded, cx| {
			// A command that takes the pages from the finger set the page it goes to itself.
			if let DragEnded::Settled {
				snap: Some(page), ..
			} = *ended
			{
				state.current_page = page;
				cx.notify();
			}
		});
		Self {
			position,
			current_page: initial_page,
			_drags: drags,
		}
	}

	/// The page that the pages show, or move to: the one that a swipe last settled on, or that the
	/// app or a click on a tab last scrolled them to. A swipe leaves it as it was until the pages
	/// settle. A page past the pager's last stands for the last.
	#[must_use]
	pub fn current_page(&self) -> usize {
		self.current_page
	}

	/// Scrolls the pages to `page`, with an animation, as Compose's `animateScrollToPage` does.
	/// The returned task finishes once the pages are there or the animation has been interrupted,
	/// as by a finger that takes them.
	pub fn animate_scroll_to_page(&mut self, page: usize, cx: &mut Context<Self>) -> Task<()> {
		self.current_page = page;
		cx.notify();
		let timing = Timing::spring(SCROLL_STIFFNESS, DAMPING_RATIO);
		let moved = self.position.update(cx, |position, cx| {
			position.animate_to(float(page), timing, cx)
		});
		cx.foreground_executor().spawn(async move {
			moved.await;
		})
	}

	/// Puts the pages at `page` at once, with no animation.
	pub fn scroll_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
		self.current_page = page;
		self.position
			.update(cx, |position, cx| position.set(float(page), cx));
		cx.notify();
	}
}

/// A [`TabRow`] over pages, one for each tab, of which the pager shows one at a time: that of the
/// selected tab. A click on a tab scrolls the pages to its page with an animation, and a swipe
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
		let last = float(count.saturating_sub(1));
		let state = self.state.read(cx);
		let selected = state.current_page.min(count.saturating_sub(1));
		let position = &state.position;
		let tabs = self.tabs.into_iter().enumerate().map(|(page, tab)| {
			let state = self.state.clone();
			tab.then_on_click(move |_, _, cx| {
				state.update(cx, |state, cx| {
					state.animate_scroll_to_page(page, cx).detach();
				});
			})
		});
		let row = (self.row)("tabs".into(), selected).tabs(tabs);
		let width = relative(1. / float(count.max(1)));
		let pages = self
			.pages
			.into_iter()
			.map(|page| div().relative().flex_none().w(width).h_full().child(page));
		let strip = div()
			.flex()
			.w(relative(float(count.max(1))))
			.h_full()
			.when(count > 1, |strip| {
				let end = relative(-last / float(count));
				strip.bind(
					position,
					Bound::translate_x([(0., relative(0.)), (last, end)]),
				)
			})
			.children(pages);
		let drag = (count > 1).then(|| {
			Drag::new(Axis::Horizontal, position)
				.bounds(0.0..=last)
				.travel(relative(-last))
				.snap_points((0..count).map(float))
				.settle(Timing::spring(SETTLE_STIFFNESS, DAMPING_RATIO))
				.velocity_threshold(VELOCITY_THRESHOLD)
		});
		let mut root = div().id(self.id).flex().flex_col();
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		root.child(row).child(
			div()
				.id("pages")
				.relative()
				.flex_1()
				.min_h(px(0.))
				.w_full()
				.overflow_hidden()
				.when_some(drag, DrivenElement::drag)
				.child(strip),
		)
	}
}

#[expect(
	clippy::cast_precision_loss,
	reason = "a pager has far fewer than 2^24 pages, which an `f32` holds exactly"
)]
fn float(n: usize) -> f32 {
	n as f32
}
