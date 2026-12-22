use gpui::android::{AccessibleElement, Role};
use gpui::prelude::*;
use gpui::{
	App, ListAlignment, ListSizingBehavior, ListState, SharedString, Window, div, list, px, rgb,
};

use crate::{TRACK, labelled};

const ROWS: usize = 20;

/// A list that is as tall as its rows up to a height, with buttons above it that page it up and
/// down.
#[derive(Debug)]
pub struct PagedList {
	rows: ListState,
}

impl PagedList {
	pub(crate) fn new(cx: &mut Context<Self>) -> Self {
		let rows = ListState::new(ROWS, ListAlignment::Top, px(0.));
		rows.set_scroll_handler(cx.listener(|_: &mut Self, _, _, cx| cx.notify()));
		Self { rows }
	}
}

impl Render for PagedList {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = list(self.rows.clone(), |index, _, _| {
			div()
				.h(px(44.))
				.child(format!("Row {index}"))
				.into_any_element()
		})
		.with_sizing_behavior(ListSizingBehavior::Infer)
		.max_h(px(132.));
		div()
			.flex()
			.flex_col()
			.gap_4()
			.child(labelled(
				"Pages",
				PageButtons::new("pages", self.rows.clone()),
			))
			.child(rows)
	}
}

/// Buttons that page a list up and down by its length, each dimmed and inert where the list can
/// go no further.
#[derive(IntoElement)]
pub struct PageButtons {
	id: SharedString,
	state: ListState,
}

impl PageButtons {
	/// Buttons that page the list that shows `state`. Their test tags are `id` followed by `-up`
	/// and `-down`.
	#[must_use]
	pub fn new(id: impl Into<SharedString>, state: ListState) -> Self {
		Self {
			id: id.into(),
			state,
		}
	}
}

impl RenderOnce for PageButtons {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let Self { id, state } = self;
		let viewport = state.viewport_bounds();
		let first_is_cut = state
			.bounds_for_item(0)
			.is_some_and(|row| row.top() < viewport.top());
		let can_go_up = first_is_cut || state.item_is_above_viewport(0) == Some(true);
		let can_go_down = state.is_scrolled_to_end() == Some(false);
		let page = |name: &str, label: &'static str, sign: &'static str, distance: Option<f32>| {
			let state = state.clone();
			div()
				.id(SharedString::from(format!("{id}-{name}")))
				.test_tag(format!("{id}-{name}"))
				.w(px(47.))
				.py(px(4.))
				.text_center()
				.when(distance.is_none(), |button| button.opacity(0.3))
				.accessibility(|a| {
					a.role(Role::Button)
						.label(label)
						.disabled(distance.is_none())
				})
				.when_some(distance, |button, distance| {
					button.on_click(move |_, _, _| state.scroll_by(px(distance)))
				})
				.child(sign)
		};
		let length = f32::from(viewport.size.height);
		div()
			.flex()
			.rounded(px(8.))
			.bg(rgb(TRACK))
			.child(page("up", "Page up", "▲", can_go_up.then_some(-length)))
			.child(page(
				"down",
				"Page down",
				"▼",
				can_go_down.then_some(length),
			))
	}
}
