//! Pages side by side, one at a time in sight, that a swipe or the app goes through.

use std::fmt;

use gpui::android::{Bound, Drag, DragEnded, DrivenElement, DrivenValue, Timing};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, ElementId, Entity, Interactivity, StyleRefinement, Subscription, Task,
	Window, div, relative,
};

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

/// The state of a [`HorizontalPager`] or a [`TabPager`](crate::TabPager): the page that it shows.
///
/// The app keeps the state in an entity, which it gives to the pager it renders, and moves the
/// pages with [`animate_scroll_to_page`](Self::animate_scroll_to_page) and
/// [`scroll_to_page`](Self::scroll_to_page). A swipe and a click on a tab move them too, and the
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

	/// The value of the page in sight, counted from 0, which is between two pages while the pages
	/// move. The host moves it with the finger and as the pages settle, and tells the app where it
	/// is only while the app observes it, so an app binds its own elements to it, such as a page
	/// indicator, rather than reading it on each frame.
	#[must_use]
	pub fn position(&self) -> &Entity<DrivenValue> {
		&self.position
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

/// Pages side by side, of which the pager shows one at a time, as Compose's `HorizontalPager`
/// does. A swipe along the pages moves them with the finger and settles them on a page. A fling
/// goes on to the next page or the one before, the way the finger went, and a swipe that is let go
/// of slowly settles on the page that fills more of the pager. The host moves and settles the
/// pages, whether or not the app thread is free, and the app moves them with its [`PagerState`].
///
/// The pager's children are its pages, in order. Each is laid out in the size of the pager, which
/// its style can take with `size_full`. All of them stay mounted, so that each keeps its state,
/// such as how far it is scrolled, while another is shown, and those out of sight take no touch. A
/// view in a page that scrolls up and down still scrolls, and one that scrolls sideways does not,
/// as the pager takes a sideways swipe first.
///
/// The app gives the pager its size with its style, which is the pager's own, and keeps the
/// pager's [`PagerState`] in an entity.
#[derive(IntoElement)]
#[must_use]
pub struct HorizontalPager {
	id: ElementId,
	state: Entity<PagerState>,
	pages: Vec<AnyElement>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

impl fmt::Debug for HorizontalPager {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("HorizontalPager")
			.field("id", &self.id)
			.field("state", &self.state)
			.finish_non_exhaustive()
	}
}

impl HorizontalPager {
	/// A pager with no pages, which shows the page that `state` says.
	pub fn new(id: impl Into<ElementId>, state: &Entity<PagerState>) -> Self {
		Self {
			id: id.into(),
			state: state.clone(),
			pages: Vec::new(),
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}
}

impl ParentElement for HorizontalPager {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.pages.extend(elements);
	}
}

impl Styled for HorizontalPager {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for HorizontalPager {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for HorizontalPager {}

impl RenderOnce for HorizontalPager {
	fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
		let count = self.pages.len();
		let last = float(count.saturating_sub(1));
		let position = &self.state.read(cx).position;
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
		let mut root = div().id(self.id).relative().overflow_hidden();
		root.style().refine(&self.style);
		root.interactivity().merge(self.interactivity);
		root.when_some(drag, DrivenElement::drag).child(strip)
	}
}

#[expect(
	clippy::cast_precision_loss,
	reason = "a pager has far fewer than 2^24 pages, which an `f32` holds exactly"
)]
fn float(n: usize) -> f32 {
	n as f32
}
