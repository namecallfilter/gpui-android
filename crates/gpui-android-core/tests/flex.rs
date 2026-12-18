//! The margins, gaps, alignment, wrapping, size limits, grid and position of an element reach the
//! host as the props of its node.

mod batches;
mod support;

use gpui::android::TestApp;
use gpui::prelude::*;
use gpui::{AlignSelf, AnyElement, div, px, relative, rems};

/// The `SetProps` of each node of `build`'s tree when it is first shown.
fn set_props(build: fn() -> AnyElement) -> Vec<String> {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	let ops = batches::batches(&mut app).concat();
	ops.into_iter()
		.filter(|op| op.starts_with("SetProps"))
		.collect()
}

#[test]
fn a_flex_container_sends_its_gaps_its_alignment_and_whether_it_wraps() {
	let props = set_props(|| {
		div()
			.flex()
			.flex_wrap_reverse()
			.gap_x(px(2.))
			.gap_y(rems(0.5))
			.items_baseline()
			.content_between()
			.justify_around()
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(Display(Flex)), Set(ColumnGap(Dp(2.0))), \
		 Set(RowGap(Dp(8.0))), Set(AlignItems(Some(Baseline))), \
		 Set(AlignContent(Some(SpaceBetween))), Set(JustifyContent(Some(SpaceAround))), \
		 Set(FlexWrap(WrapReverse))] }"
	]);
}

#[test]
fn an_element_sends_its_margins_its_limits_and_where_it_is_placed() {
	let props = set_props(|| {
		div()
			.mt(px(1.))
			.mr(rems(1.))
			.mb(relative(0.5))
			.ml_auto()
			.flex_basis(px(4.))
			.min_w(px(3.))
			.max_h(relative(1.))
			.absolute()
			.top(px(5.))
			.right_0()
			.map(|mut element| {
				let style = element.style();
				style.align_self = Some(AlignSelf::End);
				style.aspect_ratio = Some(2.);
				element
			})
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(MarginTop(Dp(1.0))), Set(MarginRight(Dp(16.0))), \
		 Set(MarginBottom(Fraction(0.5))), Set(MarginLeft(Auto)), Set(AlignSelf(Some(End))), \
		 Set(FlexBasis(Dp(4.0))), Set(MinWidth(Dp(3.0))), Set(MaxHeight(Fraction(1.0))), \
		 Set(AspectRatio(Some(2.0))), Set(Position(Absolute)), Set(InsetTop(Dp(5.0))), \
		 Set(InsetRight(Dp(0.0)))] }"
	]);
}

#[test]
fn a_grid_sends_its_columns_and_rows_and_each_child_where_it_is_placed() {
	let props = set_props(|| {
		div()
			.grid()
			.grid_cols(3)
			.grid_rows(2)
			.child(div().col_span(2).row_start(2).row_end_auto())
			.child(div().col_span_full().row_span_full())
			.into_any_element()
	});
	assert_eq!(props, [
		"SetProps { node: NodeId(0), props: [Set(Display(Grid)), Set(GridColumns(Some(3))), \
		 Set(GridRows(Some(2)))] }",
		"SetProps { node: NodeId(1), props: [Set(GridColumnStart(Span(2))), \
		 Set(GridColumnEnd(Span(2))), Set(GridRowStart(Line(2)))] }",
		"SetProps { node: NodeId(2), props: [Set(GridColumnStart(Line(1))), \
		 Set(GridColumnEnd(Line(-1))), Set(GridRowStart(Line(1))), Set(GridRowEnd(Line(-1)))] }"
	]);
}

#[test]
fn an_element_back_at_the_default_box_resets_its_props() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.m_2()
			.absolute()
			.inset_0()
			.items_center()
			.into_any_element()
	});
	batches::batches(&mut app);

	support::show(&mut app, &screen, || {
		div().m_0().relative().into_any_element()
	});
	assert_eq!(batches::batches(&mut app).concat(), [
		"SetProps { node: NodeId(0), props: [Reset(MarginTop), Reset(MarginRight), \
		 Reset(MarginBottom), Reset(MarginLeft), Reset(AlignItems), Reset(Position), \
		 Reset(InsetTop), Reset(InsetRight), Reset(InsetBottom), Reset(InsetLeft)] }"
	]);
}
