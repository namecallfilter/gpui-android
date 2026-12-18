use gpui::android::{DrivenValue, WindowExt};
use gpui::prelude::*;
use gpui::{
	AnyView, App, Axis, ClickEvent, Div, Entity, ScrollHandle, SharedString, Stateful, Window, div,
	px, svg,
};
use gpui_android_components::{
	FlexibleBottomAppBar, FloatingActionButton, FloatingToolbar, FloatingToolbarExitDirection,
	IconButton, Switch,
};

use crate::{Section, labelled};

pub(crate) const SECTION: Section = Section {
	name: "Toolbars",
	view,
};

const LINES: usize = 30;

const FLOATING_LIST: f32 = 200.;

const DOCKED_LIST: f32 = 240.;

// Matches upstream FloatingToolbarDefaults.ScreenOffset (dp).
const SCREEN_OFFSET: f32 = 16.;

// Floating toolbar + FAB height (80 dp) plus its bottom screen offset.
const FLOATING_EXIT: f32 = 80. + SCREEN_OFFSET;

const DOCKED_HEIGHT: f32 = 64.;

fn view(window: &mut Window, cx: &mut App) -> AnyView {
	let docked_exit = DOCKED_HEIGHT + f32::from(window.safe_area_insets().bottom);
	cx.new(|cx| {
		let floating_list = ScrollHandle::new();
		let docked_list = ScrollHandle::new();
		Toolbars {
			expanded: true,
			clicked: None,
			floating_exit: cx.new(|cx| {
				DrivenValue::scroll_movement(
					&floating_list,
					Axis::Vertical,
					0.0..=FLOATING_EXIT,
					cx,
				)
			}),
			docked_exit: cx.new(|cx| {
				DrivenValue::scroll_movement(&docked_list, Axis::Vertical, 0.0..=docked_exit, cx)
			}),
			floating_list,
			docked_list,
		}
	})
	.into()
}

struct Toolbars {
	expanded: bool,
	clicked: Option<SharedString>,
	floating_list: ScrollHandle,
	floating_exit: Entity<DrivenValue>,
	docked_list: ScrollHandle,
	docked_exit: Entity<DrivenValue>,
}

impl Toolbars {
	fn button(label: &'static str, icon: &'static str, cx: &mut Context<Self>) -> IconButton {
		IconButton::standard(label, label, svg().path(icon)).on_click(Self::says(label, cx))
	}

	fn fab(label: &'static str, cx: &mut Context<Self>) -> FloatingActionButton {
		FloatingActionButton::new(label, label, svg().path("icons/add.svg"))
			.on_click(Self::says(label, cx))
	}

	fn says(
		what: impl Into<SharedString>, cx: &mut Context<Self>,
	) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
		let what = what.into();
		cx.listener(move |toolbars, _, _, cx| {
			toolbars.clicked = Some(what.clone());
			cx.notify();
		})
	}

	fn list(id: &'static str, handle: &ScrollHandle, cx: &mut Context<Self>) -> Stateful<Div> {
		let lines: Vec<_> = (1..=LINES)
			.map(|line| {
				let text = SharedString::from(format!("{id} line {line}"));
				div()
					.id(text.clone())
					.p(px(12.))
					.on_click(Self::says(text.clone(), cx))
					.child(text)
			})
			.collect();
		div()
			.id(id)
			.overflow_y_scroll()
			.track_scroll(handle)
			.children(lines)
	}
}

impl Render for Toolbars {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let line = match &self.clicked {
			Some(what) => format!("Clicked: {what}"),
			None => "Clicked: nothing".to_owned(),
		};
		let expand = Switch::new("expanded", "Expanded", self.expanded).on_change(cx.listener(
			|toolbars, expanded: &bool, _, cx| {
				toolbars.expanded = *expanded;
				cx.notify();
			},
		));
		let floating = FloatingToolbar::horizontal("floating")
			.expanded(self.expanded)
			.items([
				Self::button("Search", "icons/search.svg", cx),
				Self::button("Show", "icons/visibility.svg", cx),
				Self::button("Hide", "icons/visibility_off.svg", cx),
			])
			.fab(Self::fab("Add", cx))
			.exit_always(&self.floating_exit, FloatingToolbarExitDirection::Bottom);
		let over_list = div()
			.relative()
			.flex_1()
			.min_w(px(0.))
			.h(px(FLOATING_LIST))
			.overflow_hidden()
			.child(Self::list("Floating", &self.floating_list, cx).size_full())
			.child(
				div()
					.absolute()
					.left_0()
					.right_0()
					.bottom(px(SCREEN_OFFSET))
					.flex()
					.justify_center()
					.child(floating),
			);
		let vertical = FloatingToolbar::vertical("vertical")
			.expanded(self.expanded)
			.vibrant()
			.items([
				Self::button("Down", "icons/arrow_down.svg", cx),
				Self::button("Visible", "icons/visibility.svg", cx),
			])
			.fab(Self::fab("New", cx));
		let expandable = FloatingToolbar::horizontal("expandable")
			.expanded(self.expanded)
			.leading_items([Self::button("Menu", "icons/menu.svg", cx)])
			.items([
				Self::button("Find", "icons/search.svg", cx),
				Self::button("Preview", "icons/visibility.svg", cx),
			])
			.trailing_items([Self::button("Close", "icons/close.svg", cx)]);
		let under_list = div()
			.flex()
			.flex_col()
			.h(px(DOCKED_LIST))
			.overflow_hidden()
			.child(
				Self::list("Docked", &self.docked_list, cx)
					.flex_1()
					.min_h(px(0.)),
			)
			.child(
				FlexibleBottomAppBar::new()
					.items([
						Self::button("Open menu", "icons/menu.svg", cx),
						Self::button("Look up", "icons/search.svg", cx),
						Self::button("Collapse", "icons/arrow_down.svg", cx),
						Self::button("Dismiss", "icons/close.svg", cx),
					])
					.exit_always(&self.docked_exit),
			);
		div()
			.flex()
			.flex_col()
			.gap_y(px(16.))
			.child(line)
			.child(labelled(expand, "Expanded"))
			.child(
				div()
					.flex()
					.items_center()
					.gap_x(px(16.))
					.child(over_list)
					.child(vertical),
			)
			.child(div().flex().justify_center().child(expandable))
			.child(under_list)
	}
}
