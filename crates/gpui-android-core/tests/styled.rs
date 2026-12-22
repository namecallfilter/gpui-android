//! Styling code written the way GPUI app code writes it compiles against this crate.

use std::sync::Arc;

use gpui::android::{Brush, StyledExt};
use gpui::{
	AbsoluteLength, CursorStyle, DefiniteLength, Display, Fill, FlexDirection, FontWeight, Hsla,
	Image, ImageFormat, JustifyContent, Length, ObjectFit, Overflow, Refineable, Style,
	StyleRefinement, Styled, bounds, linear_color_stop, point, px, relative, rems, rgb, size,
	white,
};

#[derive(Default)]
struct Panel {
	style: StyleRefinement,
}

impl Styled for Panel {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

fn panel_style() -> StyleRefinement {
	Panel::default()
		.flex()
		.flex_col()
		.gap_2()
		.p_4()
		.w_full()
		.h(px(48.))
		.justify_between()
		.overflow_hidden()
		.bg(rgb(0x11_2233))
		.border_1()
		.border_color(white())
		.rounded_md()
		.text_color(white())
		.text_sm()
		.font_weight(FontWeight::BOLD)
		.cursor_pointer()
		.shadow_sm()
		.style
}

#[test]
fn layout_helpers_set_the_layout_fields() {
	let style = panel_style();

	assert_eq!(
		style.display,
		Some(Display::Flex),
		"`flex` sets the display"
	);
	assert_eq!(
		style.flex_direction,
		Some(FlexDirection::Column),
		"`flex_col` sets the main axis"
	);
	assert_eq!(
		style.justify_content,
		Some(JustifyContent::SpaceBetween),
		"`justify_between` sets the main-axis distribution"
	);
	let half_rem = Some(DefiniteLength::from(rems(0.5)));
	assert_eq!(
		(style.gap.width, style.gap.height),
		(half_rem, half_rem),
		"`gap_2` is 0.5rem on both axes"
	);
	assert_eq!(
		style.padding.left,
		Some(DefiniteLength::from(rems(1.))),
		"`p_4` is 1rem on every side"
	);
	assert_eq!(
		style.size.width,
		Some(Length::from(relative(1.))),
		"`w_full` is 100% of the parent"
	);
	assert_eq!(
		style.size.height,
		Some(Length::from(px(48.))),
		"`h` takes the given length"
	);
	assert_eq!(
		(style.overflow.x, style.overflow.y),
		(Some(Overflow::Hidden), Some(Overflow::Hidden)),
		"`overflow_hidden` clips both axes"
	);
}

#[test]
fn decoration_helpers_set_the_visual_fields() {
	let style = panel_style();

	assert_eq!(
		style.background,
		Some(Fill::from(rgb(0x11_2233))),
		"`bg` converts the color into a fill"
	);
	assert_eq!(
		style.border_widths.top,
		Some(AbsoluteLength::from(px(1.))),
		"`border_1` is 1px on every side"
	);
	assert_eq!(
		style.border_color,
		Some(white()),
		"`border_color` converts into `Hsla`"
	);
	assert_eq!(
		style.corner_radii.top_left,
		Some(AbsoluteLength::from(rems(0.375))),
		"`rounded_md` is 0.375rem on every corner"
	);
	assert_eq!(
		style.mouse_cursor,
		Some(CursorStyle::PointingHand),
		"`cursor_pointer` is the pointing hand"
	);
	assert_eq!(
		style.box_shadow.map(|shadows| shadows.len()),
		Some(2),
		"`shadow_sm` is two stacked shadows"
	);
}

#[test]
fn text_helpers_set_the_text_style() {
	let text = panel_style().text;

	assert_eq!(
		text.color,
		Some(white()),
		"`text_color` converts into `Hsla`"
	);
	assert_eq!(
		text.font_size,
		Some(AbsoluteLength::from(rems(0.875))),
		"`text_sm` is 0.875rem"
	);
	assert_eq!(
		text.font_weight,
		Some(FontWeight::BOLD),
		"`font_weight` is stored as given"
	);
}

#[test]
fn refinement_applies_over_the_default_style() {
	let mut resolved = Style::default();
	resolved.refine(&panel_style());

	assert_eq!(
		resolved.display,
		Display::Flex,
		"refining overrides the default display"
	);
	assert_eq!(
		resolved.border_color,
		Some(Hsla::from(rgb(0xff_ffff))),
		"refining copies the border color"
	);
}

#[test]
fn a_brush_is_read_back_as_it_was_serialized_unless_its_image_is_in_memory() {
	let stops = [
		linear_color_stop(rgb(0xff_0000), 0.25),
		linear_color_stop(white(), 1.),
	];
	let area = bounds(point(px(1.), px(2.)), size(px(3.), px(-4.)));
	let brushes = [
		Brush::sweep_gradient(point(0.5, 0.25), 90., stops)
			.repeating()
			.relative_to(area),
		Brush::image("https://example.com/hatch.png")
			.fit(ObjectFit::None)
			.opacity(0.5),
	];
	for brush in brushes {
		let style = StyleRefinement::default().text_brush(brush);
		let json =
			serde_json::to_string(&style).expect("the brush has a location if it has an image");
		let read: StyleRefinement = serde_json::from_str(&json).expect("it was just written");
		assert_eq!(read, style);
	}

	let in_memory = Arc::new(Image::from_bytes(ImageFormat::Png, vec![0]));
	let style = StyleRefinement::default().text_brush(Brush::image(in_memory));
	assert!(serde_json::to_string(&style).is_err());
}
